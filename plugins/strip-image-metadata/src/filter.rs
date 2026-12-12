//! What every format's filter shares: the options, what was found, and a
//! filter that takes a file a piece at a time.
//!
//! A filter is pushed the file's bytes in order, as many at a time as the host
//! hands over, and pushes back the bytes of the file that goes in its place.
//! Nothing here holds a whole file: a piece of a picture's pixels goes straight
//! through, and only the small parts that hold metadata are kept to be read.

/// How much to take out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Everything that is not the picture.
    All,
    /// Only where the picture was taken.
    Location,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub mode: Mode,
    /// Leave a JPEG's rotation, which turns the picture the right way up.
    pub keep_orientation: bool,
    /// Leave the colour profile, which the colours need.
    pub keep_icc: bool,
    /// Take out what follows the picture's last byte (a motion photo's video).
    pub trailing: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { mode: Mode::All, keep_orientation: true, keep_icc: true, trailing: true }
    }
}

/// What a file held that is gone from the copy that goes up.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Where it was taken: GPS, and the place names a photo editor writes.
    pub location: bool,
    /// What took it and when: the rest of EXIF, a PNG's time stamp.
    pub camera: bool,
    /// A little copy of the picture inside the metadata.
    pub thumbnail: bool,
    pub xmp: bool,
    pub iptc: bool,
    /// Comments and text chunks: what a program or a person wrote in it.
    pub text: bool,
    /// Anything else that is not the picture: private chunks, maker data, a
    /// second picture.
    pub other: bool,
    /// Bytes after the picture's end.
    pub trailing: bool,
}

impl Found {
    pub fn any(&self) -> bool {
        *self != Found::default()
    }

    /// In words, for a toast or the question: "location, camera and date and XMP".
    pub fn words(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.location {
            parts.push("location");
        }
        if self.camera {
            parts.push("camera and date");
        }
        if self.thumbnail {
            parts.push("a thumbnail");
        }
        if self.xmp {
            parts.push("XMP");
        }
        if self.iptc {
            parts.push("IPTC");
        }
        if self.text {
            parts.push("text");
        }
        if self.trailing {
            parts.push("data after the picture");
        }
        if self.other {
            parts.push("other hidden data");
        }
        match parts.len() {
            0 => String::new(),
            1 => parts[0].to_owned(),
            n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]),
        }
    }
}

/// Why a file could not be cleaned.
pub type Bad = String;

pub trait Filter {
    /// The next bytes of the file; what goes in its place is appended to `out`.
    fn feed(&mut self, input: &[u8], out: &mut Vec<u8>) -> Result<(), Bad>;
    /// The file is over: whatever is still held goes out, and a file that
    /// stopped short is an error.
    fn finish(&mut self, out: &mut Vec<u8>) -> Result<(), Bad>;
    fn found(&self) -> &Found;
}

/// The kinds of picture the plugin cleans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Png,
    Webp,
    Gif,
}

impl Kind {
    /// By the first bytes of the file, never by its name.
    pub fn sniff(head: &[u8]) -> Option<Kind> {
        if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Kind::Jpeg)
        } else if head.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(Kind::Png)
        } else if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
            Some(Kind::Webp)
        } else if head.starts_with(b"GIF87a") || head.starts_with(b"GIF89a") {
            Some(Kind::Gif)
        } else {
            None
        }
    }
}

/// What a file's name and type say it is, to decide whether to hold it at all
/// (the bytes decide what it is once it is held).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guess {
    /// One of the four.
    Handled,
    /// A picture whose metadata this plugin can't take out (HEIC, TIFF, ...).
    Unsupported,
    /// Not a picture, or one with nothing to take out.
    Other,
}

pub fn guess(name: &str, content_type: &str) -> Guess {
    let lower = name.to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    let content_type = content_type.to_ascii_lowercase();
    if matches!(extension, "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "apng" | "webp" | "gif")
        || matches!(content_type.as_str(), "image/jpeg" | "image/jpg" | "image/png" | "image/apng" | "image/webp" | "image/gif")
    {
        return Guess::Handled;
    }
    if matches!(
        extension,
        "heic" | "heif" | "hif" | "avif" | "tif" | "tiff" | "jxl" | "dng" | "cr2" | "cr3" | "nef" | "arw" | "orf" | "rw2" | "raf" | "srw" | "pef"
    ) || matches!(content_type.as_str(), "image/heic" | "image/heif" | "image/avif" | "image/tiff" | "image/jxl" | "image/x-adobe-dng")
    {
        return Guess::Unsupported;
    }
    Guess::Other
}

pub fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_list_what_went() {
        assert_eq!(Found::default().words(), "");
        assert_eq!(Found { location: true, ..Found::default() }.words(), "location");
        assert_eq!(Found { location: true, camera: true, ..Found::default() }.words(), "location and camera and date");
        assert_eq!(Found { location: true, camera: true, xmp: true, ..Found::default() }.words(), "location, camera and date and XMP");
        assert!(!Found::default().any());
    }

    #[test]
    fn kinds_are_told_by_their_bytes() {
        assert_eq!(Kind::sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Kind::Jpeg));
        assert_eq!(Kind::sniff(b"\x89PNG\r\n\x1a\n...."), Some(Kind::Png));
        assert_eq!(Kind::sniff(b"RIFF\x10\0\0\0WEBPVP8 "), Some(Kind::Webp));
        assert_eq!(Kind::sniff(b"GIF89a.."), Some(Kind::Gif));
        assert_eq!(Kind::sniff(b"hello"), None);
    }

    #[test]
    fn names_and_types_guess() {
        assert_eq!(guess("Me.JPG", ""), Guess::Handled);
        assert_eq!(guess("x", "image/png"), Guess::Handled);
        assert_eq!(guess("IMG_1.HEIC", "image/heic"), Guess::Unsupported);
        assert_eq!(guess("notes.txt", "text/plain"), Guess::Other);
        assert_eq!(guess("clip.mp4", "video/mp4"), Guess::Other);
        assert_eq!(guess("icon.svg", "image/svg+xml"), Guess::Other);
    }
}
