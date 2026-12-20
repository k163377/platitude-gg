//! A binding whose value its property could not take, as Qt says it
//! (`super::nets`): a function, a value of another type, or `undefined` —
//! the last only for a property that is neither `var` nor resettable.
//!
//! Qt leaves the write out and carries on (`QQmlBinding::slowWrite`,
//! `QQmlPropertyBinding::handleUndefinedAssignment`, v6.12.1), so the
//! property keeps what it held — its default, for a binding that never
//! gave anything else — and the part stands in a state nothing it reads
//! says. A QtTest that stands a part without what it reads comes to one.
//!
//! Out of its sight: `undefined` puts a property declared with a `RESET`
//! (`width`, `height`, the anchors, a `Rectangle`'s `color`) back to its
//! reset value, and Qt says nothing.
//!
//! The same from a handler is a throw (`super::thrown`).

use super::nets::{Net, placed};

/// What Qt says ahead of the value, whatever the value was. ASCII, so a
/// Windows Qt's code page leaves it readable.
pub(super) const MARKS: [&str; 1] = ["Unable to assign "];

pub(super) const NET: Net = Net {
    called: "not assigned",
    in_line,
    meaning: "a binding gave its property a value it cannot take (verify::unassigned): Qt left \
              the write out and carried on, the property keeping what it held, so neither the \
              exit, a case's own checks nor the picture shows it — a red until the binding \
              always has a value of the property's type. A QtTest stands its part with all the \
              part reads.",
};

fn in_line(line: &str) -> Option<String> {
    placed(line, &MARKS)
}

#[cfg(test)]
mod tests {
    use super::in_line;

    /// The two kinds of binding Qt has word it apart (Qt 6.12.1).
    #[test]
    fn a_value_not_taken_is_read_whatever_it_was() {
        for (line, said) in [
            (
                "QWARN  : qmltestrunner::SideClip::test_x() \
                 file:///C:/w/import/platitude/ui/BandStateGroup.qml:539:13: Unable to assign \
                 [undefined] to QString",
                "BandStateGroup.qml:539:13: Unable to assign [undefined] to QString",
            ),
            (
                "qrc:/qt/qml/platitude/ui/CodeChip.qml:9:5: QML CodeChip: Unable to assign \
                 [undefined] to \"x\"",
                "CodeChip.qml:9:5: QML CodeChip: Unable to assign [undefined] to \"x\"",
            ),
            (
                "qrc:/qt/qml/platitude/ui/CodeChip.qml:9:5: Unable to assign QString to int",
                "CodeChip.qml:9:5: Unable to assign QString to int",
            ),
        ] {
            assert_eq!(in_line(line).as_deref(), Some(said));
        }
        assert_eq!(in_line("qrc:/a/X.qml:1: assigned"), None);
    }
}
