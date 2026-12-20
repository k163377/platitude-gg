//! Faults a run says in a line of its own and nothing else shows: the exit
//! is clean, every case passes, and the picture is of the state the fault
//! left. Each is read off a verify-ui run's lines (`super::outcome`) and a
//! `qmltestrunner`'s log and stderr (`crate::qmltest`), and is a red
//! whatever else the run or the case came to.
//!
//! None of these stands anywhere; what a test brings about on purpose it
//! asks for with `ignoreWarning`, which takes it out of the log.

/// What reads one kind of fault, and what is said of it.
pub(crate) struct Net {
    /// What a red calls each thing the net caught (`no part for`).
    pub(crate) called: &'static str,
    /// What `line` says of the fault, if it says one.
    pub(crate) in_line: fn(&str) -> Option<String>,
    /// What a red for it means, said after what was caught.
    pub(crate) meaning: &'static str,
}

const NETS: [&Net; 7] = [
    &super::gaps::NET,
    &super::loops::NET,
    &super::misreads::NET,
    &super::overrides::NET,
    &super::thrown::NET,
    &super::unassigned::NET,
    &super::unheard::NET,
];

/// What `line` says from its file's name on, if one of `marks` is in it.
/// The url ahead of the name is `qrc:` in the app and `file:` in the staged
/// import tree, and a QtTest log opens with the case. A line that names no
/// file is answered whole.
pub(super) fn placed(line: &str, marks: &[&str]) -> Option<String> {
    let mark = marks.iter().find_map(|mark| line.find(mark))?;
    let from = line[..mark].rfind(['/', '\\']).map_or(0, |slash| slash + 1);
    Some(line[from..].trim().to_string())
}

/// What one net caught, each thing once, in the order they first came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Caught {
    called: &'static str,
    said: Vec<String>,
    meaning: &'static str,
}

impl std::fmt::Display for Caught {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for said in &self.said {
            writeln!(f, "  {}: {said}", self.called)?;
        }
        write!(f, "  {}", self.meaning)
    }
}

/// What the nets catch in `lines`: one entry for each net that caught
/// anything.
pub(crate) fn caught<'a>(lines: impl IntoIterator<Item = &'a str>) -> Vec<Caught> {
    let mut met: [Vec<String>; NETS.len()] = std::array::from_fn(|_| Vec::new());
    for line in lines {
        for (net, met) in NETS.iter().zip(&mut met) {
            if let Some(said) = (net.in_line)(line)
                && !met.contains(&said)
            {
                met.push(said);
            }
        }
    }
    NETS.iter()
        .zip(met)
        .filter(|(_, said)| !said.is_empty())
        .map(|(net, said)| Caught {
            called: net.called,
            said,
            meaning: net.meaning,
        })
        .collect()
}

/// Whether `line` says a fault a net reads.
pub(crate) fn catch(line: &str) -> bool {
    NETS.iter().any(|net| (net.in_line)(line).is_some())
}

#[cfg(test)]
mod tests {
    use super::{NETS, catch, caught, placed};

    /// A fault said by every stand of a part is one red, named once, under
    /// what its net calls it.
    #[test]
    fn a_fault_said_again_is_named_once() {
        let lines = [
            "MenuLines: a row with no part: pull",
            "INFO bench: nothing of the kind",
            "MenuLines: a row with no part: card reset",
            "MenuLines: a row with no part: pull",
        ];
        let met = caught(lines);
        assert_eq!(met.len(), 1, "{met:?}");
        assert_eq!(met[0].said, ["pull", "card reset"]);
        let said = met[0].to_string();
        assert!(
            said.starts_with("  no part for: pull\n  no part for: card reset\n"),
            "{said}"
        );
        assert!(catch(lines[0]) && !catch(lines[1]));
    }

    /// The app and a QtTest log say one fault under two urls.
    #[test]
    fn a_fault_is_told_by_its_file_wherever_it_is_said() {
        let app = "qrc:/qt/qml/platitude/ui/NavSections.qml:162:5: QML NavList: Binding loop";
        let log = "QWARN  : qmltestrunner::NavRows::test_seat() \
                   file:///C:/w/target/qmltest/42/import/platitude/ui/NavSections.qml:162:5: QML \
                   NavList: Binding loop";
        let said = placed(app, &["no such words", "Binding loop"]);
        assert_eq!(
            said.as_deref(),
            Some("NavSections.qml:162:5: QML NavList: Binding loop")
        );
        assert_eq!(placed(log, &["Binding loop"]), said);
        assert_eq!(placed(app, &["no such words"]), None);
    }

    /// The presses' scenes run in a child of the app's own tests, which
    /// reads its lines itself: it fails one on all Qt warns of here. A
    /// throw it reads by a rule of its own.
    #[test]
    fn a_presses_scene_fails_on_what_qt_warns_of() {
        use crate::verify::{loops, overrides, unassigned, unheard};

        let child = "crates/platitude-app/src/presses/child.rs";
        let text = std::fs::read_to_string(crate::tree::workspace_root().join(child))
            .unwrap_or_else(|e| panic!("{child}: {e}"));
        let missing: Vec<&str> = loops::MARKS
            .into_iter()
            .chain(overrides::MARKS)
            .chain(unassigned::MARKS)
            .chain(unheard::MARKS)
            .filter(|mark| !text.contains(&format!("\"{mark}\"")))
            .collect();
        assert!(missing.is_empty(), "{child} does not read {missing:?}");
    }

    /// What a red says is the reader's only way back to the net that read
    /// it: each names its own module.
    #[test]
    fn every_red_names_its_net() {
        const MODULES: [&str; NETS.len()] = [
            "gaps",
            "loops",
            "misreads",
            "overrides",
            "thrown",
            "unassigned",
            "unheard",
        ];
        for (net, module) in NETS.iter().zip(MODULES) {
            assert!(
                net.meaning.contains(&format!("verify::{module}")),
                "{}",
                net.meaning
            );
        }
    }
}
