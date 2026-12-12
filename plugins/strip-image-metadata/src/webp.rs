//! WebP: a RIFF file of chunks. The chunks that are not the picture are taken
//! out and the RIFF's size changed to match; the picture's own chunks go
//! through byte for byte.
//!
//! The new size has to be at the start of the file, so before anything is
//! written the chunk headers are read once (`Scan`), which adds up what will
//! go. Only the headers are read: a few bytes of each chunk.

use crate::exif;
use crate::filter::{Bad, Filter, Found, Mode, Options};
use crate::xmp;

const EXIF_PREFIX: &[u8] = b"Exif\0\0";
/// The most of one chunk read whole to look inside it.
const READ_MOST: u32 = 1 << 20;

/// What the chunk headers add up to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The bytes that will leave the RIFF, chunks and their padding.
    pub removed: u64,
    /// The rotation the file's EXIF has, when it stays as a bare block.
    pub rotation: Option<u16>,
    /// The new EXIF chunk's whole size (header and padding) in place of the old.
    pub rotation_chunk: u64,
}

fn padded(size: u32) -> u64 {
    size as u64 + (size as u64 & 1)
}

/// The chunks of a RIFF, read a few at a time.
pub struct Scan {
    options: Options,
    total: u64,
    at: u64,
    riff_end: u64,
    pub plan: Plan,
    started: bool,
    pub done: bool,
    seen: u32,
}

/// Reads `length` bytes of the file from `offset` (fewer at its end).
pub type Reader<'a> = dyn FnMut(u64, u32) -> Result<Vec<u8>, Bad> + 'a;

impl Scan {
    pub fn new(options: Options, total: u64) -> Scan {
        Scan { options, total, at: 12, riff_end: 0, plan: Plan::default(), started: false, done: false, seen: 0 }
    }

    fn drops(options: &Options, fourcc: &[u8]) -> bool {
        if options.mode != Mode::All {
            return false;
        }
        match fourcc {
            b"VP8 " | b"VP8L" | b"VP8X" | b"ALPH" | b"ANIM" | b"ANMF" => false,
            b"ICCP" => !options.keep_icc,
            _ => true,
        }
    }

