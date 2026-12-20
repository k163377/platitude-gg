//! A value QML handed back that did not read, as the app's bridge says it
//! (`super::nets`). The bridge (`encode::wire`) warns and goes on with the
//! type's default — a tree with nothing stopped in it, an empty list, no
//! number —, so what was asked is answered for another state: a menu's row
//! that should be greyed stands pressable, with nothing on the screen to
//! say so. QML spells the record's fields, so a misspelt or missing one is
//! how it comes about. A word or an object name a slot was handed that
//! names nothing there is the same fault (`encode::unread_word`): the slot
//! does nothing for it, and the press looks like one that had nothing to
//! do.

use super::nets::Net;

/// What the bridge says of it, after what the value was (`a record`, `a
/// number`, `a reset mode`). ASCII, so a Windows console's code page
/// leaves it readable.
const MARK: &str = "handed back from QML did not read";

pub(super) const NET: Net = Net {
    called: "misread",
    in_line,
    meaning: "a value QML handed back did not read (verify::misreads): the bridge answered with \
              the type's default, so what the screen shows is another state's — or, for a word, \
              the press did nothing —, and neither the exit nor the picture says so — a red until \
              the QML hands the fields the record reads (the type named above), or a word the \
              slot knows.",
};

/// The value and the record it was read as, if `line` says one: from the
/// message on, past the line's time and place.
fn in_line(line: &str) -> Option<String> {
    let at = line.find(MARK)?;
    let from = line[..at].rfind(": ").map_or(0, |colon| colon + 2);
    Some(line[from..].trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::{MARK, in_line};

    #[test]
    fn a_misread_is_named_without_the_lines_time() {
        let record = "2026-12-19T01:02:03.456789Z  WARN platitude_gg::encode::wire: a record \
                      handed back from QML did not read \
                      record=\"platitude_core::menu::facts::TreeReading\"";
        assert_eq!(
            in_line(record).as_deref(),
            Some(
                "a record handed back from QML did not read \
                 record=\"platitude_core::menu::facts::TreeReading\""
            )
        );
        assert_eq!(
            in_line("WARN x: a number handed back from QML did not read").as_deref(),
            Some("a number handed back from QML did not read")
        );
        assert_eq!(
            in_line("WARN x::wire: a reset mode handed back from QML did not read word=\"hrad\"")
                .as_deref(),
            Some("a reset mode handed back from QML did not read word=\"hrad\"")
        );
        assert_eq!(in_line("a record read back from QML"), None);
    }

    /// The bridge warns of nothing else, and of each value it answers with
    /// a default for, and each word a slot does not know, in these words:
    /// one said in others would pass unseen. That the models say a word so
    /// is `structure::confined`'s to hold.
    #[test]
    fn the_bridge_says_every_misread_in_these_words() {
        let wire = "crates/platitude-app/src/encode/wire.rs";
        let text = std::fs::read_to_string(crate::tree::workspace_root().join(wire))
            .unwrap_or_else(|e| panic!("{wire}: {e}"));
        let warned: Vec<&str> = text.split("tracing::warn!(").skip(1).collect();
        assert!(
            !warned.is_empty(),
            "{wire} warns of nothing: the bridge moved"
        );
        for said in warned {
            let said = said.split(");").next().unwrap_or(said);
            assert!(said.contains(MARK), "{wire}: {said}");
        }
    }
}
