//! The boundary between the product's QML modules and the harness's,
//! counted by machine (.claude/rules/app-ui.md「QML モジュール」). Who
//! imports the product's own modules is `super::singletons`'.
//!
//! A shipped build carries no `platitude.auto`, and a static type
//! reference resolves at load time, so a product line naming a harness
//! type leaves the shipped build with no window; a read off a harness
//! singleton is no load failure but fails each time its line is
//! evaluated. Every xtask builds the app with the feature
//! (`crate::app_build::HARNESS_FEATURE`), so nothing else here notices.
//!
//! A name is the harness's wherever the code holds it as a word
//! (`crate::lex`) — an object declared, at the line's start or as a
//! property's value (`sourceComponent: TabProbe {`), a property or a
//! parameter typed by it, a read off a singleton
//! (`PageSettled.settled(page)`): whatever the place, the engine resolves
//! it. One in a comment or a string is a reference. An import of the
//! harness's module fails the same load, whatever is named from it.
//!
//! The Rust side's half: the singleton the feature registers
//! (`harness::singleton::Harness`) is not in the qmldir, and the product
//! may neither read it (a shipped build fails the line) nor ask
//! `AppBackend` for its members. Both are read out of the singleton's
//! source, so a property added there is out of reach at once.

use std::path::Path;

use crate::lex::{Lang, Token, tokens};

/// The product's QML, the directories under it included, and the harness
/// module whose names it may not use.
const PRODUCT: &str = "crates/platitude-app/src/ui";
const HARNESS_QMLDIR: &str = "crates/platitude-app/src/auto/qmldir";
/// How a file imports that module, as tokens.
const HARNESS_IMPORT: [&str; 4] = ["import", "platitude", ".", "auto"];
/// The QML-facing harness singleton, whose members say what the product
/// may not ask `AppBackend` for.
const HARNESS_SINGLETON: &str = "crates/platitude-app/src/harness/singleton.rs";
/// What the product calls it, and what it calls the object it may ask.
const SINGLETON: &str = "Harness";
const BACKEND: &str = "AppBackend";

/// One failure per product line that reaches for the harness, and how many
/// names were looked for.
pub(super) fn check(root: &Path) -> Result<(Vec<String>, usize), String> {
    let types = harness_types(root)?;
    let members = singleton_members(root)?;
    let mut failures = Vec::new();
    let product = root.join(PRODUCT);
    let mut files = Vec::new();
    super::collect(&product, &mut files)?;
    files.retain(|path| path.extension().is_some_and(|e| e == "qml"));
    files.sort();
    for path in files {
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("could not read {}: {e}", path.display()))?;
        let shown = super::relative(&product, &path);
        for (line, reach) in reached(&text, &types, &members) {
            failures.push(format!("{PRODUCT}/{shown}:{line} {}", reach.told()));
        }
    }
    Ok((failures, types.len() + members.len()))
}

/// What a product line reaches for that a shipped build does not carry.
#[derive(Debug, PartialEq, Eq)]
enum Reach<'a> {
    /// The harness's module, imported.
    Module,
    /// A type that module exports.
    Type(&'a str),
    /// The singleton the feature registers.
    Singleton,
    /// A member of that singleton, asked of `AppBackend`.
    Member(&'a str),
}

impl Reach<'_> {
    fn told(&self) -> String {
        match self {
            Reach::Module => "imports `platitude.auto`, which a shipped build does not have: the \
                              file would fail to load. Reach it through `HarnessSeat` instead \
                              (.claude/rules/app-ui.md)"
                .to_string(),
            Reach::Type(name) => format!(
                "names the harness type {name} — a shipped build has no `platitude.auto`: the \
                 file would fail to load, or the line each time it runs. Reach it through \
                 `HarnessSeat` instead (.claude/rules/app-ui.md)"
            ),
            Reach::Singleton => format!(
                "reads the harness singleton — a shipped build registers no `{SINGLETON}`, and a \
                 read off a singleton the engine cannot resolve fails each time the line runs. The \
                 product asks its own properties and something else writes them \
                 (.claude/rules/app-ui.md)"
            ),
            Reach::Member(member) => format!(
                "asks `{BACKEND}` for {member}, which is the harness's ({HARNESS_SINGLETON}). \
                 Nothing the product shows may turn on what a run was told to do \
                 (.claude/rules/app-ui.md)"
            ),
        }
    }
}