    /// Reads up to `budget` chunk headers; `done` when there are no more.
    pub fn step(&mut self, read: &mut Reader<'_>, budget: usize) -> Result<(), Bad> {
        if !self.started {
            let head = read(0, 12)?;
            if head.len() < 12 || &head[..4] != b"RIFF" || &head[8..12] != b"WEBP" {
                return Err("not a WebP".into());
            }
            self.riff_end = (u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as u64 + 8).min(self.total);
            self.started = true;
        }
        for _ in 0..budget {
            if self.at + 8 > self.riff_end {
                self.done = true;
                return Ok(());
            }
            self.seen += 1;
            if self.seen > 100_000 {
                return Err("the WebP has too many chunks".into());
            }
            let head = read(self.at, 8)?;
            if head.len() < 8 {
                return Err("the WebP's chunk list is cut short".into());
            }
            let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
            let whole = 8 + padded(size);
            if self.at + whole > self.riff_end + 1 {
                return Err("a WebP chunk runs past the end of the file".into());
            }
            if Scan::drops(&self.options, &head[..4]) {
                self.plan.removed += whole;
                if &head[..4] == b"EXIF" && self.options.keep_orientation && size <= READ_MOST && self.plan.rotation.is_none() {
                    let data = read(self.at + 8, size)?;
                    let tiff = data.strip_prefix(EXIF_PREFIX).unwrap_or(&data);
                    if let Some(turn) = exif::inspect(tiff).ok().and_then(|r| r.orientation).filter(|t| (2..=8).contains(t)) {
                        self.plan.rotation = Some(turn);
                        self.plan.rotation_chunk = 8 + padded(exif::rotation_only(turn).len() as u32);
                        self.plan.removed -= self.plan.rotation_chunk;
                    }
                }
            }
            self.at += whole;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Header,
    Chunk,
    Pass(u64),
    Skip(u64),
    Buffer,
    After,
}

pub struct Webp {
    options: Options,
    plan: Plan,
    state: State,
    head: Vec<u8>,
    fourcc: [u8; 4],
    size: u32,
    pad: u64,
    chunk: Vec<u8>,
    found: Found,
    left: u64,
    trailing: usize,
    rotation_done: bool,
}

impl Webp {
    pub fn new(options: Options, plan: Plan) -> Webp {
        Webp {
            options,
            plan,
            state: State::Header,
            head: Vec::new(),
            fourcc: [0; 4],
            size: 0,
            pad: 0,
            chunk: Vec::new(),
            found: Found::default(),
            left: 0,
            trailing: 0,
            rotation_done: false,
        }
    }

    fn all(&self) -> bool {
        self.options.mode == Mode::All
    }

    fn emit(out: &mut Vec<u8>, fourcc: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(fourcc);
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        if data.len() % 2 == 1 {
            out.push(0);
        }
    }

    /// A chunk read whole: the VP8X header (its flags follow what went), or an
    /// EXIF or XMP chunk to look inside.
    fn buffered(&mut self, out: &mut Vec<u8>) {
        let size = self.size as usize;
        let mut data = self.chunk[..size].to_vec();
        let fourcc = self.fourcc;
        match &fourcc {
            b"VP8X" => {
                if self.all() && !data.is_empty() {
                    if !self.options.keep_icc {
                        data[0] &= !0x20;
                    }
                    data[0] &= !0x04; // XMP is gone
                    if self.plan.rotation.is_none() {
                        data[0] &= !0x08;
                    }
                }
                Webp::emit(out, &fourcc, &data);
            }
            b"EXIF" => {
                let prefix = if data.starts_with(EXIF_PREFIX) { EXIF_PREFIX.len() } else { 0 };
                if self.all() {
                    let report = exif::inspect(&data[prefix..]).unwrap_or_else(|_| exif::unreadable());
                    self.found.location |= report.gps;
                    self.found.camera |= report.camera;
                    self.found.thumbnail |= report.thumbnail;
                    if let Some(turn) = self.plan.rotation.filter(|_| !self.rotation_done) {
                        self.rotation_done = true;
                        Webp::emit(out, &fourcc, &exif::rotation_only(turn));
                    }
                } else {
                    match exif::remove_gps(&mut data[prefix..]) {
                        Ok(had) => {
                            self.found.location |= had;
                            Webp::emit(out, &fourcc, &data);
                        }
                        Err(_) => {
                            self.found.location = true;
                            self.found.camera = true;
                        }
                    }
                }
            }
            _ => {
                // XMP.
                if self.all() {
                    self.found.xmp = true;
                } else {
                    if xmp::blank(&mut data, &xmp::is_location) {
                        self.found.location = true;
                    }
                    Webp::emit(out, &fourcc, &data);
                }
            }
        }
    }
}

impl Filter for Webp {
    fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Bad> {
        let mut at = 0;
        while at < input.len() {
            match self.state {
                State::Header => {
                    let take = (12 - self.head.len()).min(input.len() - at);
                    self.head.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.head.len() == 12 {
                        if &self.head[..4] != b"RIFF" || &self.head[8..12] != b"WEBP" {
                            return Err("not a WebP".into());
                        }
                        let old = u32::from_le_bytes([self.head[4], self.head[5], self.head[6], self.head[7]]) as u64;
                        let new = old.saturating_sub(self.plan.removed);
                        out.extend_from_slice(b"RIFF");
                        out.extend_from_slice(&(new as u32).to_le_bytes());
                        out.extend_from_slice(b"WEBP");
                        self.left = old.saturating_sub(4);
                        self.head.clear();
                        self.state = if self.left >= 8 { State::Chunk } else { State::After };
                    }
                }
                State::Chunk => {
                    let take = (8 - self.head.len()).min(input.len() - at);
                    self.head.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.head.len() == 8 {
                        self.fourcc = [self.head[0], self.head[1], self.head[2], self.head[3]];
                        self.size = u32::from_le_bytes([self.head[4], self.head[5], self.head[6], self.head[7]]);
                        self.pad = self.size as u64 & 1;
                        let whole = self.size as u64 + self.pad;
                        if 8 + whole > self.left {
                            return Err("a WebP chunk runs past the end of the file".into());
                        }
                        self.left -= 8 + whole;
                        let header = std::mem::take(&mut self.head);
                        let all = self.all();
                        let readable = self.size <= READ_MOST;
                        match &self.fourcc {
                            b"VP8X" => {
                                self.chunk.clear();
                                self.state = State::Buffer;
                            }
                            b"EXIF" | b"XMP " if readable => {
                                self.chunk.clear();
                                self.state = State::Buffer;
                            }
                            b"EXIF" | b"XMP " if all => {
                                if &self.fourcc == b"EXIF" {
                                    self.found.camera = true;
                                } else {
                                    self.found.xmp = true;
                                }
                                self.state = State::Skip(whole);
                            }
                            b"EXIF" | b"XMP " => {
                                self.found.location = true;
                                return Err("a WebP's metadata is too large to read".into());
                            }
                            b"ICCP" if !self.options.keep_icc && all => {
                                self.found.other = true;
                                self.state = State::Skip(whole);
                            }
                            b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP" => {
                                out.extend_from_slice(&header);
                                self.state = State::Pass(whole);
                            }
                            _ if all => {
                                self.found.other = true;
                                self.state = State::Skip(whole);
                            }
                            _ => {
                                out.extend_from_slice(&header);
                                self.state = State::Pass(whole);
                            }
                        }
                        if matches!(self.state, State::Pass(0) | State::Skip(0)) {
                            self.state = if self.left >= 8 { State::Chunk } else { State::After };
                        } else if self.state == State::Buffer && whole == 0 {
                            self.buffered(out);
                            self.state = if self.left >= 8 { State::Chunk } else { State::After };
                        }
                    }
                }
                State::Pass(left) => {
                    let take = (left.min((input.len() - at) as u64)) as usize;
                    out.extend_from_slice(&input[at..at + take]);
                    at += take;
                    let left = left - take as u64;
                    self.state = if left > 0 { State::Pass(left) } else if self.left >= 8 { State::Chunk } else { State::After };
                }
                State::Skip(left) => {
                    let take = (left.min((input.len() - at) as u64)) as usize;
                    at += take;
                    let left = left - take as u64;
                    self.state = if left > 0 { State::Skip(left) } else if self.left >= 8 { State::Chunk } else { State::After };
                }
                State::Buffer => {
                    let whole = self.size as usize + self.pad as usize;
                    let take = (whole - self.chunk.len()).min(input.len() - at);
                    self.chunk.extend_from_slice(&input[at..at + take]);
                    at += take;
                    if self.chunk.len() == whole {
                        self.buffered(out);
                        self.chunk.clear();
                        self.state = if self.left >= 8 { State::Chunk } else { State::After };
                    }
                }
                State::After => {
                    let rest = &input[at..];
                    // Whatever the RIFF's size doesn't cover.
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
            return Err("the WebP stops before its chunks do".into());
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

#[cfg(test)]
pub fn chunk(fourcc: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = fourcc.to_vec();
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

#[cfg(test)]
pub fn riff(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 4).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(options: Options, file: &[u8], piece: usize) -> (Vec<u8>, Found) {
        let mut scan = Scan::new(options, file.len() as u64);
        let mut read = |at: u64, len: u32| -> Result<Vec<u8>, Bad> {
            let start = (at as usize).min(file.len());
            Ok(file[start..(start + len as usize).min(file.len())].to_vec())
        };
        while !scan.done {
            scan.step(&mut read, 3).unwrap();
        }
        let mut filter = Webp::new(options, scan.plan);
        let mut out = Vec::new();
        for part in file.chunks(piece) {
            filter.feed(part, &mut out).unwrap();
        }
        filter.finish(&mut out).unwrap();
        (out, filter.found().clone())
    }

    fn exif_block(orientation: u16) -> Vec<u8> {
        // IFD0: make, orientation, GPS pointer; the GPS IFD one in-place entry.
        let mut b = b"MM\0*\0\0\0\x08".to_vec();
        b.extend_from_slice(&3u16.to_be_bytes());
        for (tag, kind, count, value) in [(0x010Fu16, 2u16, 5u32, 50u32), (0x0112, 3, 1, (orientation as u32) << 16), (0x8825, 4, 1, 55)] {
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

    fn sample(orientation: u16) -> Vec<u8> {
        riff(&[
            chunk(b"VP8X", &[0x2C, 0, 0, 0, 1, 0, 0, 1, 0, 0]),
            chunk(b"ICCP", b"profile"),
            chunk(b"VP8 ", &[1, 2, 3, 4, 5]),
            chunk(b"EXIF", &exif_block(orientation)),
            chunk(b"XMP ", br#"<x exif:GPSLatitude="1" xmp:Rating="5"/>"#),
            chunk(b"zzzz", b"private"),
        ])
    }

    #[test]
    fn everything_but_the_picture_goes_and_the_riff_size_follows() {
        let file = sample(1);
        let (out, found) = run(Options::default(), &file, 1_000_000);
        let want = riff(&[chunk(b"VP8X", &[0x20, 0, 0, 0, 1, 0, 0, 1, 0, 0]), chunk(b"ICCP", b"profile"), chunk(b"VP8 ", &[1, 2, 3, 4, 5])]);
        assert_eq!(out, want);
        assert!(found.location && found.camera && found.xmp && found.other, "{found:?}");
    }

    #[test]
    fn it_is_the_same_whatever_the_piece_size() {
        let file = sample(6);
        let (whole, found) = run(Options::default(), &file, 1_000_000);
        for piece in [1, 2, 3, 7, 13] {
            assert_eq!(run(Options::default(), &file, piece), (whole.clone(), found.clone()), "{piece}");
        }
    }

    #[test]
    fn the_rotation_stays_in_a_bare_exif_chunk() {
        let file = sample(6);
        let (out, found) = run(Options::default(), &file, 4);
        assert_eq!(u32::from_le_bytes([out[4], out[5], out[6], out[7]]) as usize, out.len() - 8, "the size matches");
        let at = out.windows(4).position(|w| w == b"EXIF").unwrap();
        let size = u32::from_le_bytes([out[at + 4], out[at + 5], out[at + 6], out[at + 7]]) as usize;
        let report = exif::inspect(&out[at + 8..at + 8 + size]).unwrap();
        assert_eq!((report.orientation, report.gps, report.camera), (Some(6), false, false));
        assert_eq!(out[20] & 0x08, 0x08, "VP8X still says there is EXIF");
        assert!(found.location);
    }

    #[test]
    fn location_only_keeps_the_size_and_blanks_in_place() {
        let file = sample(6);
        let (out, found) = run(Options { mode: Mode::Location, ..Options::default() }, &file, 5);
        assert_eq!(out.len(), file.len());
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(text.contains("Acme") && text.contains("private") && text.contains("xmp:Rating") && !text.contains("GPSLatitude"));
        assert!(found.location && !found.xmp && !found.other);
    }

    #[test]
    fn a_plain_webp_comes_out_the_same() {
        let file = riff(&[chunk(b"VP8 ", &[1, 2, 3, 4, 5, 6])]);
        let (out, found) = run(Options::default(), &file, 3);
        assert_eq!(out, file);
        assert!(!found.any());
    }

    #[test]
    fn broken_files_are_errors() {
        let file = sample(1);
        let mut scan = Scan::new(Options::default(), 10);
        assert!(scan.step(&mut |_, _| Ok(b"nope".to_vec()), 1).is_err());
        for cut in [5, 14, 40] {
            let mut filter = Webp::new(Options::default(), Plan::default());
            let mut out = Vec::new();
            let _ = filter.feed(&file[..cut], &mut out);
            assert!(filter.finish(&mut out).is_err(), "cut at {cut}");
        }
    }
}
