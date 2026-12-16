//! A JavaScript exception QML said, read off a verify-ui run's lines
//! (`super::outcome`) and a `qmltestrunner`'s log and stderr
//! (`crate::qmltest`). Either is a red whatever else the run or the case
//! came to.
//!
//! An exception thrown in a binding or a handler ends that evaluation and
//! nothing else: the engine says it as a warning and carries on, the
//! property keeping whatever it held — so neither the exit, a case's
//! verdict nor the picture shows it, and a case whose own checks read past
//! the property goes green over it. A case that throws on purpose asks for
//! the warning with `ignoreWarning`, which takes it out of the log.
//!
//! The engine places the throw where it was thrown: `<url>:<line>:
//! <name>: <words>` (`QV4::ExecutionEngine::throwError`, v6.12.0). It is
//! known by its file's name, the error's name and its words: the url is
//! `qrc:` in the app and `file:` in the staged import tree, the line moves
//! with any comment above it, and the words name an object by an address
//! and a type number that differ run to run, which [`Thrown::said`] leaves
//! out. ASCII, so a Windows Qt's code page leaves it readable.

/// The errors the engine throws of its own accord (ECMA-262 §20.5.5), and
/// the plain `Error` QML throws for a write it cannot make (`Cannot assign
/// to non-existent property "x"`, `QV4::QObjectWrapper::virtualPut`) or a
/// script throws itself.
const NAMES: [&str; 7] = [
    "Error",
    "TypeError",
    "ReferenceError",
    "RangeError",
    "SyntaxError",
    "URIError",
    "EvalError",
];

/// One exception, as a line places it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Thrown {
    /// The file it was thrown in, by name (`CardText.qml`).
    pub(crate) file: String,
    /// The error's name and its words (`TypeError: Cannot read property
    /// '0' of undefined`), an object's address and its type's number left
    /// out: `Property 'f' of object GitFacts_QMLTYPE_5(0x28a6aee6200)` is
    /// `Property 'f' of object GitFacts_QMLTYPE()`.
    pub(crate) said: String,
}

impl Thrown {
    /// The exception `line` says, if it says one: an error's name straight
    /// after a QML or JavaScript file's place.
    pub(crate) fn in_line(line: &str) -> Option<Thrown> {
        NAMES.iter().find_map(|name| {
            let mut from = 0;
            while let Some(found) = line[from..].find(&format!(": {name}: ")) {
                let at = from + found;
                if let Some(file) = file_before(&line[..at]) {
                    let said = steady(line[at + 2..].trim_end());
                    return Some(Thrown { file, said });
                }
                from = at + 2;
            }
            None
        })
    }
}

impl std::fmt::Display for Thrown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.file, self.said)
    }
}

/// `words` without what differs run to run: an object's address
/// (`(0x28a6aee6200)` is `()`, and `(0x1c8, "name")` of one with an
/// `objectName` is `("name")`) and its QML type's number (`_QMLTYPE_5` is
/// `_QMLTYPE`, `QQuickItem_QML_12` of one declaring properties is
/// `QQuickItem_QML`).
fn steady(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let mut rest = words;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix("(0x")
            && let Some(close) = tail.find(')')
            && let (address, named) = tail[..close]
                .split_once(", ")
                .map_or((&tail[..close], ""), |(address, named)| (address, named))
            && !address.is_empty()
            && address.bytes().all(|b| b.is_ascii_hexdigit())
        {
            out.push('(');
            out.push_str(named);
            out.push(')');
            rest = &tail[close + 1..];
        } else if let Some(tail) = rest.strip_prefix("_QMLTYPE_") {
            out.push_str("_QMLTYPE");
            rest = tail.trim_start_matches(|c: char| c.is_ascii_digit());
        } else if let Some(tail) = rest.strip_prefix("_QML_")
            && tail.starts_with(|c: char| c.is_ascii_digit())
        {
            out.push_str("_QML");
            rest = tail.trim_start_matches(|c: char| c.is_ascii_digit());
        } else {
            let next = rest.chars().next().map_or(1, char::len_utf8);
            out.push_str(&rest[..next]);
            rest = &rest[next..];
        }
    }
    out
}

