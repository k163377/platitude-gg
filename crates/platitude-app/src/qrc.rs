//! The QML modules as Qt resources.
//!
//! Each file is one resource tree in the layout rcc writes (format 3 —
//! `qtbase/src/tools/rcc`), built at compile time into a static in the
//! image's read-only data ([`tree`]): built at start, it would be both
//! modules again on the heap for the life of the process. Built from
//! `include_bytes!` by a const fn rather than by qtbridge's
//! `include_bytes_qml!`, which hands rustc every byte of every file as a
//! literal token: each build of this crate pays for those tokens (code-costs,
//! qrc.rs). Its nodes carry no time: Qt 6.12 reads none for a resource
//! (`QQmlDataBlob::SourceCodeData::sourceTimeStamp`).

/// Where the modules stand in the resource tree: `qrc:/qt/qml`, the import
/// path the engine is given, then the module's own directory.
pub const PREFIX: &str = "qt/qml/platitude";

/// Embeds a file of this directory at `qrc:/qt/qml/platitude/<path>`.
/// The path is read relative to the file the macro is written in, like
/// `include_bytes!` — main.rs, beside `ui/` and `auto/`.
macro_rules! embed {
    ($path:literal) => {{
        const BYTES: &[u8] = include_bytes!($path);
        const LEN: usize = $crate::qrc::tree_len($crate::qrc::PREFIX, $path, BYTES.len());
        static TREE: [u8; LEN] = $crate::qrc::tree($crate::qrc::PREFIX, $path, BYTES);
        $crate::qrc::register($path, &TREE)
    }};
}
pub(crate) use embed;

/// Registers the resource `qrc:/<PREFIX>/<path>`.
///
/// Qt reads the tree where it is handed and keeps no copy
/// (`QResource::registerResource`), so the tree lives as long as the
/// process does.
pub fn register(path: &str, tree: &'static [u8]) {
    if !qtbridge::qresource::register_bytes(tree) {
        tracing::error!(path, "Qt refused the resource");
    }
}

/// The length of [`tree`]'s tree for a file of `len` bytes.
pub const fn tree_len(prefix: &str, path: &str, len: usize) -> usize {
    let (outer, outer_units) = segments(prefix.as_bytes());
    let (inner, inner_units) = segments(path.as_bytes());
    let names = outer + inner;
    HEAD + 4 + len + 6 * names + 2 * (outer_units + inner_units) + NODE * (1 + names)
}

/// The rcc tree of one file, for a static's initializer ([`embed`]):
/// header, the file's bytes, the names on the way to it, then one node per
/// name. Node 0 is the root and node k the k-th name: every directory holds
/// exactly the next node, and the last node is the file. The file's bytes
/// are copied once and whole (`copy_from_slice`: a byte-by-byte loop makes
/// const evaluation heavy on a large QML file); a name outside ASCII stops
/// the build.
pub const fn tree<const N: usize>(prefix: &str, path: &str, bytes: &[u8]) -> [u8; N] {
    let mut out = [0u8; N];
    let (magic, rest) = out.split_at_mut(4);
    magic.copy_from_slice(b"qres");
    put_u32(rest, 0, FORMAT);
    let data_at = HEAD;
    put_u32(&mut out, data_at, u32_of(bytes.len()));
    let (_, rest) = out.split_at_mut(data_at + 4);
    let (data, _) = rest.split_at_mut(bytes.len());
    data.copy_from_slice(bytes);
    let names_at = data_at + 4 + bytes.len();
    let (outer, outer_units) = segments(prefix.as_bytes());
    let (inner, inner_units) = segments(path.as_bytes());
    let names = outer + inner;
    let tree_at = names_at + 6 * names + 2 * (outer_units + inner_units);
    put_node(&mut out, tree_at, [0, DIRECTORY as u32, 1, 1]);
    let mut written = 0;
    let mut offset = 0;
    let mut which = 0;
    while which < 2 {
        let name = if which == 0 {
            prefix.as_bytes()
        } else {
            path.as_bytes()
        };
        let mut start = 0;
        while start < name.len() {
            let mut end = start;
            while end < name.len() && name[end] != b'/' {
                assert!(name[end] < 0x80, "a resource name outside ASCII");
                end += 1;
            }
            if end > start {
                let at = names_at + offset;
                let units = end - start;
                put_u16(&mut out, at, u16_of(units));
                put_u32(&mut out, at + 2, qt_hash_ascii(name, start, end));
                let mut unit = 0;
                while unit < units {
                    out[at + 6 + 2 * unit + 1] = name[start + unit];
                    unit += 1;
                }
                written += 1;
                // The last node is the file: C, any territory, its data at
                // the start.
                let words = if written == names {
                    [u32_of(offset), 0, LANGUAGE_C, 0]
                } else {
                    [u32_of(offset), DIRECTORY as u32, 1, u32_of(written + 1)]
                };
                put_node(&mut out, tree_at + NODE * written, words);
                offset += 6 + 2 * units;
            }
            start = end + 1;
        }
        which += 1;
    }
    put_u32(&mut out, 8, u32_of(tree_at));
    put_u32(&mut out, 12, u32_of(data_at));
    put_u32(&mut out, 16, u32_of(names_at));
    out
}

