//! GIF: comments and the application extensions that are not about how the
//! picture plays are taken out; the frames and everything that plays them go
//! through byte for byte.

use crate::filter::{Bad, Filter, Found, Mode, Options};
use crate::xmp;

/// The most an application extension is read whole.
const READ_MOST: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Header,
    Screen,
    /// A colour table: this many bytes left.
    GlobalTable(usize),
    Block,
    Label,
    /// An image's descriptor, 9 bytes.
    ImageDescriptor,
    LocalTable(usize),
    /// The image's LZW size byte.
    Lzw,
    /// Sub-blocks: whether they go, and how many bytes of the current one are
    /// left (none: the next byte is a size).
    Sub { drop: bool, left: usize },
    /// An application extension, read whole.
    App,
    After,
}

pub struct Gif {
    options: Options,
    state: State,
    head: Vec<u8>,
    chunk: Vec<u8>,
    found: Found,
    trailing: usize,
    overflow: bool,
}

impl Gif {
    pub fn new(options: Options) -> Gif {
        Gif { options, state: State::Header, head: Vec::new(), chunk: Vec::new(), found: Found::default(), trailing: 0, overflow: false }
    }

    fn all(&self) -> bool {
        self.options.mode == Mode::All
    }

    /// An application extension, whole (its introducer, label and every
    /// sub-block up to the terminator).
    fn app(&mut self, out: &mut Vec<u8>) {
        let ext = std::mem::take(&mut self.chunk);
        // Its first sub-block: 11 bytes, the application and its authentication code.
        let id = ext.get(3..14).unwrap_or_default();
        let plays = id == b"NETSCAPE2.0" || id == b"ANIMEXTS1.0";
        let is_xmp = id == b"XMP DataXMP";
        if plays {
            out.extend_from_slice(&ext);
        } else if self.all() {
            if is_xmp {
                self.found.xmp = true;
            } else {
                self.found.other = true;
            }
        } else if is_xmp && self.overflow {
            self.found.location = true;
        } else if is_xmp && xmp::has_location(&payload(&ext[14..])) {
            self.found.location = true;
        } else {
            out.extend_from_slice(&ext);
        }
        self.overflow = false;
    }
}

/// The bytes of a run of sub-blocks, without their sizes.
fn payload(blocks: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < blocks.len() {
        let size = blocks[at] as usize;
        if size == 0 {
            break;
        }
        let end = (at + 1 + size).min(blocks.len());
        out.extend_from_slice(&blocks[at + 1..end]);
        at = end;
    }
    out
}

