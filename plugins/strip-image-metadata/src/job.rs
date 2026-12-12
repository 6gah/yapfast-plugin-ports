//! One file being cleaned: read a piece, push it through the format's filter,
//! write what comes out, a few pieces at a time so no one call runs long.

use crate::filter::{Bad, Filter, Found, Kind, Options};
use crate::gif::Gif;
use crate::jpeg::Jpeg;
use crate::png::Png;
use crate::webp::{Plan, Scan, Webp};

/// How much one read moves. Each piece goes through the host as base64 and
/// back, so a few of them are as much as a timer's quarter second allows on a
/// busy machine: a step is one.
pub const PIECE: u32 = 128 * 1024;

/// Where the file's bytes come from and the new ones go.
pub trait Io {
    /// Up to `length` bytes from `offset`, the file's whole size and whether
    /// this reaches its end.
    fn read(&mut self, offset: u64, length: u32) -> Result<(Vec<u8>, u64, bool), Bad>;
    /// The next bytes of the new file, which start at `offset`.
    fn write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Bad>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The file had nothing to take out: it goes as it is.
    Nothing(Kind),
    /// A new file was written without these.
    Cleaned { kind: Kind, found: Found, before: u64, after: u64 },
    /// A kind of picture the person turned off.
    Skipped(Kind),
    /// Not one of the four, whatever its name said.
    Unknown,
}

pub enum Step {
    More,
    Done(Outcome),
}

enum Phase {
    Sniff,
    /// WebP only: the chunk headers, read before anything is written.
    Scan(Scan),
    Copy,
}

pub struct Job {
    pub upload: u64,
    options: Options,
    /// Which kinds are on: JPEG, PNG, WebP, GIF.
    kinds: [bool; 4],
    /// Read it through and say what is in it, writing nothing.
    dry: bool,
    phase: Phase,
    kind: Option<Kind>,
    filter: Option<Box<dyn Filter>>,
    read_at: u64,
    wrote: u64,
    size: u64,
    out: Vec<u8>,
}

impl Job {
    pub fn new(upload: u64, options: Options, kinds: [bool; 4], dry: bool) -> Job {
        Job { upload, options, kinds, dry, phase: Phase::Sniff, kind: None, filter: None, read_at: 0, wrote: 0, size: 0, out: Vec::new() }
    }

    fn on(&self, kind: Kind) -> bool {
        self.kinds[match kind {
            Kind::Jpeg => 0,
            Kind::Png => 1,
            Kind::Webp => 2,
            Kind::Gif => 3,
        }]
    }

    /// Up to `pieces` pieces, or 30 chunk headers.
    pub fn step(&mut self, io: &mut dyn Io, pieces: usize) -> Result<Step, Bad> {
        if let Phase::Sniff = self.phase {
            let (head, size, _) = io.read(0, 16)?;
            self.size = size;
            let Some(kind) = Kind::sniff(&head) else { return Ok(Step::Done(Outcome::Unknown)) };
            if !self.on(kind) {
                return Ok(Step::Done(Outcome::Skipped(kind)));
            }
            self.kind = Some(kind);
            match kind {
                Kind::Webp => self.phase = Phase::Scan(Scan::new(self.options, size)),
                _ => {
                    self.filter = Some(match kind {
                        Kind::Jpeg => Box::new(Jpeg::new(self.options)),
                        Kind::Png => Box::new(Png::new(self.options)),
                        _ => Box::new(Gif::new(self.options)),
                    });
                    self.phase = Phase::Copy;
                }
            }
            return Ok(Step::More);
        }
        if let Phase::Scan(scan) = &mut self.phase {
            let mut read = |offset: u64, length: u32| io.read(offset, length).map(|(bytes, _, _)| bytes);
            scan.step(&mut read, 30)?;
            if scan.done {
                let plan: Plan = scan.plan;
                self.filter = Some(Box::new(Webp::new(self.options, plan)));
                self.phase = Phase::Copy;
            }
            return Ok(Step::More);
        }
        let kind = self.kind.ok_or("no kind")?;
        for _ in 0..pieces {
            let (piece, size, eof) = io.read(self.read_at, PIECE)?;
            self.size = size;
            let filter = self.filter.as_mut().ok_or("no filter")?;
            self.out.clear();
            filter.feed(&piece, &mut self.out)?;
            self.read_at += piece.len() as u64;
            let last = eof || piece.is_empty();
            if last {
                filter.finish(&mut self.out)?;
            }
            if !self.dry && !self.out.is_empty() {
                io.write(self.wrote, &self.out)?;
            }
            self.wrote += self.out.len() as u64;
            if last {
                let found = filter.found().clone();
                return Ok(Step::Done(if found.any() {
                    Outcome::Cleaned { kind, found, before: self.size, after: self.wrote }
                } else {
                    Outcome::Nothing(kind)
                }));
            }
        }
        Ok(Step::More)
    }
}

#[cfg(test)]
pub struct Memory {
    pub file: Vec<u8>,
    pub written: Vec<u8>,
    pub reads: usize,
}

