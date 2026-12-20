//! A handler written for a signal its target does not have, as Qt says it
//! (`super::nets`).
//!
//! `Connections` takes its functions by name as the target is given, and
//! one named as a handler that matches no signal is warned of and connected
//! to nothing (`QQmlConnections::connectSignalsToMethods`, v6.12.1): what it
//! was to do is never done, and nothing else says so. A signal renamed in
//! the app comes to one, and so does a QtTest whose stand has no such
//! signal. `ignoreUnknownSignals` silences it where a target may lack one.

use super::nets::{Net, placed};

/// Qt's words past the name of the handler. ASCII, so a Windows Qt's code
/// page leaves them readable.
pub(super) const MARKS: [&str; 1] = ["no signal of the target matches the name"];

pub(super) const NET: Net = Net {
    called: "handler of no signal",
    in_line,
    meaning: "a Connections has a handler for a signal its target lacks (verify::unheard): Qt \
              connected it to nothing and carried on, so what it was to do is never done and \
              neither the exit nor the picture shows it — a red until the target has the signal. \
              A QtTest stands its part over a target with every signal the part hears.",
};

fn in_line(line: &str) -> Option<String> {
    placed(line, &MARKS)
}

#[cfg(test)]
mod tests {
    use super::in_line;

    /// As Qt 6.12.1 says it.
    #[test]
    fn a_handler_of_no_signal_is_told_by_its_name() {
        let words = "DetailsPane.qml:148:5: QML Connections: Detected function \"onChanged\" in \
                     Connections element. This is probably intended to be a signal handler but no \
                     signal of the target matches the name.";
        let line = format!("qrc:/qt/qml/platitude/ui/{words}");
        assert_eq!(in_line(&line).as_deref(), Some(words));
        assert_eq!(in_line("QML Connections: a target of its own"), None);
    }
}