impl Filter for Gif {
    fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Bad> {
        let mut at = 0;
        while at < input.len() {
            match self.state {
                State::Header | State::Screen => {
                    let want = if self.state == State::Header { 6 } else { 7 };
                    let take = (want - self.head.len()).min(input.len() - at);
                    self.head.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.head.len() == want {
                        if self.state == State::Header {
                            if &self.head[..3] != b"GIF" {
                                return Err("not a GIF".into());
                            }
                            self.state = State::Screen;
                        } else {
                            let packed = self.head[4];
                            self.state = if packed & 0x80 != 0 { State::GlobalTable(3 << ((packed & 7) + 1)) } else { State::Block };
                        }
                        out.extend_from_slice(&self.head);
                        self.head.clear();
                    }
                }
                State::GlobalTable(left) | State::LocalTable(left) => {
                    let take = left.min(input.len() - at);
                    out.extend_from_slice(&input[at..at + take]);
                    at += take;
                    let local = matches!(self.state, State::LocalTable(_));
                    self.state = match (left - take, local) {
                        (0, true) => State::Lzw,
                        (0, false) => State::Block,
                        (rest, true) => State::LocalTable(rest),
                        (rest, false) => State::GlobalTable(rest),
                    };
                }
                State::Block => {
                    let byte = input[at];
                    at += 1;
                    match byte {
                        0x21 => self.state = State::Label,
                        0x2C => {
                            out.push(byte);
                            self.head.clear();
                            self.state = State::ImageDescriptor;
                        }
                        0x3B => {
                            out.push(byte);
                            self.state = State::After;
                        }
                        _ => return Err("a GIF block has an unknown kind".into()),
                    }
                }
                State::Label => {
                    let label = input[at];
                    at += 1;
                    match label {
                        0xFE if self.all() => {
                            self.found.text = true;
                            self.state = State::Sub { drop: true, left: 0 };
                        }
                        0xFF => {
                            self.chunk.clear();
                            self.chunk.extend_from_slice(&[0x21, label]);
                            self.head.clear();
                            self.state = State::App;
                        }
                        _ => {
                            out.extend_from_slice(&[0x21, label]);
                            self.state = State::Sub { drop: false, left: 0 };
                        }
                    }
                }
                State::ImageDescriptor => {
                    let take = (9 - self.head.len()).min(input.len() - at);
                    self.head.extend_from_slice(&input[at..at + take]);
                    out.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.head.len() == 9 {
                        let packed = self.head[8];
                        self.head.clear();
                        self.state = if packed & 0x80 != 0 { State::LocalTable(3 << ((packed & 7) + 1)) } else { State::Lzw };
                    }
                }
                State::Lzw => {
                    out.push(input[at]);
                    at += 1;
                    self.state = State::Sub { drop: false, left: 0 };
                }
                State::Sub { drop, left } => {
                    if left == 0 {
                        let size = input[at] as usize;
                        at += 1;
                        if !drop {
                            out.push(size as u8);
                        }
                        self.state = if size == 0 { State::Block } else { State::Sub { drop, left: size } };
                    } else {
                        let take = left.min(input.len() - at);
                        if !drop {
                            out.extend_from_slice(&input[at..at + take]);
                        }
                        at += take;
                        self.state = State::Sub { drop, left: left - take };
                    }
                }
                State::App => {
                    // Whole sub-blocks up to the terminator, kept in `chunk`.
                    let byte = input[at];
                    at += 1;
                    if self.chunk.len() < READ_MOST {
                        self.chunk.push(byte);
                    } else {
                        self.overflow = true;
                    }
                    if Gif::ends(&mut self.head, byte) {
                        self.head.clear();
                        if !self.overflow {
                            self.app(out);
                        } else if self.all() {
                            self.found.other = true;
                        } else {
                            return Err("an extension of the GIF is too large to read".into());
                        }
                        self.chunk.clear();
                        self.overflow = false;
                        self.state = State::Block;
                    }
                }
                State::After => {
                    let rest = &input[at..];
                    self.trailing += rest.len();
                    if !(self.all() && self.options.trailing) {
                        out.extend_from_slice(rest);
                    }
                    at = input.len();
                }
            }
        }
        Ok(())
    }

    fn finish(&mut self, _out: &mut Vec<u8>) -> Result<(), Bad> {
        if self.state != State::After {
            return Err("the GIF stops before its end".into());
        }
        if self.all() && self.options.trailing && self.trailing > 16 {
            self.found.trailing = true;
        }
        Ok(())
    }

    fn found(&self) -> &Found {
        &self.found
    }
}

impl Gif {
    /// Walks an extension's sub-blocks as their bytes come, `walk` holding
    /// [bytes left in the block, whether a size byte is due]; whether this
    /// byte was the terminator.
    fn ends(walk: &mut Vec<u8>, byte: u8) -> bool {
        if walk.is_empty() {
            walk.extend_from_slice(&[0, 1]);
        }
        if walk[1] == 1 {
            if byte == 0 {
                return true;
            }
            walk[0] = byte;
            walk[1] = 0;
        } else {
            walk[0] -= 1;
            if walk[0] == 0 {
                walk[1] = 1;
            }
        }
        false
    }
}

