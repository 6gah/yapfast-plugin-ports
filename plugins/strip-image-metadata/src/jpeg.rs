//! JPEG: the segments that are not the picture are taken out, or changed
//! where they stay, and every other byte goes through as it came. The picture
//! (its tables, its frame and its scans) is never decoded or written again.

use crate::exif;
use crate::filter::{Bad, Filter, Found, Mode, Options};
use crate::xmp;

const EXIF: &[u8] = b"Exif\0\0";
const XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const XMP_EXTENSION: &[u8] = b"http://ns.adobe.com/xmp/extension/\0";
const ICC: &[u8] = b"ICC_PROFILE\0";
const PHOTOSHOP: &[u8] = b"Photoshop 3.0\0";

/// How many bytes after the last one of the picture count as something worth
/// naming: a few padding bytes are not.
const TRAILING_WORTH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Start,
    /// Between segments: the next byte is 0xFF.
    Marker,
    /// After 0xFF: the marker's code (0xFF again is a fill byte).
    Code,
    /// The two bytes of a segment's length.
    Length,
    Body,
    /// The picture's scan data, up to the next marker.
    Scan,
    /// 0xFF seen in the scan data.
    ScanFf,
    /// After the end of the picture.
    After,
}

pub struct Jpeg {
    options: Options,
    state: State,
    head: Vec<u8>,
    body: Vec<u8>,
    code: u8,
    need: usize,
    found: Found,
    trailing: usize,
    trailing_loud: bool,
}

impl Jpeg {
    pub fn new(options: Options) -> Jpeg {
        Jpeg {
            options,
            state: State::Start,
            head: Vec::with_capacity(2),
            body: Vec::new(),
            code: 0,
            need: 0,
            found: Found::default(),
            trailing: 0,
            trailing_loud: false,
        }
    }

    fn all(&self) -> bool {
        self.options.mode == Mode::All
    }

    fn put(&self, out: &mut Vec<u8>, body: &[u8]) {
        out.push(0xFF);
        out.push(self.code);
        out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(body);
    }

    /// A whole segment: kept, dropped or changed.
    fn segment(&mut self, out: &mut Vec<u8>) {
        let body = std::mem::take(&mut self.body);
        let code = self.code;
        let all = self.all();
        match code {
            0xE0 if body.starts_with(b"JFIF\0") => self.put(out, &body),
            0xE0 if all => {
                if body.starts_with(b"JFXX\0") {
                    self.found.thumbnail = true;
                } else {
                    self.found.other = true;
                }
            }
            0xE1 if body.starts_with(EXIF) => self.exif(out, body),
            0xE1 if body.starts_with(XMP) || body.starts_with(XMP_EXTENSION) => {
                if all {
                    self.found.xmp = true;
                } else {
                    let mut body = body;
                    let skip = if body.starts_with(XMP) { XMP.len() } else { XMP_EXTENSION.len() };
                    if xmp::blank(&mut body[skip..], &xmp::is_location) {
                        self.found.location = true;
                    }
                    self.put(out, &body);
                }
            }
            0xE2 if body.starts_with(ICC) => {
                if self.options.keep_icc || !all {
                    self.put(out, &body);
                } else {
                    self.found.other = true;
                }
            }
            0xED if body.starts_with(PHOTOSHOP) => {
                if all {
                    self.found.iptc = true;
                } else {
                    let mut body = body;
                    if xmp::blank_iptc_places(&mut body[PHOTOSHOP.len()..]) {
                        self.found.location = true;
                    }
                    self.put(out, &body);
                }
            }
            0xEE if body.starts_with(b"Adobe") => self.put(out, &body),
            0xFE if all => self.found.text = true,
            0xE1..=0xEF if all => self.found.other = true,
            _ => self.put(out, &body),
        }
    }

    fn exif(&mut self, out: &mut Vec<u8>, mut body: Vec<u8>) {
        let tiff = &body[EXIF.len()..];
        if self.all() {
            let report = exif::inspect(tiff).unwrap_or_else(|_| exif::unreadable());
            self.found.location |= report.gps;
            self.found.camera |= report.camera;
            self.found.thumbnail |= report.thumbnail;
            if let Some(turn) = report.orientation.filter(|turn| self.options.keep_orientation && (2..=8).contains(turn)) {
                let mut kept = EXIF.to_vec();
                kept.extend_from_slice(&exif::rotation_only(turn));
                self.put(out, &kept);
            }
            return;
        }
        // Only the location: the GPS block is zeroed in the copy. A block this
        // can't read goes whole, which is more than was asked and never less.
        match exif::remove_gps(&mut body[EXIF.len()..]) {
            Ok(had) => {
                self.found.location |= had;
                self.put(out, &body);
            }
            Err(_) => {
                self.found.location = true;
                self.found.camera = true;
            }
        }
    }
}

