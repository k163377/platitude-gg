//! How a run of the shipped build ended, and what that says of its QML.

use std::time::Duration;

use super::window::{LOAD_CEILING, LOADED, said_loaded};
use crate::app_build::qml_refused;
use crate::wait::Expired;

/// The app's first line (`main`): proof it got as far as running.
const STARTED: &str = "build tree";

/// How the run ended, as the wait saw it.
pub(super) enum Ending {
    /// Still up a [`super::window::STAND`] after its window loaded:
    /// `loaded_at` into the run, for `stood_for`.
    StillUp {
        loaded_at: Duration,
        stood_for: Duration,
    },
    /// It ended on its own, `after` into the run; `code` is `None` for a
    /// signal.
    LeftEarly { code: Option<i32>, after: Duration },
    /// Its window had not loaded at the ceiling, and this runner killed it.
    OutOfTime(Expired),
}

impl Ending {
    /// How the run ended, as a verdict quotes it.
    pub(super) fn account(&self) -> String {
        match self {
            Ending::StillUp {
                loaded_at,
                stood_for,
            } => format!(
                "it was still up {:.1}s in",
                (*loaded_at + *stood_for).as_secs_f32()
            ),
            Ending::LeftEarly { code, after } => format!(
                "it ended on its own {:.1}s in, exit {}",
                after.as_secs_f32(),
                code.map_or("signal".into(), |c| c.to_string())
            ),
            Ending::OutOfTime(_) => format!(
                "it was still up at the {}s ceiling, and was killed",
                LOAD_CEILING.as_secs()
            ),
        }
    }
}

/// The run's verdict: what Qt and the app said first, then how it ended.
/// A pass needs the app's [`LOADED`] among its lines.
///
/// Of Qt's warnings only its word that the window's QML would not load
/// ([`qml_refused`]) fails the run; the others a run may legitimately draw.
pub(super) fn verdict(lines: &[String], ending: &Ending) -> Result<String, String> {
    if lines.iter().any(|l| qml_refused(l)) {
        return Err(
            "the shipped build could not load its QML — Qt's lines above say where. A type in \
             `platitude.ui` that only exists in `platitude.auto` is the usual cause \
             (.claude/rules/app-ui.md「QML モジュール」)"
                .into(),
        );
    }
    if !lines.iter().any(|l| l.contains(STARTED)) {
        return Err(format!(
            "the shipped build never said `{STARTED}` ({}) — it did not get as far as \
             starting, so nothing above is about its QML",
            ending.account()
        ));
    }
    let loaded = lines.iter().any(|l| said_loaded(l));
    match ending {
        Ending::OutOfTime(expired) => Err(format!(
            "{expired} — it never said `{LOADED}`, so nothing says its QML is whole"
        )),
        Ending::LeftEarly { .. } if loaded => Err(format!(
            "the shipped build said `{LOADED}`, then {} — a window that is up stays up",
            ending.account()
        )),
        Ending::StillUp {
            loaded_at,
            stood_for,
        } if loaded => Ok(format!(
            "PASS: the shipped build said `{LOADED}` {:.1}s in and stood {:.1}s more",
            loaded_at.as_secs_f32(),
            stood_for.as_secs_f32()
        )),
        Ending::LeftEarly { .. } | Ending::StillUp { .. } => Err(format!(
            "the shipped build never said `{LOADED}` ({}), so nothing says its QML is whole",
            ending.account()
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Ending, STARTED, verdict};
    use crate::wait::{Budget, Wait};

    /// Two of the app's lines, as it writes them.
    const BUILD_TREE: &str = "2026-10-05T00:13:24.294891Z  INFO platitude_gg: build tree \
                              tree=\"a\" tag=\"v0.0.0\" release=false harness=false commit=\"df976d24\"";
    const WINDOW_LOADED: &str = "2026-10-05T00:13:24.888380Z  INFO platitude_gg: window loaded";

    fn said(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| line.to_string()).collect()
    }

    fn still_up() -> Ending {
        Ending::StillUp {
            loaded_at: Duration::from_millis(1_500),
            stood_for: Duration::from_secs(3),
        }
    }

    fn out_of_time() -> Ending {
        Ending::OutOfTime(
            Wait::new(
                "the shipped build",
                Budget::whole(Duration::ZERO),
                Duration::ZERO,
            )
            .check("its window to load")
            .expect_err("no budget at all"),
        )
    }

    #[test]
    fn a_window_that_loaded_and_stood_passes_and_nothing_else_does() {
        verdict(&said(&[BUILD_TREE, WINDOW_LOADED]), &still_up()).expect("it stood");
        verdict(&said(&[BUILD_TREE]), &still_up()).expect_err("no line, no pass");
        verdict(&said(&[BUILD_TREE]), &out_of_time()).expect_err("never loaded");
    }

    #[test]
    fn an_exit_is_red_whether_or_not_the_window_had_loaded() {
        let left = Ending::LeftEarly {
            code: Some(1),
            after: Duration::from_secs(12),
        };
        verdict(&said(&[BUILD_TREE]), &left).expect_err("before it loaded");
        verdict(&said(&[BUILD_TREE, WINDOW_LOADED]), &left).expect_err("after it loaded");
    }

    #[test]
    fn qts_word_that_the_qml_would_not_load_comes_before_how_the_run_ended() {
        for refused in [
            "QQmlApplicationEngine failed to load component",
            "QQmlApplicationEngine failed to create component",
        ] {
            let lines = said(&[
                BUILD_TREE,
                refused,
                "qrc:/qt/qml/platitude/ui/NoSuchRoot.qml: No such file or directory",
                "2026-10-05T00:06:38.670499Z ERROR platitude_gg: the window's QML would not load \
                 url=qrc:/qt/qml/platitude/ui/NoSuchRoot.qml",
            ]);
            let left = Ending::LeftEarly {
                code: Some(1),
                after: Duration::from_millis(100),
            };
            let red = verdict(&lines, &left).expect_err("no window came");
            assert!(red.contains("could not load"), "{refused}: {red}");
        }
    }

    /// Its red names the line it never said, not its window's.
    #[test]
    fn a_build_that_never_got_going_is_not_red_for_its_window() {
        // A library the loader could not find (STATUS_DLL_NOT_FOUND): no
        // line at all, and the exit is all there is to say.
        let unstarted = Ending::LeftEarly {
            code: Some(-1_073_741_515),
            after: Duration::from_millis(100),
        };
        let never = verdict(&[], &unstarted).expect_err("it never started");
        assert!(never.contains(STARTED), "{never}");
        assert!(never.contains("-1073741515"), "{never}");

        let hung = verdict(&[], &out_of_time()).expect_err("it never started");
        assert!(hung.contains(STARTED), "{hung}");
    }
}