/// How many names `/` divides `name` into, empty ones aside, and their
/// length together.
const fn segments(name: &[u8]) -> (usize, usize) {
    let (mut count, mut units, mut at, mut run) = (0, 0, 0, 0);
    while at <= name.len() {
        if at == name.len() || name[at] == b'/' {
            if run > 0 {
                count += 1;
                units += run;
            }
            run = 0;
        } else {
            run += 1;
        }
        at += 1;
    }
    (count, units)
}

/// One node: the offset of its name, its flags, two words that are a
/// directory's child count and first child or a file's locale and data
/// offset, and its time, which stays zero.
const fn put_node(out: &mut [u8], at: usize, [name, flags, first, second]: [u32; 4]) {
    put_u32(out, at, name);
    put_u16(out, at + 4, u16_of(flags as usize));
    put_u32(out, at + 6, first);
    put_u32(out, at + 10, second);
}

const fn put_u32(out: &mut [u8], at: usize, value: u32) {
    let bytes = value.to_be_bytes();
    let mut i = 0;
    while i < 4 {
        out[at + i] = bytes[i];
        i += 1;
    }
}

const fn put_u16(out: &mut [u8], at: usize, value: u16) {
    let bytes = value.to_be_bytes();
    out[at] = bytes[0];
    out[at + 1] = bytes[1];
}

const fn u32_of(value: usize) -> u32 {
    assert!(
        value <= u32::MAX as usize,
        "a resource past what four bytes hold"
    );
    value as u32
}

const fn u16_of(value: usize) -> u16 {
    assert!(
        value <= u16::MAX as usize,
        "a resource name past what two bytes hold"
    );
    value as u16
}

/// Qt's hash of an ASCII resource name, `name[start..end]` (`qt_hash` over
/// UTF-16 units, each byte its own unit), which the lookup compares before
/// the name itself.
const fn qt_hash_ascii(name: &[u8], start: usize, end: usize) -> u32 {
    let mut hash: u32 = 0;
    let mut at = start;
    while at < end {
        hash = (hash << 4).wrapping_add(name[at] as u32);
        hash ^= (hash & 0xf000_0000) >> 23;
        hash &= 0x0fff_ffff;
        at += 1;
    }
    hash
}

/// The magic, the format, the offsets of the tree, the data and the
/// names, and the flags word.
const HEAD: usize = 24;
/// A node: the name's offset, the flags, two words and the time.
const NODE: usize = 22;

/// The rcc format written: 3, whose nodes have room for a time.
const FORMAT: u32 = 3;
const DIRECTORY: u16 = 2;
/// A file node's territory (high half) and language (low half) words as one
/// `u32`: `QLocale::C` is 1.
const LANGUAGE_C: u32 = 1;

#[cfg(test)]
mod tests {
    use super::*;

    /// The node `index` of a tree, as Qt reads one (`QResourceRoot`): 22
    /// bytes a node from the offset the header names.
    fn node(tree: &[u8], index: usize) -> &[u8] {
        let at = word(tree, 8) + NODE * index;
        &tree[at..at + NODE]
    }

    fn word(bytes: &[u8], at: usize) -> usize {
        u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize
    }

    fn flags(node: &[u8]) -> u16 {
        u16::from_be_bytes(node[4..6].try_into().unwrap())
    }

    /// `qt_hash` (qhash.cpp) over UTF-16 units, written apart from
    /// [`qt_hash_ascii`].
    fn qt_hash(units: &[u16]) -> u32 {
        let mut hash: u32 = 0;
        for unit in units {
            hash = (hash << 4).wrapping_add(u32::from(*unit));
            hash ^= (hash & 0xf000_0000) >> 23;
            hash &= 0x0fff_ffff;
        }
        hash
    }

