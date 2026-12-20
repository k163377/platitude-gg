//! Qt's words for a layout that does not come to rest (`super::nets`).
//!
//! - `Binding loop detected for property "<p>"`: a binding whose
//!   evaluation wrote what it read. Qt drops the write and carries on, so
//!   the value standing is whichever pass came last
//!   (`QQmlBinding::printBindingLoopError`,
//!   `QQmlPropertyBinding::createBindingLoopErrorDescription`, v6.12.0).
//! - `possible QQuickItem::polish() loop`: an item polished again inside
//!   its own `updatePolish()`, a thousand times running; Qt gives up at
//!   ten thousand and the layout stands where it was
//!   (`qquickwindow.cpp`'s `PolishLoopDetector`, v6.12.0).
//! - `Possible anchor loop detected on <fill | centerIn | … anchor>.`: an
//!   item's anchors set again and again inside their own update, which Qt
//!   leaves there (`qquickanchors.cpp`, v6.12.1).
//! - `Qt Quick Layouts: Detected recursive rearrange.`: a layout laid out
//!   again from inside its own laying out; Qt aborts it
//!   (`QQuickGridLayoutBase::rearrange`, v6.12.1).
//! - `Safe area binding loop detected`: margins that move whatever reads
//!   them, and are moved by it (`qquicksafearea.cpp`, v6.12.1).
//!
//! None of them moves an exit code or a case's verdict, and a picture is of
//! whichever pass came last: Qt says it as a warning and nothing else
//! does. What Qt logs of a loop as a debug message (`Layout polish loop
//! detected for`) is a pass it goes on with, and is never said in a run.
//!
//! Each is `qmlWarning(object)`: the line is the object's place and type
//! — `<url>:<line>:<column>: QML <type>: <words>` — or the type and the
//! words alone for an object with no QML context. ASCII, so a Windows Qt's
//! code page leaves it readable (verify-ui skill).

use super::nets::{Net, placed};

pub(super) const NET: Net = Net {
    called: "loop",
    in_line,
    meaning: "Qt said a layout does not come to rest (verify::loops): a binding that writes what \
              it reads, or an item polished, anchored or laid out again inside its own pass. Qt \
              drops the write or gives the pass up and carries on, so neither the exit nor the \
              picture shows it — a red until the loop is gone.",
};

/// What Qt says of each loop, whatever precedes or follows it.
const MARKS: [&str; 5] = [
    "Binding loop detected",
    "possible QQuickItem::polish() loop",
    "Possible anchor loop detected",
    "Detected recursive rearrange",
    "Safe area binding loop detected",
];

fn in_line(line: &str) -> Option<String> {
    placed(line, &MARKS)
}

#[cfg(test)]
mod tests {
    use super::{MARKS, in_line};

    /// The words of a loop as the app says them — with a bindable property's
    /// nothing follows the name —, and an object's with no QML context.
    #[test]
    fn a_loop_is_read_with_or_without_a_place() {
        for (line, said) in [
            (
                "qrc:/qt/qml/platitude/ui/CardText.qml:414:9: QML QQuickTextEdit: Binding loop \
                 detected for property \"width\"",
                "CardText.qml:414:9: QML QQuickTextEdit: Binding loop detected for property \
                 \"width\"",
            ),
            (
                "qrc:/qt/qml/platitude/ui/GraphPane.qml:40:5: QML ListView: possible \
                 QQuickItem::polish() loop",
                "GraphPane.qml:40:5: QML ListView: possible QQuickItem::polish() loop",
            ),
            (
                "QML Item: Binding loop detected for property \"x\"",
                "QML Item: Binding loop detected for property \"x\"",
            ),
        ] {
            assert_eq!(in_line(line).as_deref(), Some(said));
        }
        for quiet in [
            "qrc:/qt/qml/platitude/ui/NavSections.qml:178:9",
            "qrc:/qt/qml/platitude/ui/X.qml:3: TypeError: Cannot read property 'a' of null",
            "QQuickItem(0x1) called polish() inside updatePolish() of ListView",
        ] {
            assert_eq!(in_line(quiet), None, "{quiet}");
        }
    }

    /// The loops Qt Quick's own anchors and layouts give up on, as a
    /// qmltestrunner says them (Qt 6.12.1), and a window's safe area.
    #[test]
    fn a_loop_of_anchors_of_a_layout_and_of_a_safe_area_is_one() {
        for words in [
            "tst_x.qml:25:13: QML QQuickItem: Possible anchor loop detected on fill.",
            "tst_x.qml:12:13: QML GridLayout: Qt Quick Layouts: Detected recursive rearrange. \
             Aborting after two iterations.",
            "tst_x.qml:3:5: QML Item: Safe area binding loop detected",
        ] {
            let log = format!("QWARN  : qmltestrunner::LoopWords::test_all() file:///C:/w/{words}");
            assert_eq!(in_line(&log).as_deref(), Some(words));
        }
    }

    /// The presses' scenes run in a child of the app's own tests, which
    /// reads its lines itself: the loops it fails one on are these.
    #[test]
    fn a_presses_scene_fails_on_the_same_loops() {
        let child = "crates/platitude-app/src/presses/child.rs";
        let text = std::fs::read_to_string(crate::tree::workspace_root().join(child))
            .unwrap_or_else(|e| panic!("{child}: {e}"));
        for mark in MARKS {
            assert!(text.contains(&format!("\"{mark}\"")), "{child}: {mark}");
        }
    }
}
