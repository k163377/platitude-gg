//! A PNG's chunks one after another, as every reader here walks a file:
//! the signature first, then each chunk checked against its own sum, up
//! to `IEND`. Nothing past `IEND` is read.

use super::checksum::crc32;

pub(super) const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// One chunk: its type and its body.
pub(super) struct Chunk<'a> {
    pub(super) kind: &'a [u8],
    pub(super) body: &'a [u8],
}

/// The walk over `file`'s chunks. An error is the last item: past a
/// broken chunk there is no telling where the next one starts.
pub(super) fn chunks(file: &[u8]) -> Chunks<'_> {
    Chunks {
        file,
        at: 0,
        over: false,
    }
}

pub(super) struct Chunks<'a> {
    file: &'a [u8],
    /// Where the next chunk starts; 0 before the signature is read.
    at: usize,
    over: bool,
}

impl<'a> Iterator for Chunks<'a> {
    type Item = Result<Chunk<'a>, String>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.over {
            return None;
        }
        if self.at == 0 {
            if self.file.get(..8) != Some(&SIGNATURE[..]) {
                self.over = true;
                return Some(Err(
                    "not a png: the file does not open with the signature".to_string()
                ));
            }
            self.at = 8;
        }
        if self.at >= self.file.len() {
            self.over = true;
            return None;
        }
        let item = self.read();
        self.over = !matches!(&item, Ok(chunk) if chunk.kind != b"IEND");
        Some(item)
    }
}

impl<'a> Chunks<'a> {
    fn read(&mut self) -> Result<Chunk<'a>, String> {
        let (file, at) = (self.file, self.at);
        let length = word(file, at)? as usize;
        let kind = file
            .get(at + 4..at + 8)
            .ok_or_else(|| "a chunk ends before its type".to_string())?;
        let named = String::from_utf8_lossy(kind);
        let body = file
            .get(at + 8..at + 8 + length)
            .ok_or_else(|| format!("the {named} chunk ends before the {length} bytes it claims"))?;
        if word(file, at + 8 + length)? != crc32(&file[at + 4..at + 8 + length]) {
            return Err(format!("the {named} chunk fails its own checksum"));
        }
        self.at = at + 12 + length;
        Ok(Chunk { kind, body })
    }
}

/// The four bytes at `at`, as the big-endian number png writes.
pub(super) fn word(file: &[u8], at: usize) -> Result<u32, String> {
    match file.get(at..at + 4) {
        Some([w, x, y, z]) => Ok(u32::from_be_bytes([*w, *x, *y, *z])),
        _ => Err("the file ends where a chunk's length or checksum should be".to_string()),
    }
}