#[cfg(test)]
impl Memory {
    pub fn new(file: Vec<u8>) -> Memory {
        Memory { file, written: Vec::new(), reads: 0 }
    }
}

#[cfg(test)]
impl Io for Memory {
    fn read(&mut self, offset: u64, length: u32) -> Result<(Vec<u8>, u64, bool), Bad> {
        self.reads += 1;
        let start = (offset as usize).min(self.file.len());
        let end = (start + length as usize).min(self.file.len());
        Ok((self.file[start..end].to_vec(), self.file.len() as u64, end >= self.file.len()))
    }

    fn write(&mut self, offset: u64, bytes: &[u8]) -> Result<(), Bad> {
        if offset != self.written.len() as u64 {
            return Err("a piece was not written where the last ended".into());
        }
        self.written.extend_from_slice(bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::Mode;

    fn clean(file: Vec<u8>, options: Options, kinds: [bool; 4]) -> (Outcome, Vec<u8>, usize) {
        let mut io = Memory::new(file);
        let mut job = Job::new(1, options, kinds, false);
        let mut steps = 0;
        loop {
            steps += 1;
            match job.step(&mut io, 2).unwrap() {
                Step::More => assert!(steps < 400),
                Step::Done(outcome) => return (outcome, io.written, steps),
            }
        }
    }

    #[test]
    fn a_big_file_takes_several_steps_and_keeps_its_picture() {
        // A JPEG with a 3 MiB scan and an EXIF with GPS: more than one step, and the scan comes out as it went in.
        let scan: Vec<u8> = (0..3_000_000u32).map(|n| if n % 997 == 0 { 0x00 } else { (n % 251) as u8 + 1 }).collect();
        let mut exif = b"Exif\0\0MM\0*\0\0\0\x08".to_vec();
        exif.extend_from_slice(&1u16.to_be_bytes());
        exif.extend_from_slice(&[0x88, 0x25, 0, 4, 0, 0, 0, 1, 0, 0, 0, 30, 0, 0, 0, 0]);
        exif.extend_from_slice(&1u16.to_be_bytes());
        exif.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 4, 2, 3, 0, 0, 0, 0, 0, 0]);
        let file = crate::jpeg::build(&[(0xE1, exif), (0xDB, vec![0; 65])], &scan, &[]);
        let (outcome, written, steps) = clean(file.clone(), Options::default(), [true; 4]);
        assert!(steps > 2, "{steps}");
        let Outcome::Cleaned { kind: Kind::Jpeg, found, before, after } = outcome else { panic!("{outcome:?}") };
        assert!(found.location);
        assert_eq!((before, after), (file.len() as u64, written.len() as u64));
        assert!(written.len() < file.len());
        assert!(written.windows(scan.len()).any(|w| w == scan.as_slice()), "the scan is whole");
    }

    #[test]
    fn a_file_with_nothing_in_it_says_so_and_a_dry_run_writes_nothing() {
        let file = crate::jpeg::build(&[(0xDB, vec![0; 65])], &[1, 2, 3], &[]);
        let (outcome, _, _) = clean(file.clone(), Options::default(), [true; 4]);
        assert_eq!(outcome, Outcome::Nothing(Kind::Jpeg));
        let with = crate::jpeg::build(&[(0xFE, b"hi".to_vec()), (0xDB, vec![0; 65])], &[1, 2, 3], &[]);
        let mut io = Memory::new(with);
        let mut job = Job::new(1, Options { mode: Mode::All, ..Options::default() }, [true; 4], true);
        let outcome = loop {
            if let Step::Done(o) = job.step(&mut io, 2).unwrap() {
                break o;
            }
        };
        assert!(matches!(outcome, Outcome::Cleaned { ref found, .. } if found.text));
        assert!(io.written.is_empty(), "a dry run writes nothing");
    }

    #[test]
    fn kinds_turned_off_and_unknown_files_are_left_alone() {
        let file = crate::jpeg::build(&[(0xFE, b"hi".to_vec())], &[1], &[]);
        assert_eq!(clean(file, Options::default(), [false, true, true, true]).0, Outcome::Skipped(Kind::Jpeg));
        assert_eq!(clean(b"not a picture at all".to_vec(), Options::default(), [true; 4]).0, Outcome::Unknown);
    }

    #[test]
    fn a_webp_is_scanned_first_then_cleaned() {
        let file = crate::webp::riff(&[
            crate::webp::chunk(b"VP8X", &[0x08, 0, 0, 0, 1, 0, 0, 1, 0, 0]),
            crate::webp::chunk(b"VP8 ", &[1, 2, 3]),
            crate::webp::chunk(b"EXIF", &[b'x'; 9]),
        ]);
        let (outcome, written, _) = clean(file.clone(), Options::default(), [true; 4]);
        assert!(matches!(outcome, Outcome::Cleaned { kind: Kind::Webp, .. }), "{outcome:?}");
        assert_eq!(u32::from_le_bytes([written[4], written[5], written[6], written[7]]) as usize, written.len() - 8);
    }
}
