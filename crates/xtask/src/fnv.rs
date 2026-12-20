//! FNV-1a, 64 bits: a short name for a run of bytes — a key, a file's
//! name, one line told from another — that every build spells alike on
//! every system, which std's own hashers do not promise. It is no defence
//! against bytes somebody chose; [`crate::digest`] is SHA-256.

/// The hash of bytes that come in pieces; where they are cut does not
/// show in it.
pub(crate) struct Fnv(u64);

impl Fnv {
    pub(crate) fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    pub(crate) fn eat(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    pub(crate) fn hash(&self) -> u64 {
        self.0
    }
}

/// The hash of `bytes`.
pub(crate) fn of(bytes: &[u8]) -> u64 {
    let mut name = Fnv::new();
    name.eat(bytes);
    name.hash()
}

#[cfg(test)]
mod tests {
    use super::{Fnv, of};

    #[test]
    fn the_published_vectors_come_out() {
        for (bytes, hash) in [
            ("", 0xcbf2_9ce4_8422_2325),
            ("a", 0xaf63_dc4c_8601_ec8c),
            ("foobar", 0x8594_4171_f739_67e8),
        ] {
            assert_eq!(of(bytes.as_bytes()), hash, "{bytes:?}");
        }
        let mut pieces = Fnv::new();
        pieces.eat(b"foo");
        pieces.eat(b"bar");
        assert_eq!(pieces.hash(), of(b"foobar"));
    }
}
