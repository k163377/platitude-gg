//! A JavaScript exception QML said (`super::nets`). Thrown in a binding or
//! a handler, it ends that evaluation and nothing else: the engine says it
//! as a warning and carries on, the property keeping whatever it held — so
//! neither the exit, a case's verdict nor the picture shows it, and a case
//! whose own checks read past the property goes green over it.
//!
//! The engine places the throw where it was thrown: `<url>:<line>:
//! <name>: <words>` (`QV4::ExecutionEngine::throwError`, v6.12.0). It is
//! told by its file's name and line, the error's name and its words: the url
//! is `qrc:` in the app and `file:` in the staged import tree, and the words
//! name an object by an address and a type number that differ from one to
//! the next of a kind, which [`steady`] leaves out. ASCII, so a Windows Qt's
//! code page leaves it readable.

use super::nets::Net;

pub(super) const NET: Net = Net {
    called: "threw",
    in_line,
    meaning: "QML threw (verify::thrown): a binding or a handler stopped at the throw and the \
              engine carried on, the property keeping what it held, so neither the exit, a \
              case's own checks nor the picture shows it — a red until nothing throws. A QtTest \
              stands its part with all the part reads, and a case that throws on purpose asks \
              for the warning with ignoreWarning.",
};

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

/// The exception `line` says, if it says one: an error's name straight
/// after a QML or JavaScript file's place, that place by the file's name.
fn in_line(line: &str) -> Option<String> {
    NAMES.iter().find_map(|name| {
        let mut from = 0;
        while let Some(found) = line[from..].find(&format!(": {name}: ")) {
            let at = from + found;
            if let Some(place) = place_before(&line[..at]) {
                return Some(format!("{place}: {}", steady(line[at + 2..].trim_end())));
            }
            from = at + 2;
        }
        None
    })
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

/// The place `said` ends on, where it is a QML or JavaScript file's with
/// its line: `file:///…/ui/CardText.qml:280` is `CardText.qml:280`.
fn place_before(said: &str) -> Option<&str> {
    let place = said.split_whitespace().last()?;
    let place = place.rsplit(['/', '\\']).next().unwrap_or(place);
    let (file, line) = place.rsplit_once(':')?;
    if line.is_empty() || !line.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    [".qml", ".js", ".mjs"]
        .iter()
        .any(|ext| file.ends_with(ext))
        .then_some(place)
}

#[cfg(test)]
mod tests {
    use super::in_line;

    /// The words of a throw as a QtTest log and the app say them: the
    /// place's url differs, the throw does not.
    #[test]
    fn a_throw_is_told_by_its_place_and_its_words_wherever_it_is_said() {
        let log = "QWARN  : qmltestrunner::ReportDress::test_a() file:///C:/w/target/qmltest/7900/\
                   import/platitude/ui/CardText.qml:280: TypeError: Cannot read property '0' of \
                   undefined";
        let app = "qrc:/qt/qml/platitude/ui/CardText.qml:280: TypeError: Cannot read property '0' \
                   of undefined";
        assert_eq!(
            in_line(log).as_deref(),
            Some("CardText.qml:280: TypeError: Cannot read property '0' of undefined")
        );
        assert_eq!(in_line(app), in_line(log));
        let script = "qrc:/qt/qml/platitude/ui/inked.js:12: ReferenceError: band is not defined";
        assert_eq!(
            in_line(script).as_deref(),
            Some("inked.js:12: ReferenceError: band is not defined")
        );
    }

    /// The plain `Error` QML throws for a write it cannot make is a throw.
    #[test]
    fn a_plain_error_is_a_throw() {
        let write = "QWARN  : qmltestrunner::Probe::test_a() file:///C:/w/tst_probe.qml:10: Error: \
                     Cannot assign to non-existent property \"noSuchProp\"";
        assert_eq!(
            in_line(write).as_deref(),
            Some("tst_probe.qml:10: Error: Cannot assign to non-existent property \"noSuchProp\"")
        );
    }

    /// Words that name an error outside a file's place are not a throw: a
    /// case's own message, a git error quoted in a log.
    #[test]
    fn an_error_named_anywhere_else_is_not_a_throw() {
        for line in [
            "QDEBUG : qml: expected TypeError: none",
            "fatal: TypeError: not a git repository",
            "qrc:/qt/qml/platitude/ui/Main.qml: TypeError: x",
            "file:///C:/w/notes.txt:3: TypeError: x",
        ] {
            assert_eq!(in_line(line), None, "{line}");
        }
    }

    /// A throw naming an object is the same throw whichever object of the
    /// kind it came of: an address and a type number are the run's.
    #[test]
    fn a_throw_naming_an_object_is_told_without_its_address() {
        let one = "file:///a/NavItemDelegate.qml:276: TypeError: Property 'worktreeRename' of \
                   object GitFacts_QMLTYPE_5(0x28a6aee6200) is not a function";
        assert_eq!(
            in_line(one).as_deref(),
            Some(
                "NavItemDelegate.qml:276: TypeError: Property 'worktreeRename' of object \
                 GitFacts_QMLTYPE() is not a function"
            )
        );
        let named = "file:///a/X.qml:1: TypeError: Cannot read property 'x' of \
                     QQuickItem_QML_12(0x1c8, \"row\")";
        assert_eq!(
            in_line(named).as_deref(),
            Some("X.qml:1: TypeError: Cannot read property 'x' of QQuickItem_QML(\"row\")")
        );
    }
}
