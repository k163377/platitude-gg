//! What was already past a limit when its count went in: a file of pins,
//! each holding one source file at the count it had. A pinned file may come
//! down, and its pin follows it; it may not go up. What is past the limit
//! with no pin is refused as the limit is written.

use std::collections::BTreeMap;
use std::path::Path;

/// One file of pins, in the tree and under git.
pub(super) struct Ratchet {
    /// Its path from the workspace root.
    pub(super) file: &'static str,
    /// What stands above its pins, in lines opening with `#`.
    pub(super) header: &'static str,
}

/// What a run found of the files past the limit.
#[derive(Debug, PartialEq)]
pub(super) struct Held {
    /// How many files are pinned once it is over.
    pub(super) pinned: usize,
    /// The refused ones, with the pin each went past — `None` for one that
    /// has none.
    pub(super) refused: Vec<(String, Option<usize>)>,
}

impl Ratchet {
    /// Holds `over` — every file past the limit, and its count — to the
    /// pins. The pins are written again where the tree came down, and
    /// written from `over` where their file does not stand.
    pub(super) fn hold(&self, root: &Path, over: &BTreeMap<String, usize>) -> Result<Held, String> {
        let path = root.join(self.file);
        let Some(pins) = read(&path)? else {
            self.write(&path, over)?;
            println!(
                "structure: wrote {} pinning the {} already past the limit — from here they may \
                 only come down",
                self.file,
                over.len()
            );
            return Ok(Held {
                pinned: over.len(),
                refused: Vec::new(),
            });
        };

        let mut refused = Vec::new();
        let mut next = BTreeMap::new();
        for (file, &count) in over {
            let pin = pins.get(file).copied();
            if pin.is_none_or(|was| count > was) {
                refused.push((file.clone(), pin));
            }
            // A refused file leaves its pin where it stood.
            if let Some(was) = pin {
                next.insert(file.clone(), count.min(was));
            }
        }

        if next != pins {
            let lowered = next
                .iter()
                .filter(|(file, count)| pins.get(*file).is_some_and(|was| *count < was))
                .count();
            let gone = pins.len() - next.len();
            self.write(&path, &next)?;
            println!(
                "structure: {} followed the tree down ({lowered} lowered, {gone} off the list) — \
                 commit it with the change that earned it",
                self.file
            );
        }
        Ok(Held {
            pinned: next.len(),
            refused,
        })
    }

    /// Writes the pins with LF endings, as .gitattributes pins the tree:
    /// a CRLF rewrite would show as a diff on every Windows run.
    fn write(&self, path: &Path, pins: &BTreeMap<String, usize>) -> Result<(), String> {
        let mut text = String::from(self.header);
        for (file, count) in pins {
            text.push_str(&format!("{count} {file}\n"));
        }
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The pins of the file at `path`, `None` where there is none.
fn read(path: &Path) -> Result<Option<BTreeMap<String, usize>>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut pins = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = index + 1;
        let (count, file) = line.split_once(' ').ok_or_else(|| {
            format!(
                "{}:{at}: expected `<count> <path>`, got {line:?}",
                path.display()
            )
        })?;
        let count = count
            .parse::<usize>()
            .map_err(|e| format!("{}:{at}: {count:?} is not a count: {e}", path.display()))?;
        pins.insert(file.trim().to_string(), count);
    }
    Ok(Some(pins))
}

#[cfg(test)]
mod tests {
    use super::{Held, Ratchet, read};
    use crate::yard::Yard;
    use std::collections::BTreeMap;

    const PINS: Ratchet = Ratchet {
        file: "pins.txt",
        header: "# <count> <path>\n",
    };

    fn counts(of: &[(&str, usize)]) -> BTreeMap<String, usize> {
        of.iter()
            .map(|(file, count)| ((*file).to_string(), *count))
            .collect()
    }

    /// What a tree pinned as `pins` answers for the files `over` the limit,
    /// and the pins it is left with.
    fn held(pins: &[(&str, usize)], over: &[(&str, usize)]) -> (Held, BTreeMap<String, usize>) {
        let yard = Yard::new("ratchet");
        PINS.write(&yard.join(PINS.file), &counts(pins)).unwrap();
        let held = PINS.hold(&yard, &counts(over)).unwrap();
        (held, read(&yard.join(PINS.file)).unwrap().unwrap())
    }

    #[test]
    fn a_file_past_its_pin_is_refused_and_its_pin_stays() {
        let (found, left) = held(&[("a.rs", 3), ("b.rs", 2)], &[("a.rs", 4), ("b.rs", 2)]);
        assert_eq!(found.refused, [("a.rs".to_string(), Some(3))]);
        assert_eq!(left, counts(&[("a.rs", 3), ("b.rs", 2)]));
    }

    #[test]
    fn a_file_with_no_pin_is_refused_and_gets_none() {
        let (found, left) = held(&[("a.rs", 3)], &[("a.rs", 3), ("new.rs", 1)]);
        assert_eq!(found.refused, [("new.rs".to_string(), None)]);
        assert_eq!(left, counts(&[("a.rs", 3)]));
    }

    #[test]
    fn the_pins_follow_the_tree_down() {
        let (found, left) = held(
            &[("a.rs", 3), ("under.rs", 2), ("gone.rs", 1)],
            &[("a.rs", 2)],
        );
        assert_eq!(found.refused, []);
        assert_eq!(found.pinned, 1);
        assert_eq!(left, counts(&[("a.rs", 2)]));
    }

    #[test]
    fn a_tree_with_no_pins_is_pinned_as_it_stands() {
        let yard = Yard::new("ratchet-absent");
        let over = counts(&[("crates/a/src/b.rs", 501), ("crates/a/tests/it/c.rs", 1200)]);
        let found = PINS.hold(&yard, &over).unwrap();
        assert_eq!(
            (found.pinned, found.refused.len()),
            (2, 0),
            "everything that stands is let stand"
        );
        assert_eq!(read(&yard.join(PINS.file)).unwrap(), Some(over));
        let text = std::fs::read_to_string(yard.join(PINS.file)).unwrap();
        assert_eq!(
            text, "# <count> <path>\n501 crates/a/src/b.rs\n1200 crates/a/tests/it/c.rs\n",
            "the header, then one LF line a pin"
        );
    }
}