/// What one product file's code reaches for, each with its line.
fn reached<'a>(
    text: &str,
    types: &'a [Exported],
    members: &'a [String],
) -> Vec<(usize, Reach<'a>)> {
    let code = tokens(text, Lang::Qml);
    let mut found = Vec::new();
    for (at, token) in code.iter().enumerate() {
        let name = token.text.as_str();
        let reach = if spells(&code[at..], &HARNESS_IMPORT) {
            Reach::Module
        } else if let Some(exported) = types.iter().find(|exported| exported.name == name) {
            Reach::Type(&exported.name)
        } else if name == SINGLETON {
            Reach::Singleton
        } else if name == BACKEND
            && let Some(member) = members
                .iter()
                .find(|member| spells(&code[at..], &[BACKEND, ".", member]))
        {
            Reach::Member(member)
        } else {
            continue;
        };
        found.push((token.line, reach));
    }
    found
}

/// Whether `code` begins with `words`, one token each.
fn spells(code: &[Token], words: &[&str]) -> bool {
    code.len() >= words.len()
        && code
            .iter()
            .zip(words)
            .all(|(token, word)| token.text == *word)
}

/// Everything `Harness` puts in front of QML: the `qproperty!` names as
/// written, and the `#[qslot]` fns in camel case — only those, since the
/// file's own `Default` is a `fn` QML never sees.
fn singleton_members(root: &Path) -> Result<Vec<String>, String> {
    let path = root.join(HARNESS_SINGLETON);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let mut members = Vec::new();
    let mut is_slot = false;
    for line in text.lines() {
        let code = line.trim_start();
        if let Some(rest) = code.strip_prefix("qproperty!(\"")
            && let Some(name) = rest.split('"').next()
        {
            members.push(name.to_string());
        } else if is_slot
            && let Some(rest) = code.strip_prefix("fn ")
            && let Some(name) = rest.split('(').next()
        {
            members.push(camel(name));
        }
        // Assumes `#[qslot]` stands on the line right above its `fn`.
        is_slot = code == "#[qslot]";
    }
    if members.is_empty() {
        return Err(format!("{HARNESS_SINGLETON} puts nothing in front of QML"));
    }
    Ok(members)
}

