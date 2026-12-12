//! EXIF, as a TIFF structure: finding the rotation, taking out the GPS part,
//! and writing a bare one with the rotation alone.
//!
//! Every read is bounds-checked: a file made to confuse this finds an error,
//! never a panic, and the caller drops the whole block when it can't be read.

use crate::filter::Bad;

/// What the first IFD held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub gps: bool,
    /// Any tag other than the rotation and the GPS pointer: make, model, date,
    /// the Exif sub-IFD, the maker's notes ...
    pub camera: bool,
    /// A second IFD (the thumbnail) follows.
    pub thumbnail: bool,
    pub orientation: Option<u16>,
}

struct Tiff<'a> {
    bytes: &'a [u8],
    big: bool,
}

impl Tiff<'_> {
    fn u16(&self, at: usize) -> Option<u16> {
        let b = self.bytes.get(at..at.checked_add(2)?)?;
        Some(if self.big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) })
    }

    fn u32(&self, at: usize) -> Option<u32> {
        let b = self.bytes.get(at..at.checked_add(4)?)?;
        let array = [b[0], b[1], b[2], b[3]];
        Some(if self.big { u32::from_be_bytes(array) } else { u32::from_le_bytes(array) })
    }
}

fn open(bytes: &[u8]) -> Result<Tiff<'_>, Bad> {
    let big = match bytes.get(..2) {
        Some(b"MM") => true,
        Some(b"II") => false,
        _ => return Err("EXIF has no byte order".into()),
    };
    let tiff = Tiff { bytes, big };
    if tiff.u16(2) != Some(42) {
        return Err("EXIF has no TIFF header".into());
    }
    Ok(tiff)
}

fn type_size(kind: u16) -> usize {
    match kind {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 | 13 => 4,
        5 | 10 | 12 | 16 | 17 | 18 => 8,
        _ => 1,
    }
}

/// The first IFD: where it is and how many entries, checked to fit.
fn ifd0(tiff: &Tiff<'_>) -> Result<(usize, usize), Bad> {
    let at = tiff.u32(4).ok_or("EXIF has no first IFD")? as usize;
    let count = tiff.u16(at).ok_or("EXIF's first IFD is cut short")? as usize;
    let end = at.checked_add(2 + count * 12 + 4).ok_or("EXIF's first IFD is too long")?;
    if end > tiff.bytes.len() {
        return Err("EXIF's first IFD is cut short".into());
    }
    Ok((at, count))
}

/// What a block that can't be read held: something, which goes.
pub fn unreadable() -> Report {
    Report { camera: true, ..Report::default() }
}

/// What the TIFF holds, without changing it.
pub fn inspect(bytes: &[u8]) -> Result<Report, Bad> {
    let tiff = open(bytes)?;
    let (at, count) = ifd0(&tiff)?;
    let mut report = Report::default();
    let mut others = 0;
    for index in 0..count {
        let entry = at + 2 + index * 12;
        match tiff.u16(entry) {
            Some(0x8825) => report.gps = true,
            Some(0x0112) => {
                if tiff.u16(entry + 2) == Some(3) && tiff.u32(entry + 4) == Some(1) {
                    report.orientation = tiff.u16(entry + 8);
                }
            }
            _ => others += 1,
        }
    }
    report.camera = others > 0;
    report.thumbnail = tiff.u32(at + 2 + count * 12).is_some_and(|next| next != 0);
    Ok(report)
}

/// Takes the GPS IFD out of the TIFF, in place: its entry is gone from the
/// first IFD and every byte of the GPS IFD and its values is zero. Nothing
/// else moves, so every other offset in the block still points where it did.
pub fn remove_gps(bytes: &mut [u8]) -> Result<bool, Bad> {
    let (at, count, gps_at, entry_at, big) = {
        let tiff = open(bytes)?;
        let (at, count) = ifd0(&tiff)?;
        let mut found = None;
        for index in 0..count {
            let entry = at + 2 + index * 12;
            if tiff.u16(entry) == Some(0x8825) {
                found = Some((entry, tiff.u32(entry + 8).ok_or("EXIF's GPS pointer is cut short")? as usize));
                break;
            }
        }
        let Some((entry_at, gps_at)) = found else { return Ok(false) };
        (at, count, gps_at, entry_at, tiff.big)
    };
    // Zero the GPS IFD's values, then the IFD.
    let mut zero: Vec<(usize, usize)> = Vec::new();
    {
        let tiff = Tiff { bytes, big };
        if let Some(entries) = tiff.u16(gps_at) {
            let entries = entries as usize;
            let end = gps_at.saturating_add(2 + entries * 12 + 4).min(bytes.len());
            for index in 0..entries {
                let entry = gps_at + 2 + index * 12;
                let (Some(kind), Some(items)) = (tiff.u16(entry + 2), tiff.u32(entry + 4)) else { break };
                let size = type_size(kind).saturating_mul(items as usize);
                if size > 4
                    && let Some(offset) = tiff.u32(entry + 8)
                {
                    let offset = offset as usize;
                    if let Some(stop) = offset.checked_add(size).filter(|stop| *stop <= bytes.len()) {
                        zero.push((offset, stop));
                    }
                }
            }
            zero.push((gps_at, end));
        }
    }
    for (from, to) in zero {
        bytes[from..to].fill(0);
    }
    // Take the entry out of the first IFD: the ones after it move up, and the
    // pointer to the next IFD with them.
    let ifd_end = at + 2 + count * 12 + 4;
    bytes.copy_within(entry_at + 12..ifd_end, entry_at);
    bytes[ifd_end - 12..ifd_end].fill(0);
    let new_count = (count - 1) as u16;
    let raw = if big { new_count.to_be_bytes() } else { new_count.to_le_bytes() };
    bytes[at..at + 2].copy_from_slice(&raw);
    Ok(true)
}