#[cfg(test)]
pub fn blocks(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in data.chunks(255) {
        out.push(part.len() as u8);
        out.extend_from_slice(part);
    }
    out.push(0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(options: Options, file: &[u8], piece: usize) -> (Vec<u8>, Found) {
        let mut filter = Gif::new(options);
        let mut out = Vec::new();
        for part in file.chunks(piece) {
            filter.feed(part, &mut out).unwrap();
        }
        filter.finish(&mut out).unwrap();
        (out, filter.found().clone())
    }

    fn sample(local_table: bool) -> Vec<u8> {
        let mut file = b"GIF89a".to_vec();
        // 2x2, a global table of 2 colours.
        file.extend_from_slice(&[2, 0, 2, 0, 0x80, 0, 0]);
        file.extend_from_slice(&[0, 0, 0, 255, 255, 255]);
        // NETSCAPE loop.
        file.extend_from_slice(&[0x21, 0xFF, 11]);
        file.extend_from_slice(b"NETSCAPE2.0");
        file.extend_from_slice(&blocks(&[1, 0, 0]));
        // A comment.
        file.extend_from_slice(&[0x21, 0xFE]);
        file.extend_from_slice(&blocks(b"drawn in my flat"));
        // XMP.
        file.extend_from_slice(&[0x21, 0xFF, 11]);
        file.extend_from_slice(b"XMP DataXMP");
        file.extend_from_slice(&blocks(br#"<x exif:GPSLatitude="1"/>"#));
        // A graphic control, then an image.
        file.extend_from_slice(&[0x21, 0xF9, 4, 0, 10, 0, 0, 0]);
        file.extend_from_slice(&[0x2C, 0, 0, 0, 0, 2, 0, 2, 0, if local_table { 0x80 } else { 0 }]);
        if local_table {
            file.extend_from_slice(&[9, 9, 9, 8, 8, 8]);
        }
        file.push(2); // LZW minimum code size
        file.extend_from_slice(&blocks(&[0x44, 0x01]));
        // Another application extension, unknown.
        file.extend_from_slice(&[0x21, 0xFF, 11]);
        file.extend_from_slice(b"SOMETHINGEL");
        file.extend_from_slice(&blocks(b"private"));
        file.push(0x3B);
        file
    }

    #[test]
    fn comments_and_private_extensions_go_and_the_frames_stay() {
        for local in [false, true] {
            let file = sample(local);
            let (out, found) = run(Options::default(), &file, 1_000_000);
            let text = String::from_utf8_lossy(&out).into_owned();
            assert!(text.contains("NETSCAPE2.0"), "the loop stays");
            for gone in ["drawn in my flat", "XMP Data", "GPSLatitude", "SOMETHINGEL", "private"] {
                assert!(!text.contains(gone), "{gone}");
            }
            assert!(out.ends_with(&[0x44, 0x01, 0, 0x3B]), "the frame and the trailer stay");
            assert!(found.text && found.xmp && found.other, "{found:?}");
            for piece in [1, 2, 3, 7, 11] {
                assert_eq!(run(Options::default(), &file, piece), (out.clone(), found.clone()), "pieces of {piece}, local {local}");
            }
        }
    }

    #[test]
    fn location_only_drops_an_xmp_extension_with_a_place_and_keeps_the_rest() {
        let file = sample(false);
        let (out, found) = run(Options { mode: Mode::Location, ..Options::default() }, &file, 5);
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(text.contains("drawn in my flat") && text.contains("SOMETHINGEL") && !text.contains("XMP DataXMP"), "{text}");
        assert!(found.location && !found.text);
    }

    #[test]
    fn a_plain_gif_comes_out_the_same() {
        let mut file = b"GIF89a".to_vec();
        file.extend_from_slice(&[2, 0, 2, 0, 0x80, 0, 0, 0, 0, 0, 255, 255, 255]);
        file.extend_from_slice(&[0x2C, 0, 0, 0, 0, 2, 0, 2, 0, 0, 2]);
        file.extend_from_slice(&blocks(&[0x44, 1]));
        file.push(0x3B);
        let (out, found) = run(Options::default(), &file, 3);
        assert_eq!(out, file);
        assert!(!found.any());
    }

    #[test]
    fn broken_files_are_errors() {
        assert!(Gif::new(Options::default()).feed(b"PNG...", &mut Vec::new()).is_err());
        let file = sample(false);
        for cut in [3, 20, 40] {
            let mut filter = Gif::new(Options::default());
            let mut out = Vec::new();
            filter.feed(&file[..cut], &mut out).unwrap();
            assert!(filter.finish(&mut out).is_err(), "cut at {cut}");
        }
    }
}
