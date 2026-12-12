//! PNG: the chunks that are not the picture are taken out, and every chunk
//! that is goes through byte for byte, CRC and all. The picture's pixels are
//! never decoded or compressed again.

use crate::exif;
use crate::filter::{Bad, Filter, Found, Mode, Options, be32};
use crate::xmp;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
/// The most of one chunk this reads whole to look inside it.
const READ_MOST: u32 = 1 << 20;

const XMP_KEYWORD: &[u8] = b"XML:com.adobe.xmp";

/// The ancillary chunks that are part of how the picture looks or plays.
const PICTURE: [&[u8; 4]; 14] = [
    b"tRNS", b"cHRM", b"gAMA", b"sRGB", b"cICP", b"mDCV", b"cLLI", b"sBIT", b"bKGD", b"hIST", b"pHYs", b"sPLT", b"acTL", b"fcTL",
];

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut c = n as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[n] = c;
        n += 1;
    }
    table
}

static CRC: [u32; 256] = crc_table();

pub fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for part in parts {
        for byte in *part {
            c = CRC[((c ^ *byte as u32) & 0xFF) as usize] ^ (c >> 8);
        }
    }
    c ^ 0xFFFF_FFFF
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Signature,
    Header,
    /// This many bytes of a chunk go through.
    Pass(u64),
    /// This many bytes of a chunk go nowhere.
    Skip(u64),
    /// A chunk read whole, to look inside it.
    Buffer,
    /// After IEND.
    After,
}

pub struct Png {
    options: Options,
    state: State,
    head: Vec<u8>,
    kind: [u8; 4],
    length: u32,
    chunk: Vec<u8>,
    found: Found,
    iend: bool,
    trailing: usize,
}

enum Plan {
    Pass,
    Skip(fn(&mut Found)),
    Buffer,
}

impl Png {
    pub fn new(options: Options) -> Png {
        Png {
            options,
            state: State::Signature,
            head: Vec::with_capacity(8),
            kind: [0; 4],
            length: 0,
            chunk: Vec::new(),
            found: Found::default(),
            iend: false,
            trailing: 0,
        }
    }

    fn plan(&self) -> Plan {
        let kind = &self.kind;
        let critical = kind[0] & 0x20 == 0;
        let all = self.options.mode == Mode::All;
        if critical || kind == b"fdAT" || PICTURE.iter().any(|known| *known == kind) {
            return Plan::Pass;
        }
        if kind == b"iCCP" {
            return if self.options.keep_icc || !all { Plan::Pass } else { Plan::Skip(|f| f.other = true) };
        }
        let readable = self.length <= READ_MOST;
        match kind {
            b"eXIf" | b"iTXt" | b"tEXt" | b"zTXt" if readable => Plan::Buffer,
            b"eXIf" if all => Plan::Skip(|f| f.camera = true),
            b"eXIf" => Plan::Skip(|f| f.location = true),
            b"iTXt" | b"tEXt" | b"zTXt" if all => Plan::Skip(|f| f.text = true),
            b"iTXt" | b"tEXt" | b"zTXt" => Plan::Skip(|f| f.location = true),
            b"tIME" if all => Plan::Skip(|f| f.camera = true),
            _ if all => Plan::Skip(|f| f.other = true),
            _ => Plan::Pass,
        }
    }