/// A throw that stands, and why: said by the tests that stand the part so,
/// judged by nothing — the same throw said by any other test is a red.
pub(crate) struct Allowed {
    /// [`Thrown::file`].
    pub(crate) file: &'static str,
    /// [`Thrown::said`].
    pub(crate) said: &'static str,
    /// The tests it stands in, by file name (`tst_bandgroup.qml`).
    pub(crate) tests: &'static [&'static str],
    pub(crate) why: &'static str,
}

/// The throws that stand: each a test that stands a part without what the
/// part reads, the part's binding throwing where the app has it. Apart
/// from the parts' own faults, each is the test's to mend — and then its
/// line here goes.
pub(crate) const ALLOWED: &[Allowed] = &[
    Allowed {
        file: "BandStateGroup.qml",
        said: "ReferenceError: AppBackend is not defined",
        tests: &["tst_bandgroup.qml"],
        why: "tst_bandgroup stands the band with no AppBackend, which the app sets on the root context",
    },
    Allowed {
        file: "WindowShape.qml",
        said: "ReferenceError: AppBackend is not defined",
        tests: &["tst_windowshape.qml"],
        why: "tst_windowshape stands the shape with no AppBackend, which the app sets on the root context",
    },
    Allowed {
        file: "DiffLineCell.qml",
        said: "TypeError: Cannot call method 'rectsOf' of undefined",
        tests: &["tst_diffpress.qml"],
        why: "tst_diffpress stands its cells with no ruler (DiffLineCell.ruler), which the diff view hands each",
    },
    Allowed {
        file: "NavItemDelegate.qml",
        said: "TypeError: Property 'worktreeRename' of object GitFacts_QMLTYPE() is not a function",
        tests: &["tst_navfacts.qml", "tst_navrowlight.qml"],
        why: "tst_navfacts and tst_navrowlight stand their rows over a GitFacts stand-in without \
              worktreeRename",
    },
    Allowed {
        file: "GraphRowDelegate.qml",
        said: "TypeError: Property 'carriedAt' of object QQmlListModel() is not a function",
        tests: &["tst_graphhover.qml"],
        why: "tst_graphhover stands its rows over a ListModel, which has no carriedAt of the graph's model",
    },
];

/// Why `found` stands where `test` (a test's file name) said it, if
/// [`ALLOWED`] names it for that test; said by no test, it never stands.
fn allowance(found: &Thrown, test: Option<&str>) -> Option<&'static str> {
    let test = test?;
    ALLOWED
        .iter()
        .find(|allowed| {
            allowed.file == found.file
                && allowed.said == found.said
                && allowed.tests.contains(&test)
        })
        .map(|allowed| allowed.why)
}

/// The throw `line` says that nothing allows `test` (a test's file name,
/// `None` for no test's), if it says one.
pub(crate) fn refused(line: &str, test: Option<&str>) -> Option<Thrown> {
    Thrown::in_line(line).filter(|found| allowance(found, test).is_none())
}

/// The file `place` ends on, by name, where it is a QML or JavaScript
/// file's place with its line: `file:///…/ui/CardText.qml:280` is
/// `CardText.qml`.
fn file_before(place: &str) -> Option<String> {
    let place = place.split_whitespace().last()?;
    let (file, line) = place.rsplit_once(':')?;
    if line.is_empty() || !line.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    [".qml", ".js", ".mjs"]
        .iter()
        .any(|ext| name.ends_with(ext))
        .then(|| name.to_string())
}

/// One exception the lines of one test said, however often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Met {
    pub(crate) found: Thrown,
    /// The test that said it, by file name; `None` for lines no test's.
    pub(crate) test: Option<String>,
    pub(crate) times: usize,
    /// The first line that said it, as it came.
    pub(crate) first: String,
    /// Why it stands ([`ALLOWED`]); `None` for a red.
    pub(crate) allowed: Option<&'static str>,
}

impl std::fmt::Display for Met {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.found)?;
        if self.times > 1 {
            write!(f, " ({} times)", self.times)?;
        }
        if let Some(test) = &self.test {
            write!(f, " in {test}")?;
        }
        match self.allowed {
            Some(why) => write!(f, " — allowed: {why}"),
            None => Ok(()),
        }
    }
}

