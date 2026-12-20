//! Raw packet log: every datagram as received, so a decoder fix can replay old sessions.
//!
//! Layout: the magic line, then records of `u64` receive time (µs since Unix epoch, LE),
//! `u32` length (LE), and the payload bytes.

use anyhow::{Context, Result, bail};
use flate2::read::GzDecoder;
use std::fs::File;
use std::io::{BufReader, BufWriter, ErrorKind, Read, Write};
use std::path::Path;

const MAGIC: &[u8] = b"KKRAW1\n";

pub struct Packet {
    pub recv_micros: u64,
    pub bytes: Vec<u8>,
}

pub struct Writer {
    out: BufWriter<File>,
}

impl Writer {
    pub fn create(path: &Path) -> Result<Self> {
        let file = File::create(path).with_context(|| format!("create {}", path.display()))?;
        let mut out = BufWriter::new(file);
        out.write_all(MAGIC)?;
        Ok(Self { out })
    }

    pub fn append(&mut self, recv_micros: u64, bytes: &[u8]) -> Result<()> {
        self.out.write_all(&recv_micros.to_le_bytes())?;
        self.out.write_all(&(bytes.len() as u32).to_le_bytes())?;
        self.out.write_all(bytes)?;
        Ok(())
    }

    pub fn flush(&mut self) -> Result<()> {
        Ok(self.out.flush()?)
    }
}

/// Reads every complete record; a record cut short by a crash is dropped.
/// A path ending in `.gz` is read through gzip, so stored fixtures need no unpacking.
pub fn read_all(path: &Path) -> Result<Vec<Packet>> {
    let file = File::open(path).with_context(|| format!("open {}", path.display()))?;
    if path.extension().is_some_and(|x| x == "gz") {
        read_from(BufReader::new(GzDecoder::new(file)), path)
    } else {
        read_from(BufReader::new(file), path)
    }
}

fn read_from(mut input: impl Read, path: &Path) -> Result<Vec<Packet>> {
    let mut magic = [0u8; MAGIC.len()];
    input.read_exact(&mut magic).context("read header")?;
    if magic != MAGIC {
        bail!("{} is not a kartkraft-coach raw log", path.display());
    }
    let mut packets = Vec::new();
    loop {
        let mut head = [0u8; 12];
        match input.read_exact(&mut head) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        }
        let recv_micros = u64::from_le_bytes(head[..8].try_into()?);
        let len = u32::from_le_bytes(head[8..].try_into()?) as usize;
        let mut bytes = vec![0u8; len];
        match input.read_exact(&mut bytes) {
            Ok(()) => packets.push(Packet { recv_micros, bytes }),
            Err(e) if e.kind() == ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e.into()),
        }
    }
    Ok(packets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_truncated_tail() {
        let path = std::env::temp_dir().join(format!("kkraw-test-{}", std::process::id()));
        let mut w = Writer::create(&path).unwrap();
        w.append(1, b"abc").unwrap();
        w.append(2, b"defg").unwrap();
        w.flush().unwrap();
        drop(w);
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        f.write_all(&3u64.to_le_bytes()).unwrap();
        f.write_all(&10u32.to_le_bytes()).unwrap();
        f.write_all(b"xy").unwrap();
        let packets = read_all(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(packets.len(), 2);
        assert_eq!(packets[1].recv_micros, 2);
        assert_eq!(packets[1].bytes, b"defg");
    }
}
