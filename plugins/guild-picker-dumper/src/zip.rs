//! Zip files without compression ("stored"), which every unzip reads: the
//! pictures are PNG and GIF already, so deflate would gain almost nothing.

fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    for (n, entry) in table.iter_mut().enumerate() {
        let mut c = n as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *entry = c;
    }
    table
}

/// CRC-32 as zip writes it.
pub fn crc32(bytes: &[u8]) -> u32 {
    let table = crc_table();
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in bytes {
        crc = table[((crc ^ u32::from(byte)) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

/// A DOS date and time for a Unix time in milliseconds (UTC).
pub fn dos_time(ms: u64) -> (u16, u16) {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    if year < 1980 {
        return (0x21, 0);
    }
    let date = (((year - 1980) as u16) << 9) | ((month as u16) << 5) | day as u16;
    let time = (((rest / 3600) as u16) << 11) | (((rest % 3600 / 60) as u16) << 5) | ((rest % 60 / 2) as u16);
    (date, time)
}

/// A zip being written, a file at a time.
#[derive(Clone, Debug, Default)]
pub struct Zip {
    bytes: Vec<u8>,
    central: Vec<u8>,
    count: u16,
    date: u16,
    time: u16,
}

impl Zip {
    pub fn new(ms: u64) -> Self {
        let (date, time) = dos_time(ms);
        Zip { date, time, ..Zip::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    /// What the finished zip would weigh with one more file of `data` bytes
    /// named `name`.
    pub fn size_with(&self, name: &str, data: usize) -> usize {
        self.bytes.len() + self.central.len() + 30 + 46 + 2 * name.len() + data + 22
    }

    pub fn add(&mut self, name: &str, data: &[u8]) {
        let crc = crc32(data);
        let offset = self.bytes.len() as u32;
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        // Bit 11: the name is UTF-8.
        let flags: u16 = 0x0800;
        let mut local = Vec::with_capacity(30 + name_bytes.len());
        local.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&flags.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&self.time.to_le_bytes());
        local.extend_from_slice(&self.date.to_le_bytes());
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&size.to_le_bytes());
        local.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(name_bytes);
        self.bytes.extend_from_slice(&local);
        self.bytes.extend_from_slice(data);

        let c = &mut self.central;
        c.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&flags.to_le_bytes());
        c.extend_from_slice(&0u16.to_le_bytes());
        c.extend_from_slice(&self.time.to_le_bytes());
        c.extend_from_slice(&self.date.to_le_bytes());
        c.extend_from_slice(&crc.to_le_bytes());
        c.extend_from_slice(&size.to_le_bytes());
        c.extend_from_slice(&size.to_le_bytes());
        c.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        c.extend_from_slice(&[0; 8]);
        c.extend_from_slice(&0u32.to_le_bytes());
        c.extend_from_slice(&offset.to_le_bytes());
        c.extend_from_slice(name_bytes);
        self.count += 1;
    }

    /// The finished file.
    pub fn finish(self) -> Vec<u8> {
        let mut out = self.bytes;
        let at = out.len() as u32;
        out.extend_from_slice(&self.central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&self.count.to_le_bytes());
        out.extend_from_slice(&self.count.to_le_bytes());
        out.extend_from_slice(&(self.central.len() as u32).to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_and_time() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
        // 2026-01-01 00:00:00 UTC
        assert_eq!(dos_time(1_767_225_600_000), ((46 << 9) | (1 << 5) | 1, 0));
    }

    #[test]
    fn a_zip_reads_back() {
        let mut zip = Zip::new(1_767_225_600_000);
        zip.add("emojis/a.png", b"AAA");
        zip.add("é.gif", b"BB");
        let predicted = Zip::new(0).size_with("emojis/a.png", 3);
        let bytes = zip.clone().finish();
        assert_eq!(zip.len(), 2);
        // The end record says two entries and where the directory starts.
        let end = &bytes[bytes.len() - 22..];
        assert_eq!(&end[0..4], &[0x50, 0x4b, 0x05, 0x06]);
        assert_eq!(u16::from_le_bytes([end[10], end[11]]), 2);
        let at = u32::from_le_bytes([end[16], end[17], end[18], end[19]]) as usize;
        assert_eq!(&bytes[at..at + 4], &[0x50, 0x4b, 0x01, 0x02]);
        assert_eq!(&bytes[30..42], b"emojis/a.png");
        assert_eq!(&bytes[42..45], b"AAA");
        let mut one = Zip::new(0);
        one.add("emojis/a.png", b"AAA");
        assert_eq!(one.finish().len(), predicted);
    }
}
