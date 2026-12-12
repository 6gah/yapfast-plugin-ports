//! XMP and IPTC: finding the places in them and blanking those, so the block
//! keeps its length and everything else in it.

fn is_name(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'.' | b'-')
}

/// Whether a property is about where the picture was taken: GPS (`exif:GPSLatitude`,
/// a drone's `drone-dji:GpsLongitude`) or the place names a photo editor writes.
pub fn is_location(name: &str) -> bool {
    let local = name.rsplit(':').next().unwrap_or(name);
    local.starts_with("GPS")
        || local.starts_with("Gps")
        || matches!(
            local,
            "City" | "State" | "Country" | "CountryCode" | "Location" | "Sublocation" | "SubLocation" | "ProvinceState" | "CountryName" | "LocationShown" | "LocationCreated"
        )
}

/// Blanks, with spaces, every attribute and element of XMP text whose name
/// `matches`. The packet's length stays, as XMP allows padding. Whether any
/// went.
pub fn blank(xmp: &mut [u8], matches: &dyn Fn(&str) -> bool) -> bool {
    let mut any = false;
    let mut at = 0;
    while at < xmp.len() {
        match xmp[at] {
            b'<' => {
                // An element: `<name ...>`, or a closing tag we step over.
                let start = at + 1;
                if xmp.get(start).is_some_and(|b| *b == b'/' || *b == b'?' || *b == b'!') {
                    at += 1;
                    continue;
                }
                let mut end = start;
                while end < xmp.len() && is_name(xmp[end]) {
                    end += 1;
                }
                let name = String::from_utf8_lossy(&xmp[start..end]).into_owned();
                if !name.is_empty() && matches(&name) {
                    // To its end: `/>`, or the closing tag.
                    let close = format!("</{name}>");
                    let tag_end = xmp[end..].iter().position(|b| *b == b'>').map(|p| end + p);
                    let stop = match tag_end {
                        Some(gt) if gt > 0 && xmp[gt - 1] == b'/' => Some(gt + 1),
                        Some(gt) => find(&xmp[gt..], close.as_bytes()).map(|p| gt + p + close.len()).or(Some(gt + 1)),
                        None => None,
                    };
                    if let Some(stop) = stop {
                        xmp[at..stop].fill(b' ');
                        any = true;
                        at = stop;
                        continue;
                    }
                }
                // Attributes of this element, up to its `>`.
                let Some(gt) = xmp[end..].iter().position(|b| *b == b'>').map(|p| end + p) else {
                    break;
                };
                let mut cursor = end;
                while cursor < gt {
                    if !xmp[cursor].is_ascii_whitespace() {
                        cursor += 1;
                        continue;
                    }
                    let name_start = cursor + 1;
                    let mut name_end = name_start;
                    while name_end < gt && is_name(xmp[name_end]) {
                        name_end += 1;
                    }
                    if name_end == name_start || xmp.get(name_end) != Some(&b'=') {
                        cursor += 1;
                        continue;
                    }
                    let quote = xmp.get(name_end + 1).copied().filter(|q| *q == b'"' || *q == b'\'');
                    let Some(quote) = quote else {
                        cursor = name_end;
                        continue;
                    };
                    let value_end = xmp[name_end + 2..].iter().position(|b| *b == quote).map(|p| name_end + 2 + p);
                    let Some(value_end) = value_end else { break };
                    let attribute = String::from_utf8_lossy(&xmp[name_start..name_end]).into_owned();
                    if matches(&attribute) {
                        xmp[name_start..=value_end].fill(b' ');
                        any = true;
                    }
                    cursor = value_end + 1;
                }
                at = gt + 1;
            }
            _ => at += 1,
        }
    }
    any
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| window == needle)
}

/// Whether XMP text holds any location property, without changing it.
pub fn has_location(xmp: &[u8]) -> bool {
    let mut copy = xmp.to_vec();
    blank(&mut copy, &is_location)
}

/// Blanks the place names in a Photoshop resource block's IPTC data (the
/// city, sub-location, state, country name and code, and the content
/// location): each with spaces of its own length. Whether any was there.
pub fn blank_iptc_places(block: &mut [u8]) -> bool {
    let mut any = false;
    let mut at = 0;
    while at + 12 <= block.len() && &block[at..at + 4] == b"8BIM" {
        let id = u16::from_be_bytes([block[at + 4], block[at + 5]]);
        let name_len = block[at + 6] as usize;
        let mut cursor = at + 7 + name_len;
        if (1 + name_len) % 2 == 1 {
            cursor += 1;
        }
        if cursor + 4 > block.len() {
            break;
        }
        let size = u32::from_be_bytes([block[cursor], block[cursor + 1], block[cursor + 2], block[cursor + 3]]) as usize;
        let data = cursor + 4;
        let Some(end) = data.checked_add(size).filter(|end| *end <= block.len()) else { break };
        if id == 0x0404 {
            any |= blank_iptc_datasets(&mut block[data..end]);
        }
        at = end + (size % 2);
    }
    any
}

