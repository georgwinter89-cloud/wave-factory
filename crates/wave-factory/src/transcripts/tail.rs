//! Reads what a growing file gained since the last look, in whole lines.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

/// At most this much is read at once; the rest comes with the next call.
const CHUNK: u64 = 32 << 20;

pub struct Tail {
    pub path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
    skip_to_line: bool,
}

impl Tail {
    pub fn new(path: PathBuf) -> Self {
        Tail {
            path,
            offset: 0,
            partial: Vec::new(),
            skip_to_line: false,
        }
    }

    /// Starts near the end: at most `keep` bytes before it, from the next whole line on.
    pub fn from_end(path: PathBuf, keep: u64) -> Self {
        let len = std::fs::metadata(&path).map_or(0, |m| m.len());
        let mut t = Tail::new(path);
        if len > keep {
            t.offset = len - keep;
            t.skip_to_line = true;
        }
        t
    }

    /// How far the file was read.
    pub fn offset(&self) -> u64 {
        self.offset
    }

    /// New complete lines since the last call; a line still being written waits for its newline.
    pub fn lines(&mut self) -> Vec<String> {
        let Ok(mut f) = File::open(&self.path) else {
            return Vec::new();
        };
        let len = f.metadata().map_or(0, |m| m.len());
        if len < self.offset {
            // The file was replaced or cut: start again.
            self.offset = 0;
            self.partial.clear();
        }
        if len == self.offset || f.seek(SeekFrom::Start(self.offset)).is_err() {
            return Vec::new();
        }
        let n = (len - self.offset).min(CHUNK);
        let mut buf = Vec::with_capacity(n as usize);
        if f.take(n).read_to_end(&mut buf).is_err() {
            return Vec::new();
        }
        self.offset += buf.len() as u64;
        self.partial.extend_from_slice(&buf);
        if self.skip_to_line {
            match self.partial.iter().position(|&b| b == b'\n') {
                Some(i) => {
                    self.partial.drain(..=i);
                    self.skip_to_line = false;
                }
                None => return Vec::new(),
            }
        }
        let Some(cut) = self.partial.iter().rposition(|&b| b == b'\n') else {
            return Vec::new();
        };
        let done: Vec<u8> = self.partial.drain(..=cut).collect();
        done.split(|&b| b == b'\n')
            .filter(|l| !l.is_empty())
            .map(|l| String::from_utf8_lossy(l).into_owned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{OpenOptions, write};
    use std::io::Write;

    #[test]
    fn a_line_waits_until_it_is_whole() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jsonl");
        let mut t = Tail::new(file.clone());
        assert!(t.lines().is_empty(), "no file yet");
        write(&file, "one\ntw").unwrap();
        assert_eq!(t.lines(), ["one"]);
        assert!(t.lines().is_empty());
        let mut f = OpenOptions::new().append(true).open(&file).unwrap();
        f.write_all(b"o\n\nthree\n").unwrap();
        assert_eq!(t.lines(), ["two", "three"]);
    }

    #[test]
    fn a_replaced_file_is_read_from_its_start() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jsonl");
        write(&file, "a long first line\nhalf").unwrap();
        let mut t = Tail::new(file.clone());
        assert_eq!(t.lines().len(), 1);
        write(&file, "new\n").unwrap();
        assert_eq!(t.lines(), ["new"]);
    }

    #[test]
    fn reading_near_the_end_starts_at_a_whole_line() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jsonl");
        write(&file, "first line\nsecond line\nthird\n").unwrap();
        assert_eq!(Tail::from_end(file.clone(), 12).lines(), ["third"]);
        assert_eq!(Tail::from_end(file, 1000).lines().len(), 3);
    }
}