    /// A chunk read whole (its data and CRC are in `chunk`): put out what
    /// goes, if any.
    fn buffered(&mut self, out: &mut Vec<u8>) {
        let all = self.options.mode == Mode::All;
        let size = self.chunk.len() - 4;
        let kind = self.kind;
        let mut data = self.chunk[..size].to_vec();
        let emit = |out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
        };
        match &kind {
            b"eXIf" => {
                if all {
                    let report = exif::inspect(&data).unwrap_or_else(|_| exif::unreadable());
                    self.found.location |= report.gps;
                    self.found.camera |= report.camera;
                    self.found.thumbnail |= report.thumbnail;
                    if let Some(turn) = report.orientation.filter(|turn| self.options.keep_orientation && (2..=8).contains(turn)) {
                        emit(out, &kind, &exif::rotation_only(turn));
                    }
                } else {
                    match exif::remove_gps(&mut data) {
                        Ok(had) => {
                            self.found.location |= had;
                            emit(out, &kind, &data);
                        }
                        Err(_) => {
                            self.found.location = true;
                            self.found.camera = true;
                        }
                    }
                }
            }
            b"iTXt" => {
                let key_end = data.iter().position(|byte| *byte == 0).unwrap_or(data.len());
                let is_xmp = &data[..key_end] == XMP_KEYWORD;
                if all {
                    if is_xmp {
                        self.found.xmp = true;
                    } else {
                        self.found.text = true;
                    }
                } else if is_xmp {
                    // keyword, NUL, compression flag, method, language, NUL, translated keyword, NUL, text
                    let compressed = data.get(key_end + 1).is_some_and(|flag| *flag != 0);
                    let text_at = text_start(&data, key_end);
                    match (compressed, text_at) {
                        (false, Some(at)) => {
                            if xmp::blank(&mut data[at..], &xmp::is_location) {
                                self.found.location = true;
                            }
                            emit(out, &kind, &data);
                        }
                        _ => self.found.location = true,
                    }
                } else {
                    out.extend_from_slice(&(size as u32).to_be_bytes());
                    out.extend_from_slice(&kind);
                    out.extend_from_slice(&self.chunk);
                }
            }
            _ => {
                // tEXt and zTXt.
                let key_end = data.iter().position(|byte| *byte == 0).unwrap_or(data.len());
                if all {
                    self.found.text = true;
                } else if data[..key_end].starts_with(b"Raw profile type") {
                    // ImageMagick's hex copy of EXIF, XMP or IPTC: it can't be blanked here.
                    self.found.location = true;
                } else {
                    out.extend_from_slice(&(size as u32).to_be_bytes());
                    out.extend_from_slice(&kind);
                    out.extend_from_slice(&self.chunk);
                }
            }
        }
    }
}

fn text_start(data: &[u8], key_end: usize) -> Option<usize> {
    // After the keyword's NUL: compression flag, method, then the language and the
    // translated keyword, each ended by a NUL.
    let mut at = key_end + 3;
    for _ in 0..2 {
        at += data.get(at..)?.iter().position(|byte| *byte == 0)? + 1;
    }
    (at <= data.len()).then_some(at)
}