/// The exceptions `lines` say — each line with the test that said it, by
/// file name — each once for each test that said it, in the order they
/// first came.
pub(crate) fn met<'a>(lines: impl IntoIterator<Item = (&'a str, Option<String>)>) -> Vec<Met> {
    let mut met: Vec<Met> = Vec::new();
    for (line, test) in lines {
        let Some(found) = Thrown::in_line(line) else {
            continue;
        };
        match met
            .iter_mut()
            .find(|had| had.found == found && had.test == test)
        {
            Some(had) => had.times += 1,
            None => met.push(Met {
                allowed: allowance(&found, test.as_deref()),
                found,
                test,
                times: 1,
                first: line.trim().to_string(),
            }),
        }
    }
    met
}

/// What a red for an exception means, said after the exceptions it names.
pub(crate) const MEANING: &str = "QML threw (verify::thrown): a binding or a handler stopped at \
     the throw and the engine carried on, the property keeping what it held, so neither the exit, \
     a case's own checks nor the picture shows it — a red until nothing throws. A QtTest case \
     that throws on purpose asks for the warning with ignoreWarning; one whose stand lacks what \
     the part reads is named, with its reason, in verify::thrown::ALLOWED.";

#[cfg(test)]
mod tests {
    use super::{ALLOWED, Thrown, met, refused};

    /// The words of a throw as a QtTest log and the app say them: the
    /// place's url and its line differ, the throw does not.
    #[test]
    fn a_throw_is_known_by_its_file_and_its_words_wherever_it_is_said() {
        let log = "QWARN  : qmltestrunner::ReportDress::test_a() file:///C:/w/target/qmltest/7900/\
                   import/platitude/ui/CardText.qml:280: TypeError: Cannot read property '0' of \
                   undefined";
        let app = "qrc:/qt/qml/platitude/ui/CardText.qml:283: TypeError: Cannot read property '0' \
                   of undefined";
        let found = Thrown::in_line(log);
        assert_eq!(
            found,
            Some(Thrown {
                file: "CardText.qml".to_string(),
                said: "TypeError: Cannot read property '0' of undefined".to_string(),
            })
        );
        assert_eq!(Thrown::in_line(app), found);
        let js = "file:///C:/w/import/platitude/ui/words/Words.qml:1606: TypeError: Cannot call \
                  method 'replace' of undefined";
        assert_eq!(
            Thrown::in_line(js).map(|t| t.file),
            Some("Words.qml".to_string())
        );
        let reference = "qrc:/qt/qml/platitude/ui/inked.js:12: ReferenceError: band is not defined";
        assert_eq!(
            Thrown::in_line(reference).map(|t| t.said),
            Some("ReferenceError: band is not defined".to_string())
        );
    }

    /// The plain `Error` QML throws for a write it cannot make is a throw,
    /// and an error's name inside another's words is not its own.
    #[test]
    fn a_plain_error_is_a_throw() {
        let write = "QWARN  : qmltestrunner::Probe::test_a() file:///C:/w/tst_probe.qml:10: Error: \
                     Cannot assign to non-existent property \"noSuchProp\"";
        assert_eq!(
            Thrown::in_line(write),
            Some(Thrown {
                file: "tst_probe.qml".to_string(),
                said: "Error: Cannot assign to non-existent property \"noSuchProp\"".to_string(),
            })
        );
        assert_eq!(
            Thrown::in_line("file:///a/X.qml:3: TypeError: x").map(|t| t.said),
            Some("TypeError: x".to_string())
        );
    }

    /// Words that name an error outside a file's place are not a throw: a
    /// case's own message, a git error quoted in a log.
    #[test]
    fn an_error_named_anywhere_else_is_not_a_throw() {
        assert_eq!(
            Thrown::in_line("QDEBUG : qml: expected TypeError: none"),
            None
        );
        assert_eq!(
            Thrown::in_line("fatal: TypeError: not a git repository"),
            None
        );
        assert_eq!(
            Thrown::in_line("qrc:/qt/qml/platitude/ui/Main.qml: TypeError: x"),
            None
        );
        assert_eq!(
            Thrown::in_line("file:///C:/w/notes.txt:3: TypeError: x"),
            None
        );
    }

