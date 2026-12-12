//! Cuts a log file into its records as the bytes come, so an import reads a
//! file far larger than the plugin's memory: it holds one record at a time.
//! The file is `{ "messages": [ {record}, ... ] }` (Equicord's) or a bare
//! array of records.

#[derive(Debug, Default)]
pub struct Splitter {
    /// `{` or `[`, the first thing the file holds.
    root: Option<u8>,
    depth: usize,
    in_string: bool,
    escaped: bool,
    capturing: bool,
    record: Vec<u8>,
}

impl Splitter {
    /// The depth a record's own `{` has: inside the root object's array, or inside the root array.
    fn depth_of_records(&self) -> usize {
        if self.root == Some(b'{') { 3 } else { 2 }
    }

    /// The records completed by `bytes`, each as its own JSON text.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut done = Vec::new();
        for &byte in bytes {
            if self.root.is_none() {
                if byte.is_ascii_whitespace() || byte == 0xEF || byte == 0xBB || byte == 0xBF {
                    continue;
                }
                self.root = Some(byte);
            }
            if self.capturing {
                self.record.push(byte);
            }
            if self.in_string {
                if self.escaped {
                    self.escaped = false;
                } else if byte == b'\\' {
                    self.escaped = true;
                } else if byte == b'"' {
                    self.in_string = false;
                }
                continue;
            }
            match byte {
                b'"' => self.in_string = true,
                b'{' | b'[' => {
                    self.depth += 1;
                    if !self.capturing && byte == b'{' && self.depth == self.depth_of_records() {
                        self.capturing = true;
                        self.record.clear();
                        self.record.push(byte);
                    }
                }
                b'}' | b']' => {
                    if self.capturing && byte == b'}' && self.depth == self.depth_of_records() {
                        self.capturing = false;
                        done.push(std::mem::take(&mut self.record));
                    }
                    self.depth = self.depth.saturating_sub(1);
                }
                _ => {}
            }
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(chunks: &[&str]) -> Vec<String> {
        let mut splitter = Splitter::default();
        chunks.iter().flat_map(|chunk| splitter.feed(chunk.as_bytes())).map(|record| String::from_utf8(record).unwrap()).collect()
    }

    #[test]
    fn equicords_file_splits_into_records_across_chunks() {
        let file = r#"{ "messages": [ {"id":"1","s":"a } ] \" {"}, {"id":"2","n":{"x":[1,2]}} ] }"#;
        let whole = all(&[file]);
        assert_eq!(whole, [r#"{"id":"1","s":"a } ] \" {"}"#, r#"{"id":"2","n":{"x":[1,2]}}"#]);
        // Every cut of the file gives the same records.
        for cut in 1..file.len() {
            assert_eq!(all(&[&file[..cut], &file[cut..]]), whole, "cut at {cut}");
        }
    }

    #[test]
    fn a_bare_array_and_junk() {
        assert_eq!(all(&["\u{feff} [{\"a\":1},{\"b\":2}]"]), ["{\"a\":1}", "{\"b\":2}"]);
        assert!(all(&["not json at all"]).is_empty());
        assert!(all(&[""]).is_empty());
    }
}