impl Filter for Png {
    fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Bad> {
        let mut at = 0;
        while at < input.len() {
            match self.state {
                State::Signature => {
                    let want = 8 - self.head.len();
                    let take = want.min(input.len() - at);
                    self.head.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.head.len() == 8 {
                        if self.head != SIGNATURE {
                            return Err("not a PNG".into());
                        }
                        out.extend_from_slice(&self.head);
                        self.head.clear();
                        self.state = State::Header;
                    }
                }
                State::Header => {
                    let want = 8 - self.head.len();
                    let take = want.min(input.len() - at);
                    self.head.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.head.len() == 8 {
                        self.length = be32(&self.head[..4]);
                        if self.length > 0x7FFF_FFFF {
                            return Err("a PNG chunk is longer than a PNG may be".into());
                        }
                        self.kind = [self.head[4], self.head[5], self.head[6], self.head[7]];
                        let header = std::mem::take(&mut self.head);
                        let left = self.length as u64 + 4;
                        match self.plan() {
                            Plan::Pass => {
                                out.extend_from_slice(&header);
                                self.iend = &self.kind == b"IEND";
                                self.state = State::Pass(left);
                            }
                            Plan::Skip(mark) => {
                                mark(&mut self.found);
                                self.state = State::Skip(left);
                            }
                            Plan::Buffer => {
                                self.chunk.clear();
                                self.state = State::Buffer;
                            }
                        }
                    }
                }
                State::Pass(left) => {
                    let take = (left.min((input.len() - at) as u64)) as usize;
                    out.extend_from_slice(&input[at..at + take]);
                    at += take;
                    let left = left - take as u64;
                    self.state = if left > 0 {
                        State::Pass(left)
                    } else if self.iend {
                        State::After
                    } else {
                        State::Header
                    };
                }
                State::Skip(left) => {
                    let take = (left.min((input.len() - at) as u64)) as usize;
                    at += take;
                    let left = left - take as u64;
                    self.state = if left > 0 { State::Skip(left) } else { State::Header };
                }
                State::Buffer => {
                    let want = self.length as usize + 4 - self.chunk.len();
                    let take = want.min(input.len() - at);
                    self.chunk.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.chunk.len() == self.length as usize + 4 {
                        self.buffered(out);
                        self.chunk.clear();
                        self.state = State::Header;
                    }
                }
                State::After => {
                    let rest = &input[at..];
                    self.trailing += rest.len();
                    if !(self.options.mode == Mode::All && self.options.trailing) {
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
            return Err("the PNG stops before its IEND".into());
        }
        if self.options.mode == Mode::All && self.options.trailing && self.trailing > 16 {
            self.found.trailing = true;
        }
        Ok(())
    }

    fn found(&self) -> &Found {
        &self.found
    }
}

#[cfg(test)]
pub fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(options: Options, file: &[u8], piece: usize) -> (Vec<u8>, Found) {
        let mut filter = Png::new(options);
        let mut out = Vec::new();
        for part in file.chunks(piece) {
            filter.feed(part, &mut out).unwrap();
        }
        filter.finish(&mut out).unwrap();
        (out, filter.found().clone())
    }

    fn itxt(keyword: &str, text: &str) -> Vec<u8> {
        let mut data = keyword.as_bytes().to_vec();
        data.extend_from_slice(&[0, 0, 0, 0, 0]);
        data.extend_from_slice(text.as_bytes());
        chunk(b"iTXt", &data)
    }

    fn sample(trailing: &[u8]) -> Vec<u8> {
        let mut file = SIGNATURE.to_vec();
        file.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        file.extend(chunk(b"gAMA", &[0, 1, 0x86, 0xA0]));
        file.extend(chunk(b"tEXt", b"parameters\0a secret prompt"));
        file.extend(chunk(b"tIME", &[7, 0xEA, 11, 30, 12, 0, 0]));
        file.extend(itxt("XML:com.adobe.xmp", r#"<x exif:GPSLatitude="1" xmp:Rating="5"/>"#));
        file.extend(chunk(b"eXIf", &exif_bytes()));
        file.extend(chunk(b"IDAT", &[0x78, 0x9C, 1, 2, 3, 4]));
        file.extend(chunk(b"caBX", b"content credentials"));
        file.extend(chunk(b"IEND", &[]));
        file.extend_from_slice(trailing);
        file
    }

    fn exif_bytes() -> Vec<u8> {
        let mut b = b"MM\0*\0\0\0\x08".to_vec();
        b.extend_from_slice(&2u16.to_be_bytes());
        for (tag, kind, count, value) in [(0x010Fu16, 2u16, 5u32, 38u32), (0x8825, 4, 1, 43)] {
            b.extend_from_slice(&tag.to_be_bytes());
            b.extend_from_slice(&kind.to_be_bytes());
            b.extend_from_slice(&count.to_be_bytes());
            b.extend_from_slice(&value.to_be_bytes());
        }
        b.extend_from_slice(&[0, 0, 0, 0]);
        b.extend_from_slice(b"Acme\0");
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 4, 2, 3, 0, 0, 0, 0, 0, 0]);
        b
    }

    #[test]
    fn the_crc_is_pngs() {
        // IEND's CRC is the same in every PNG.
        assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    }

    #[test]
    fn everything_but_the_picture_goes_and_the_rest_is_byte_for_byte() {
        let file = sample(&[b'Z'; 30]);
        let (out, found) = run(Options::default(), &file, 1_000_000);
        let mut want = SIGNATURE.to_vec();
        want.extend(chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 2, 0, 0, 0]));
        want.extend(chunk(b"gAMA", &[0, 1, 0x86, 0xA0]));
        want.extend(chunk(b"IDAT", &[0x78, 0x9C, 1, 2, 3, 4]));
        want.extend(chunk(b"IEND", &[]));
        assert_eq!(out, want);
        assert!(found.text && found.camera && found.xmp && found.location && found.other && found.trailing, "{found:?}");
    }