fn blank_iptc_datasets(iptc: &mut [u8]) -> bool {
    let mut any = false;
    let mut at = 0;
    while at + 5 <= iptc.len() && iptc[at] == 0x1C {
        let record = iptc[at + 1];
        let dataset = iptc[at + 2];
        let size = u16::from_be_bytes([iptc[at + 3], iptc[at + 4]]);
        if size & 0x8000 != 0 {
            break; // an extended length: not written by a photo editor for these
        }
        let end = at + 5 + size as usize;
        if end > iptc.len() {
            break;
        }
        // Record 2: 26 content location code, 27 content location name, 90 city, 92 sub-location,
        // 95 province or state, 100 country code, 101 country name.
        if record == 2 && matches!(dataset, 26 | 27 | 90 | 92 | 95 | 100 | 101) && iptc[at + 5..end].iter().any(|byte| *byte != b' ') {
            iptc[at + 5..end].fill(b' ');
            any = true;
        }
        at = end;
    }
    any
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> (String, bool) {
        let mut bytes = text.as_bytes().to_vec();
        let any = blank(&mut bytes, &is_location);
        (String::from_utf8(bytes).unwrap(), any)
    }

    #[test]
    fn attributes_and_elements_about_places_are_blanked() {
        let xmp = r#"<rdf:Description rdf:about="" xmlns:exif="e" exif:GPSLatitude="51,30.1N" exif:ExposureTime="1/100" photoshop:City="Paris"><exif:GPSLongitude>0,7.5W</exif:GPSLongitude><dc:title>Hi</dc:title><exif:GPSAltitude/></rdf:Description>"#;
        let (out, any) = run(xmp);
        assert!(any);
        assert_eq!(out.len(), xmp.len(), "the packet keeps its length");
        for gone in ["GPSLatitude", "51,30.1N", "City", "Paris", "GPSLongitude", "0,7.5W", "GPSAltitude"] {
            assert!(!out.contains(gone), "{gone} in {out}");
        }
        for stays in ["exif:ExposureTime=\"1/100\"", "<dc:title>Hi</dc:title>", "xmlns:exif=\"e\"", "rdf:about=\"\""] {
            assert!(out.contains(stays), "{stays} in {out}");
        }
    }

    #[test]
    fn nothing_found_changes_nothing() {
        let xmp = r#"<x:xmpmeta><rdf:Description xmp:Rating="5" dc:creator="Ann"/></x:xmpmeta>"#;
        let (out, any) = run(xmp);
        assert!(!any);
        assert_eq!(out, xmp);
        assert!(!has_location(xmp.as_bytes()));
        assert!(has_location(br#"<a gpx:GpsLatitude="1"/>"#));
    }

    #[test]
    fn broken_text_is_not_a_panic() {
        for text in ["<", "<a", "<a b=", "<a b=\"", "<exif:GPSLatitude>", "<exif:GPSLatitude", "</", "<a exif:GPSX=\"1", "\u{0}<\u{0}"] {
            let _ = run(text);
        }
    }

    #[test]
    fn iptc_places_are_blanked_where_they_are() {
        let mut iptc = vec![];
        for (dataset, text) in [(5u8, "Title"), (90, "Paris"), (101, "France"), (80, "Ann")] {
            iptc.extend_from_slice(&[0x1C, 2, dataset]);
            iptc.extend_from_slice(&(text.len() as u16).to_be_bytes());
            iptc.extend_from_slice(text.as_bytes());
        }
        let mut block = b"8BIM\x04\x04\0\0".to_vec();
        block.extend_from_slice(&(iptc.len() as u32).to_be_bytes());
        block.extend_from_slice(&iptc);
        if iptc.len() % 2 == 1 {
            block.push(0);
        }
        // A resource before it, with a name, to walk past.
        let mut all = b"8BIM\x03\xED\x02ab\0\0\0\0\x02\0\x48".to_vec();
        all.extend_from_slice(&block);
        assert!(blank_iptc_places(&mut all));
        let text = String::from_utf8_lossy(&all).into_owned();
        assert!(!text.contains("Paris") && !text.contains("France"), "{text}");
        assert!(text.contains("Title") && text.contains("Ann"), "{text}");
        assert!(!blank_iptc_places(&mut all), "nothing left");
        for cut in 0..all.len() {
            let mut piece = all[..cut].to_vec();
            blank_iptc_places(&mut piece);
        }
    }
}