/// `open_session_count` → `openSessionCount`, the name Qt registers the
/// slot under (`#[qobject(ConvertToCamelCase)]`).
fn camel(snake: &str) -> String {
    let mut out = String::with_capacity(snake.len());
    let mut rising = false;
    for ch in snake.chars() {
        if ch == '_' {
            rising = true;
        } else if rising {
            out.extend(ch.to_uppercase());
            rising = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// One type a qmldir exports.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Exported {
    pub(super) name: String,
    pub(super) singleton: bool,
}

/// The types `platitude.auto` exports, off its own qmldir.
fn harness_types(root: &Path) -> Result<Vec<Exported>, String> {
    let path = root.join(HARNESS_QMLDIR);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    let types: Vec<Exported> = text.lines().filter_map(exported).collect();
    if types.is_empty() {
        return Err(format!("{HARNESS_QMLDIR} lists no types"));
    }
    Ok(types)
}

/// The type a qmldir line exports, by Qt's grammar (`QQmlDirParser::parse`):
/// `[singleton] <Type> [<version>] <file>`, where a `.js` / `.mjs` file is a
/// script and a word starting `#` starts a comment. A QML type's name starts
/// upper case, so a directive (`module`, `plugin` …) exports nothing, and
/// neither does an `internal` line: that type is the module's own.
pub(super) fn exported(line: &str) -> Option<Exported> {
    let words: Vec<&str> = line
        .split_whitespace()
        .take_while(|word| !word.starts_with('#'))
        .collect();
    let (singleton, rest) = match words.as_slice() {
        ["singleton", rest @ ..] => (true, rest),
        rest => (false, rest),
    };
    let (name, file) = match rest {
        [name, file] | [name, _, file] => (*name, *file),
        _ => return None,
    };
    let script = file.ends_with(".js") || file.ends_with(".mjs");
    (name.starts_with(|c: char| c.is_ascii_uppercase()) && !script).then(|| Exported {
        name: name.to_string(),
        singleton,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `line`, under an object's first line, reaches for where the
    /// harness exports `TabProbe` and the singleton `PageSettled` and its
    /// own singleton has an `autoAct`.
    fn reach_of(line: &str) -> Vec<String> {
        let types = [
            "TabProbe 1.0 TabProbe.qml",
            "singleton PageSettled 1.0 PageSettled.qml",
        ]
        .map(|line| exported(line).expect("a type's line"));
        let members = ["autoAct".to_string()];
        reached(&format!("Item {{\n{line}\n}}\n"), &types, &members)
            .into_iter()
            .map(|(number, reach)| {
                assert_eq!(number, 2, "{line}");
                match reach {
                    Reach::Module => "platitude.auto".to_string(),
                    Reach::Type(name) | Reach::Member(name) => name.to_string(),
                    Reach::Singleton => SINGLETON.to_string(),
                }
            })
            .collect()
    }

    #[test]
    fn a_name_the_code_holds_is_reached_for_wherever_it_stands() {
        for (line, named) in [
            ("import platitude.auto", "platitude.auto"),
            ("import platitude.auto 1.0 as Auto", "platitude.auto"),
            ("    TabProbe {", "TabProbe"),
            ("TabProbe{", "TabProbe"),
            ("    sourceComponent: TabProbe {", "TabProbe"),
            ("    component Probe: TabProbe {", "TabProbe"),
            ("    Component { TabProbe { } }", "TabProbe"),
            ("    property TabProbe probe", "TabProbe"),
            ("    required property TabProbe probe", "TabProbe"),
            ("    readonly property TabProbe probe: null", "TabProbe"),
            ("    property list<TabProbe> probes", "TabProbe"),
            ("    function take(probe: TabProbe): void {", "TabProbe"),
            ("    signal taken(probe: TabProbe)", "TabProbe"),
            (
                "    property bool ready: PageSettled.settled(page)",
                "PageSettled",
            ),
            ("    Connections { target: PageSettled }", "PageSettled"),
            ("    active: Harness.autoAct !== \"\"", "Harness"),
            ("    if (AppBackend.autoAct === \"delete-gone\")", "autoAct"),
            ("    text: `${Harness.autoAct}`", "Harness"),
            // An escaped quote does not end the string.
            (
                "    text: \"say \\\"Harness.\\\"\" + Harness.autoAct",
                "Harness",
            ),
        ] {
            assert_eq!(reach_of(line), [named], "{line}");
        }
    }

    #[test]
    fn prose_strings_and_neighbouring_names_are_not() {
        for line in [
            // The product's comments point at the harness constantly.
            "    // reached by `TabProbe`",
            "    /// written by the harness (`Harness.autoAct`)",
            "    shown: seat.ready // as PageSettled.settled says",
            "    /* TabProbe { */",
            // The file the product's own seat loads by URL.
            "    HarnessSeat { part: \"TabProbe.qml\" }",
            "    part: 'Harness.qml'",
            // A longer name that merely starts with one.
            "    TabProbeSeat {",
            // The property's own name only.
            "    property var tabProbe",
            // A call through a seat says nothing about the type.
            "    harness.ask().begin()",
            // The app's own auto-fetch setting.
            "    fetchField.text = AppBackend.autoFetchMinutes > 0",
            "    import platitude.ui.hand",
        ] {
            assert_eq!(reach_of(line), [""; 0], "{line}");
        }
    }

    #[test]
    fn a_slot_is_looked_for_under_the_name_qt_registers_it_by() {
        assert_eq!(camel("open_session_count"), "openSessionCount");
        assert_eq!(camel("report"), "report");
    }

    #[test]
    fn only_the_slots_and_the_properties_are_read_off_the_singleton() {
        let members = singleton_members(&crate::tree::workspace_root()).expect("read the harness");
        assert!(members.iter().any(|name| name == "autoAct"));
        assert!(members.iter().any(|name| name == "openSessionCount"));
        assert!(
            !members.iter().any(|name| name == "default"),
            "the file's own `Default` is a `fn` QML has never heard of"
        );
    }

    #[test]
    fn a_qmldir_line_exports_its_type_and_says_whether_it_is_a_singleton() {
        let singleton = |name: &str| Exported {
            name: name.to_string(),
            singleton: true,
        };
        let plain = |name: &str| Exported {
            name: name.to_string(),
            singleton: false,
        };
        for (line, wanted) in [
            (
                "singleton PageSettled 1.0 PageSettled.qml",
                singleton("PageSettled"),
            ),
            ("singleton Awaited Awaited.qml", singleton("Awaited")),
            ("TabProbe 1.0 TabProbe.qml", plain("TabProbe")),
            ("TabProbe TabProbe.qml", plain("TabProbe")),
            (
                "TabProbe 1.0 TabProbe.qml # the tab's probe",
                plain("TabProbe"),
            ),
        ] {
            assert_eq!(exported(line), Some(wanted), "{line}");
        }
        for line in [
            "module platitude.auto",
            "internal Seat Seat.qml",
            "internal Seat 1.0 Seat.qml",
            "# Note 1.0 Note.qml",
            "plugin auto",
            "Tools 1.0 tools.js",
            "Tools 1.0 tools.mjs",
            "",
        ] {
            assert_eq!(exported(line), None, "{line}");
        }
        let names = harness_types(&crate::tree::workspace_root()).expect("read the qmldir");
        for name in ["Awaited", "PageSettled"] {
            assert!(names.contains(&singleton(name)), "{names:#?}");
        }
    }

    /// The names are looked for off the harness's own qmldir, in every
    /// directory under the product's.
    #[test]
    fn a_product_file_that_reaches_for_the_harness_is_named_with_its_line() {
        let root = crate::yard::Yard::new("structure-harness-singleton");
        let write = |path: &str, text: &str| {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().expect("a parent")).expect("the fixture's dirs");
            std::fs::write(file, text).expect("the fixture");
        };
        write(
            HARNESS_QMLDIR,
            "module platitude.auto\nTabProbe 1.0 TabProbe.qml\n\
             singleton PageSettled 1.0 PageSettled.qml\n",
        );
        write(HARNESS_SINGLETON, "    qproperty!(\"autoAct\", String),\n");
        // Only line 3 reads it: the others mention it in a comment or a string.
        write(
            &format!("{PRODUCT}/RepoPage.qml"),
            "Item {\n    /// PageSettled.settled(page) waits on it\n    \
             readonly property bool ready: PageSettled.settled(page)\n    \
             readonly property bool shown: seat.ready // as PageSettled.settled says\n    \
             readonly property string part: \"PageSettled.qml\"\n}\n",
        );
        // A module of singletons under the product's directory is the product too.
        write(
            &format!("{PRODUCT}/words/Words.qml"),
            "QtObject {\n    readonly property bool ready: PageSettled.settled(null)\n}\n",
        );
        let (failures, names) = check(&root).expect("scan the fixture");
        assert_eq!(names, 3, "two types and the singleton's one member");
        assert_eq!(failures.len(), 2, "{failures:#?}");
        for (failure, place) in failures
            .iter()
            .zip(["RepoPage.qml:3", "ui/words/Words.qml:2"])
        {
            assert!(
                failure.contains(place) && failure.contains("PageSettled"),
                "{place}: {failures:#?}"
            );
        }
    }

    /// The rule the count is for: the tree it runs on passes it.
    #[test]
    fn the_product_reaches_for_nothing_a_shipped_build_lacks() {
        let (failures, names) = check(&crate::tree::workspace_root()).expect("scan the product");
        assert!(failures.is_empty(), "{failures:#?}");
        assert!(
            names > 1,
            "the harness puts more than one name out of reach"
        );
    }
}
