//! A name a QML type declares over its base type's, as Qt says it
//! (`super::nets`): a signal or a function under the name of a signal or a
//! property's change signal the base has, a member over one the base marks
//! final, and a property over one the base marks virtual (`Item.enabled`,
//! `Text.font`) with neither `override` nor `final` of its own.
//!
//! Qt warns of it while the type loads and carries on with both: a signal
//! of the type's own hides the base's, which then reaches no `on<Name>`
//! written for it, a member over a final one is the one never used, and a
//! property over a virtual one answers whoever reads the name while the
//! base's C++ goes on reading its own. Which of the two a reader meets shows
//! nowhere, and Qt means to make the first a load error
//! (`qqmlpropertycachecreator_p.h`, v6.12.1).
//!
//! A property over a plain one — neither final nor virtual, as a QML base's
//! is unless it says so — Qt says at the debug level alone, which no run
//! prints: that one is the rule's to keep (.claude/rules-refs/app-ui.md
//! 「基底型に在る名前で property を宣言しない」).

use super::nets::Net;

/// What Qt says of it, whatever precedes or follows: the creator's words
/// for a signal and for a function alike, and `QQmlPropertyCache`'s for a
/// final member and for a virtual one (`maybeLog`, v6.12.1). ASCII, so a
/// Windows Qt's code page leaves them readable.
const MARKS: [&str; 3] = [
    "invalid override of property change signal or superclass signal",
    "The override won't be used",
    "overrides a member of the base object",
];

pub(super) const NET: Net = Net {
    called: "name taken over",
    in_line,
    meaning: "a QML type declares a name its base type has (verify::overrides): Qt warns while \
              the type loads and carries on with both, so neither the exit nor the picture shows \
              which of them is read — a red until the name is the type's own \
              (.claude/rules-refs/app-ui.md「自前の signal」「基底型に在る名前」).",
};

/// The line whole, if it says one: it alone names the type, by the place of
/// the declaration or by the class with the number it got as it loaded.
fn in_line(line: &str) -> Option<String> {
    MARKS
        .iter()
        .any(|mark| line.contains(mark))
        .then(|| line.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::{MARKS, in_line};

    /// The lines a `Dialog` with `signal discarded()`, a `Popup` with
    /// `function opened()` and an `Item` with `property bool enabled` say as
    /// they load (Qt 6.12.1).
    #[test]
    fn a_name_taken_over_is_read_wherever_it_is_said() {
        let signal = "qt.qml.invalidOverride: qrc:/qt/qml/platitude/ui/GitWaitDialog.qml:41:12: \
                      Duplicate signal name: invalid override of property change signal or \
                      superclass signal";
        let function = "qt.qml.invalidOverride: file:///C:/w/tst_x.qml:10:50: Duplicate method \
                        name: invalid override of property change signal or superclass signal";
        let last = "qt.qml.propertyCache.append: Final member opened is overridden in class \
                    Popup_QMLTYPE_2_QML_10. The override won't be used.";
        let open = "qt.qml.propertyCache.append: Member enabled of the object \
                    Enabled_QMLTYPE_4 overrides a member of the base object. Consider renaming \
                    it or adding final or override specifier";
        for line in [signal, function, last, open] {
            assert_eq!(in_line(line).as_deref(), Some(line));
        }
        assert_eq!(in_line("qrc:/a/X.qml:3: Duplicate signal"), None);
    }

    /// The presses' scenes run in a child of the app's own tests, which
    /// reads its lines itself: it fails one on these too.
    #[test]
    fn a_presses_scene_fails_on_the_same_words() {
        let child = "crates/platitude-app/src/presses/child.rs";
        let text = std::fs::read_to_string(crate::tree::workspace_root().join(child))
            .unwrap_or_else(|e| panic!("{child}: {e}"));
        for mark in MARKS {
            assert!(text.contains(&format!("\"{mark}\"")), "{child}: {mark}");
        }
    }
}