impl Filter for Jpeg {
    fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Bad> {
        let mut at = 0;
        while at < input.len() {
            match self.state {
                State::Start => {
                    self.head.push(input[at]);
                    at += 1;
                    if self.head.len() == 2 {
                        if self.head != [0xFF, 0xD8] {
                            return Err("not a JPEG".into());
                        }
                        out.extend_from_slice(&self.head);
                        self.head.clear();
                        self.state = State::Marker;
                    }
                }
                State::Marker => {
                    if input[at] != 0xFF {
                        return Err("a JPEG segment doesn't start with 0xFF".into());
                    }
                    at += 1;
                    self.state = State::Code;
                }
                State::Code => {
                    let code = input[at];
                    at += 1;
                    match code {
                        0xFF => {}
                        0x00 => return Err("a JPEG marker has code 0".into()),
                        0x01 | 0xD0..=0xD8 => {
                            out.extend_from_slice(&[0xFF, code]);
                            self.state = State::Marker;
                        }
                        0xD9 => {
                            out.extend_from_slice(&[0xFF, 0xD9]);
                            self.state = State::After;
                        }
                        _ => {
                            self.code = code;
                            self.head.clear();
                            self.state = State::Length;
                        }
                    }
                }
                State::Length => {
                    self.head.push(input[at]);
                    at += 1;
                    if self.head.len() == 2 {
                        let length = u16::from_be_bytes([self.head[0], self.head[1]]) as usize;
                        if length < 2 {
                            return Err("a JPEG segment is shorter than its length".into());
                        }
                        self.head.clear();
                        self.need = length - 2;
                        self.body.clear();
                        self.state = State::Body;
                        if self.need == 0 {
                            self.finish_segment(out);
                        }
                    }
                }
                State::Body => {
                    let take = self.need.min(input.len() - at);
                    self.body.extend_from_slice(&input[at..at + take]);
                    at += take;
                    self.need -= take;
                    if self.need == 0 {
                        self.finish_segment(out);
                    }
                }
                State::Scan => {
                    match input[at..].iter().position(|byte| *byte == 0xFF) {
                        Some(run) => {
                            out.extend_from_slice(&input[at..at + run]);
                            at += run + 1;
                            self.state = State::ScanFf;
                        }
                        None => {
                            out.extend_from_slice(&input[at..]);
                            at = input.len();
                        }
                    }
                }
                State::ScanFf => {
                    let next = input[at];
                    match next {
                        0x00 | 0xD0..=0xD7 => {
                            out.extend_from_slice(&[0xFF, next]);
                            at += 1;
                            self.state = State::Scan;
                        }
                        0xFF => {
                            out.push(0xFF);
                            at += 1;
                        }
                        _ => {
                            // A marker: the 0xFF was its first byte, and the code is next.
                            self.state = State::Code;
                        }
                    }
                }
                State::After => {
                    let rest = &input[at..];
                    self.trailing += rest.len();
                    self.trailing_loud |= rest.iter().any(|byte| *byte != 0 && !byte.is_ascii_whitespace());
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
        if self.all() && self.options.trailing && self.trailing > TRAILING_WORTH && self.trailing_loud {
            self.found.trailing = true;
        }
        match self.state {
            State::Marker | State::Scan | State::ScanFf | State::After => Ok(()),
            _ => Err("the JPEG stops in the middle of a segment".into()),
        }
    }

    fn found(&self) -> &Found {
        &self.found
    }
}

impl Jpeg {
    fn finish_segment(&mut self, out: &mut Vec<u8>) {
        self.segment(out);
        self.state = if self.code == 0xDA { State::Scan } else { State::Marker };
    }
}

#[cfg(test)]
pub fn build(segments: &[(u8, Vec<u8>)], scan: &[u8], trailing: &[u8]) -> Vec<u8> {
    let mut out = vec![0xFF, 0xD8];
    for (code, body) in segments {
        out.extend_from_slice(&[0xFF, *code]);
        out.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
        out.extend_from_slice(body);
    }
    out.extend_from_slice(&[0xFF, 0xDA, 0, 4, 1, 2]);
    out.extend_from_slice(scan);
    out.extend_from_slice(&[0xFF, 0xD9]);
    out.extend_from_slice(trailing);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(options: Options, file: &[u8], piece: usize) -> (Vec<u8>, Found) {
        let mut filter = Jpeg::new(options);
        let mut out = Vec::new();
        for chunk in file.chunks(piece) {
            filter.feed(chunk, &mut out).unwrap();
        }
        filter.finish(&mut out).unwrap();
        (out, filter.found().clone())
    }

    fn exif_with_gps() -> Vec<u8> {
        // IFD0: make, orientation 6, GPS pointer; GPS IFD with one in-place entry.
        let mut b = b"Exif\0\0MM\0*\0\0\0\x08".to_vec();
        b.extend_from_slice(&3u16.to_be_bytes());
        for (tag, kind, count, value) in [(0x010Fu16, 2u16, 5u32, 50u32), (0x0112, 3, 1, 0x0006_0000), (0x8825, 4, 1, 55)] {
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

    fn sample() -> Vec<u8> {
        build(
            &[
                (0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0".to_vec()),
                (0xE1, exif_with_gps()),
                (0xE1, [XMP, br#"<x exif:GPSLatitude="1" dc:title="t"/>"#.as_slice()].concat()),
                (0xE2, [ICC, b"profile"].concat()),
                (0xED, [PHOTOSHOP, b"8BIM\x04\x04\0\0\0\0\0\0"].concat()),
                (0xFE, b"made with a phone".to_vec()),
                (0xDB, vec![0; 65]),
                (0xC0, vec![8, 0, 1, 0, 1, 1, 1, 0x11, 0]),
            ],
            &[0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD3, 0x56],
            &[b'X'; 40],
        )
    }

    #[test]
    fn everything_but_the_picture_goes() {
        let file = sample();
        let (out, found) = run(Options::default(), &file, 1_000_000);
        let text = String::from_utf8_lossy(&out).into_owned();
        for gone in ["Acme", "GPSLatitude", "made with a phone", "8BIM", "XXXX"] {
            assert!(!text.contains(gone), "{gone}");
        }
        assert!(text.contains("JFIF") && text.contains("ICC_PROFILE"), "the colour profile stays");
        assert!(out.windows(7).any(|w| w == [0x12, 0xFF, 0x00, 0x34, 0xFF, 0xD3, 0x56]), "the scan is as it was");
        assert!(found.location && found.camera && found.xmp && found.iptc && found.text && found.trailing, "{found:?}");
        // The rotation stays, alone.
        let at = out.windows(6).position(|w| w == EXIF).expect("a bare EXIF block stays");
        let report = exif::inspect(&out[at + 6..]).unwrap();
        assert_eq!((report.orientation, report.gps, report.camera), (Some(6), false, false));
        assert!(out.ends_with(&[0x56, 0xFF, 0xD9]), "ends at the picture's end");
    }

    #[test]
    fn it_is_the_same_whatever_the_piece_size() {
        let file = sample();
        let (whole, found) = run(Options::default(), &file, 1_000_000);
        for piece in [1, 2, 3, 5, 7, 64] {
            let (out, again) = run(Options::default(), &file, piece);
            assert_eq!(out, whole, "pieces of {piece}");
            assert_eq!(again, found);
        }
    }

    #[test]
    fn options_keep_what_they_say() {
        let file = sample();
        let (out, _) = run(Options { keep_orientation: false, keep_icc: false, trailing: false, ..Options::default() }, &file, 100);
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(!text.contains("ICC_PROFILE") && !text.contains("Exif"), "no profile, no rotation");
        assert!(out.ends_with(&[b'X'; 40]), "the trailing bytes stay");
    }

    #[test]
    fn location_only_zeroes_the_gps_and_leaves_the_rest() {
        let file = sample();
        let (out, found) = run(Options { mode: Mode::Location, ..Options::default() }, &file, 11);
        assert_eq!(out.len(), file.len(), "only blanked in place");
        let text = String::from_utf8_lossy(&out).into_owned();
        assert!(text.contains("Acme") && text.contains("made with a phone") && text.contains("dc:title=\"t\""), "the rest stays");
        assert!(!text.contains("GPSLatitude"));
        assert!(found.location && !found.camera && !found.xmp && !found.text && !found.trailing, "{found:?}");
        let at = out.windows(6).position(|w| w == EXIF).unwrap();
        let report = exif::inspect(&out[at + 6..]).unwrap();
        assert!(!report.gps && report.camera && report.orientation == Some(6));
    }

    #[test]
    fn a_file_with_nothing_to_remove_comes_out_the_same() {
        let plain = build(&[(0xE0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0".to_vec()), (0xDB, vec![0; 65])], &[1, 2, 3], &[]);
        let (out, found) = run(Options::default(), &plain, 4);
        assert_eq!(out, plain);
        assert!(!found.any());
    }

    #[test]
    fn broken_files_are_errors() {
        let mut filter = Jpeg::new(Options::default());
        assert!(filter.feed(b"GIF89a", &mut Vec::new()).is_err());
        let file = sample();
        for cut in [3, 10, 30, 100] {
            let mut filter = Jpeg::new(Options::default());
            let mut out = Vec::new();
            filter.feed(&file[..cut], &mut out).unwrap();
            assert!(filter.finish(&mut out).is_err(), "cut at {cut}");
        }
    }
}