    /// Walks a tree from the root the way Qt looks a path up: each
    /// directory's one child, each name checked against its hash, down to
    /// the file. Answers the names on the way and the file's bytes.
    fn walk(tree: &[u8]) -> (Vec<String>, &[u8]) {
        let (data_at, names_at) = (word(tree, 12), word(tree, 16));
        let mut names = Vec::new();
        let mut index = 0;
        loop {
            let entry = node(tree, index);
            if index > 0 {
                let at = names_at + word(entry, 0);
                let units = u16::from_be_bytes(tree[at..at + 2].try_into().unwrap()) as usize;
                let name: Vec<u16> = tree[at + 6..at + 6 + 2 * units]
                    .chunks(2)
                    .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                    .collect();
                assert_eq!(
                    word(tree, at + 2),
                    qt_hash(&name) as usize,
                    "the hash of {name:?}"
                );
                names.push(String::from_utf16(&name).unwrap());
            }
            if flags(entry) != DIRECTORY {
                let at = data_at + word(entry, 10);
                return (names, &tree[at + 4..at + 4 + word(tree, at)]);
            }
            assert_eq!(word(entry, 6), 1, "each directory holds one child");
            index = word(entry, 10);
        }
    }

    #[test]
    fn the_names_and_the_bytes_are_where_the_nodes_say() {
        const BYTES: &[u8] = b"import QtQuick\nItem {}\n";
        const LEN: usize = tree_len(PREFIX, "auto/qmldir", BYTES.len());
        static TREE: [u8; LEN] = tree(PREFIX, "auto/qmldir", BYTES);
        let (names, bytes) = walk(&TREE);
        assert_eq!(names, ["qt", "qml", "platitude", "auto", "qmldir"]);
        assert_eq!(bytes, BYTES);
        assert_eq!(&TREE[..4], b"qres");
    }

    /// A prefix with empty names in it, and a file of a few hundred
    /// kilobytes.
    #[test]
    fn empty_names_are_left_out_and_a_large_file_is_whole() {
        const SMALL: &[u8] = b"Item {}\n";
        const EDGES_LEN: usize = tree_len("/qt//qml/", "auto/qmldir", SMALL.len());
        static EDGES: [u8; EDGES_LEN] = tree("/qt//qml/", "auto/qmldir", SMALL);
        assert_eq!(
            walk(&EDGES),
            (
                vec!["qt".into(), "qml".into(), "auto".into(), "qmldir".into()],
                SMALL
            )
        );

        const LARGE: &[u8] = &[b'x'; 300_000];
        const LARGE_LEN: usize = tree_len(PREFIX, "ui/RepoPage.qml", LARGE.len());
        static LARGE_TREE: [u8; LARGE_LEN] = tree(PREFIX, "ui/RepoPage.qml", LARGE);
        let (names, bytes) = walk(&LARGE_TREE);
        assert_eq!(names.last().map(String::as_str), Some("RepoPage.qml"));
        assert_eq!(bytes, LARGE);
    }

    #[test]
    fn the_file_is_c_in_any_territory_and_no_node_carries_a_time() {
        const BYTES: &[u8] = b"Item {}\n";
        const LEN: usize = tree_len(PREFIX, "ui/Main.qml", BYTES.len());
        static TREE: [u8; LEN] = tree(PREFIX, "ui/Main.qml", BYTES);
        // root, qt, qml, platitude, ui, then the file
        for index in 0..5 {
            assert_eq!(flags(node(&TREE, index)), DIRECTORY, "node {index}");
        }
        let file = node(&TREE, 5);
        assert_eq!(flags(file), 0, "a plain file");
        assert_eq!(word(file, 6) as u32, LANGUAGE_C);
        for index in 0..6 {
            assert_eq!(&node(&TREE, index)[14..22], &[0; 8], "node {index}");
        }
    }

    #[test]
    fn names_hash_as_qt_hashes_them() {
        // Worked out apart from this code, from `qt_hash` (qhash.cpp):
        // (0x71 << 4) + 0x74 is all inside 28 bits; the two longer ones fold
        // the high nibble back.
        let hash = |name: &str| qt_hash(&name.encode_utf16().collect::<Vec<_>>());
        assert_eq!(hash("qt"), 0x784);
        assert_eq!(hash("platitude"), 0x08b0_55e5);
        assert_eq!(hash("WindowSettingsActs.qml"), 0x0222_ea7c);
        for name in ["qt", "platitude", "WindowSettingsActs.qml"] {
            assert_eq!(
                qt_hash_ascii(name.as_bytes(), 0, name.len()),
                hash(name),
                "{name}"
            );
        }
    }
}
