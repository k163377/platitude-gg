//! A menu row its menu has no part for, as the app says it
//! (`super::nets`).
//!
//! The drawer (`MenuLines.draw`) stands such a row nowhere and says so in
//! a warning: nothing else shows it — the exit is clean and the picture is
//! of a menu one row short. `cargo xtask structure` sees only that every
//! row of core's type has a part in some menu; which rows a menu needs is
//! its classes', known once an answer comes. A test that stands a gap on
//! purpose asks for the warning with `ignoreWarning`, which takes it out
//! of the log.

use super::nets::Net;

/// What `MenuLines` says ahead of the rows it found no part for — held to
/// the drawer's own `console.warn` by `structure::menu_words`. ASCII,
/// so a Windows console's code page leaves it readable.
pub(crate) const MARK: &str = "MenuLines: a row with no part: ";

pub(super) const NET: Net = Net {
    called: "no part for",
    in_line,
    meaning: "a menu was handed rows it has no part for (verify::gaps): the drawer stood them \
              nowhere, so the menu came up short and neither the exit nor the picture shows it — \
              a red until the menu declares a part for every row its classes have, in the card \
              its seat names (menu::Row::place).",
};

/// The rows `line` says have no part, if it says a gap.
fn in_line(line: &str) -> Option<String> {
    let at = line.find(MARK)?;
    Some(line[at + MARK.len()..].trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::in_line;

    /// The words the drawer says, as the app and a QtTest log carry them:
    /// whatever precedes them, the rows follow the mark.
    #[test]
    fn a_gap_is_read_wherever_it_is_said() {
        let app = "qrc:/qt/qml/platitude/ui/MenuLines.qml:128: MenuLines: a row with no part: \
                   pull, tag/delete-tag-both";
        let log = "QWARN  : qmltestrunner::CommitRowMenu::test_x() MenuLines: a row with no \
                   part: pull, tag/delete-tag-both";
        assert_eq!(in_line(app).as_deref(), Some("pull, tag/delete-tag-both"));
        assert_eq!(in_line(log), in_line(app));
        assert_eq!(in_line("qml: MenuLines drew"), None);
    }
}