    /// A throw naming an object is the same throw whichever address and
    /// type number the run gave the object, and the allowed ones stand.
    #[test]
    fn a_throw_naming_an_object_is_known_whatever_the_run_numbered_it() {
        let one = "file:///a/NavItemDelegate.qml:276: TypeError: Property 'worktreeRename' of \
                   object GitFacts_QMLTYPE_5(0x28a6aee6200) is not a function";
        let two = "file:///b/NavItemDelegate.qml:276: TypeError: Property 'worktreeRename' of \
                   object GitFacts_QMLTYPE_12(0x1c86622c7f0) is not a function";
        assert_eq!(Thrown::in_line(one), Thrown::in_line(two));
        let named = |address: &str, number: u32| {
            format!(
                "file:///a/X.qml:1: TypeError: Cannot read property 'x' of \
                 QQuickItem_QML_{number}({address}, \"row\")"
            )
        };
        assert_eq!(
            Thrown::in_line(&named("0x28a6aee6200", 5)),
            Thrown::in_line(&named("0x1c8", 12))
        );
        assert_eq!(
            Thrown::in_line(&named("0x1c8", 12)).map(|t| t.said),
            Some("TypeError: Cannot read property 'x' of QQuickItem_QML(\"row\")".to_string())
        );
        assert_eq!(
            refused(one, Some("tst_navfacts.qml")),
            None,
            "the stand-in's gap is allowed"
        );
        assert!(
            refused(
                "file:///a/CardText.qml:280: TypeError: Cannot read property '0' of undefined",
                Some("tst_navfacts.qml")
            )
            .is_some()
        );
    }

    /// Every allowed throw is said as a throw is, and stands in the tests
    /// it names alone: a stand that names one no line can say allows
    /// nothing, and the same throw said by another test, or by no test, is
    /// a red.
    #[test]
    fn an_allowed_throw_stands_in_its_own_tests_alone() {
        for allowed in ALLOWED {
            let line = format!("file:///a/{}:1: {}", allowed.file, allowed.said);
            for test in allowed.tests {
                assert_eq!(
                    refused(&line, Some(test)),
                    None,
                    "{} in {test}",
                    allowed.said
                );
            }
            assert!(
                refused(&line, Some("tst_elsewhere.qml")).is_some(),
                "{} elsewhere",
                allowed.said
            );
            assert!(
                refused(&line, None).is_some(),
                "{} by no test",
                allowed.said
            );
        }
    }

    /// Every allowed throw names a part and tests that are there: one whose
    /// test went allows nothing, and keeps a reappearance quiet.
    #[test]
    fn every_allowed_throw_names_what_is_there() {
        let root = crate::tree::workspace_root().join("crates/platitude-app");
        let mut parts = Vec::new();
        let mut dirs = vec![root.join("src/ui")];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("the ui tree") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    dirs.push(path);
                } else if let Some(name) = path.file_name() {
                    parts.push(name.to_string_lossy().into_owned());
                }
            }
        }
        for allowed in ALLOWED {
            assert!(
                parts.iter().any(|part| part == allowed.file),
                "{}",
                allowed.file
            );
            for test in allowed.tests {
                assert!(root.join("tests/qml").join(test).is_file(), "{test}");
            }
        }
    }

    /// The same throw said by its own test and by another is two: the one
    /// stands, the other is a red.
    #[test]
    fn a_throw_is_met_once_for_each_test_that_said_it() {
        let said = [
            "QWARN  : qmltestrunner::DiffPress::test_a() file:///a/DiffLineCell.qml:9: TypeError: \
             Cannot call method 'rectsOf' of undefined",
            "QWARN  : qmltestrunner::Other::test_b() file:///a/DiffLineCell.qml:9: TypeError: \
             Cannot call method 'rectsOf' of undefined",
        ];
        let met = met(said.map(|line| {
            let test = if line.contains("DiffPress") {
                "tst_diffpress.qml"
            } else {
                "tst_other.qml"
            };
            (line, Some(test.to_string()))
        }));
        assert_eq!(met.len(), 2);
        assert!(met[0].allowed.is_some(), "its own test's");
        assert_eq!(met[1].allowed, None, "another test's");
    }

    /// One throw said by every evaluation of a binding is one red, named
    /// once.
    #[test]
    fn a_throw_said_again_is_one_throw() {
        let said = [
            "file:///a/CardText.qml:280: TypeError: Cannot read property '0' of undefined",
            "file:///a/Words.qml:1606: TypeError: Cannot call method 'replace' of undefined",
            "file:///a/CardText.qml:280: TypeError: Cannot read property '0' of undefined",
        ];
        let met = met(said.map(|line| (line, Some("tst_x.qml".to_string()))));
        assert_eq!(met.len(), 2);
        assert_eq!(met[0].times, 2);
        assert_eq!(met[1].found.file, "Words.qml");
    }
}