    #[test]
    fn it_is_the_same_whatever_the_piece_size() {
        let file = sample(&[b'Z'; 30]);
        let (whole, found) = run(Options::default(), &file, 1_000_000);
        for piece in [1, 2, 3, 7, 13] {
            assert_eq!(run(Options::default(), &file, piece), (whole.clone(), found.clone()), "{piece}");
        }
    }

    #[test]
    fn location_only_blanks_the_places_and_keeps_the_rest() {
        let file = sample(&[]);
        let (out, found) = run(Options { mode: Mode::Location, ..Options::default() }, &file, 5);
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(text.contains("a secret prompt") && text.contains("caBX") && text.contains("tIME") && text.contains("Acme"), "the rest stays");
        assert!(!text.contains("GPSLatitude"));
        assert!(text.contains("xmp:Rating"));
        assert_eq!(out.len(), file.len());
        assert!(found.location && !found.text && !found.xmp && !found.other, "{found:?}");
        // Every chunk's CRC still holds.
        let mut at = 8;
        while at < out.len() {
            let len = be32(&out[at..]) as usize;
            let crc = be32(&out[at + 8 + len..]);
            assert_eq!(crc, crc32(&[&out[at + 4..at + 8], &out[at + 8..at + 8 + len]]), "chunk at {at}");
            at += 12 + len;
        }
    }

    #[test]
    fn the_rotation_stays_in_a_bare_exif_chunk() {
        let mut file = SIGNATURE.to_vec();
        file.extend(chunk(b"IHDR", &[0; 13]));
        file.extend(chunk(b"eXIf", &{
            let mut e = exif_bytes();
            // Rewrite the make tag as the rotation 6.
            e[10..12].copy_from_slice(&0x0112u16.to_be_bytes());
            e[12..14].copy_from_slice(&3u16.to_be_bytes());
            e[14..18].copy_from_slice(&1u32.to_be_bytes());
            e[18..22].copy_from_slice(&0x0006_0000u32.to_be_bytes());
            e
        }));
        file.extend(chunk(b"IEND", &[]));
        let (out, found) = run(Options::default(), &file, 9);
        let at = out.windows(4).position(|w| w == b"eXIf").expect("kept");
        let len = be32(&out[at - 4..]) as usize;
        let report = exif::inspect(&out[at + 4..at + 4 + len]).unwrap();
        assert_eq!((report.orientation, report.gps, report.camera), (Some(6), false, false));
        assert!(found.location && !found.camera, "{found:?}");
    }

    #[test]
    fn a_plain_png_comes_out_the_same() {
        let mut file = SIGNATURE.to_vec();
        file.extend(chunk(b"IHDR", &[0; 13]));
        file.extend(chunk(b"PLTE", &[1, 2, 3]));
        file.extend(chunk(b"IDAT", &[9; 100]));
        file.extend(chunk(b"IEND", &[]));
        let (out, found) = run(Options::default(), &file, 6);
        assert_eq!(out, file);
        assert!(!found.any());
    }

    #[test]
    fn broken_files_are_errors() {
        assert!(Png::new(Options::default()).feed(b"GIF89a..", &mut Vec::new()).is_err());
        let file = sample(&[]);
        for cut in [4, 20, 60, file.len() - 3] {
            let mut filter = Png::new(Options::default());
            let mut out = Vec::new();
            filter.feed(&file[..cut], &mut out).unwrap();
            assert!(filter.finish(&mut out).is_err(), "cut at {cut}");
        }
    }
}