/// A TIFF block that holds only the rotation.
pub fn rotation_only(orientation: u16) -> Vec<u8> {
    let mut out = Vec::with_capacity(26);
    out.extend_from_slice(b"MM\0*\0\0\0\x08\0\x01");
    out.extend_from_slice(&0x0112u16.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes());
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&orientation.to_be_bytes());
    out.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A TIFF with: IFD0 = make (ascii, offset), orientation 6, GPS pointer; GPS IFD = two entries, one with
    /// a value out of line; then the data.
    fn sample(big: bool) -> Vec<u8> {
        let w16 = |v: u16| if big { v.to_be_bytes() } else { v.to_le_bytes() };
        let w32 = |v: u32| if big { v.to_be_bytes() } else { v.to_le_bytes() };
        let mut b = Vec::new();
        b.extend_from_slice(if big { b"MM" } else { b"II" });
        b.extend_from_slice(&w16(42));
        b.extend_from_slice(&w32(8));
        // IFD0 at 8: 3 entries (2 + 36 + 4 = 42) -> ends at 50.
        b.extend_from_slice(&w16(3));
        for (tag, kind, count, value) in [(0x010F, 2u16, 6u32, 50u32), (0x0112, 3, 1, 6), (0x8825, 4, 1, 56)] {
            b.extend_from_slice(&w16(tag));
            b.extend_from_slice(&w16(kind));
            b.extend_from_slice(&w32(count));
            if tag == 0x0112 {
                b.extend_from_slice(&w16(value as u16));
                b.extend_from_slice(&[0, 0]);
            } else {
                b.extend_from_slice(&w32(value));
            }
        }
        b.extend_from_slice(&w32(0));
        assert_eq!(b.len(), 50);
        b.extend_from_slice(b"Acme\0\0"); // 50..56
        // GPS IFD at 56: 2 entries: version (4 bytes in place), latitude (3 rationals = 24 bytes at 86).
        b.extend_from_slice(&w16(2));
        b.extend_from_slice(&w16(0));
        b.extend_from_slice(&w16(1));
        b.extend_from_slice(&w32(4));
        b.extend_from_slice(&[2, 3, 0, 0]);
        b.extend_from_slice(&w16(2));
        b.extend_from_slice(&w16(5));
        b.extend_from_slice(&w32(3));
        b.extend_from_slice(&w32(86));
        b.extend_from_slice(&w32(0));
        assert_eq!(b.len(), 56 + 2 + 24 + 4);
        b.extend_from_slice(&[0x11; 24]);
        b
    }

    #[test]
    fn it_reads_what_is_there() {
        for big in [true, false] {
            let report = inspect(&sample(big)).unwrap();
            assert!(report.gps && report.camera && !report.thumbnail, "{report:?}");
            assert_eq!(report.orientation, Some(6));
        }
    }

    #[test]
    fn gps_is_zeroed_and_its_entry_taken_out() {
        for big in [true, false] {
            let mut tiff = sample(big);
            let before = tiff.len();
            assert!(remove_gps(&mut tiff).unwrap());
            assert_eq!(tiff.len(), before);
            let report = inspect(&tiff).unwrap();
            assert!(!report.gps && report.camera, "the make stays: {report:?}");
            assert_eq!(report.orientation, Some(6));
            assert!(tiff[56..].iter().all(|b| *b == 0), "the GPS IFD and its values are zero: {:?}", &tiff[56..]);
            assert_eq!(&tiff[50..56], b"Acme\0\0", "the make's value stays where it was");
            assert!(!remove_gps(&mut tiff).unwrap(), "nothing left to take out");
        }
    }

    #[test]
    fn a_cut_short_block_is_an_error_not_a_panic() {
        let tiff = sample(true);
        for cut in [0, 1, 3, 7, 9, 20, 49] {
            assert!(inspect(&tiff[..cut]).is_err() || cut >= 50, "{cut}");
            let mut copy = tiff[..cut].to_vec();
            let _ = remove_gps(&mut copy);
        }
        let mut pointing_past = sample(true);
        pointing_past[8 + 2 + 24 + 8..8 + 2 + 24 + 12].copy_from_slice(&0xFFFF_FFF0u32.to_be_bytes());
        assert!(remove_gps(&mut pointing_past).unwrap(), "a pointer past the end only skips the zeroing");
        let mut loops = vec![b'M', b'M', 0, 42, 0xFF, 0xFF, 0xFF, 0xFF];
        assert!(remove_gps(&mut loops).is_err());
    }

    #[test]
    fn the_rotation_alone_is_a_valid_block() {
        let tiff = rotation_only(8);
        let report = inspect(&tiff).unwrap();
        assert_eq!((report.orientation, report.gps, report.camera, report.thumbnail), (Some(8), false, false, false));
    }
}
