//! The container a line brings up for itself (`super::launch::carried`), as the
//! gate whose step the line is reaches it.
//!
//! **Ending a launcher ends nothing in its container**: the engine keeps
//! it, on this machine's cores and this checkout's build lock, until its
//! command is over. So a container brought up under a step's mark carries
//! it as a label, and whoever ends the step's launcher ends what carries
//! the mark ([`stop`]).
//!
//! A label and not a name: a line may bring up one container after
//! another (`super::bare`), and what is asked for by a label is also what
//! was never started. One brought up with no mark is nobody's to end here.

use std::path::Path;
use std::process::Command;

use super::answers;
use super::container::{STOP_CEILING, removed};
use super::engine;
use super::runner::spelled;
use crate::subprocess::{Answer, bounded_both_streams};

/// The label that says which step brought a container up: the step's mark.
const STEP_LABEL: &str = "pgg.step";

/// Puts `mark` on the `run` that brings a container up.
pub(super) fn labelled(run: &mut Command, mark: &str) {
    run.arg("--label").arg(format!("{STEP_LABEL}={mark}"));
}

/// Ends every container brought up under `mark`, keeping what stood in
/// each ([`STANDING`]).
///
/// `Ok` is none of them left, `Err` the same line for one that would not
/// go or an engine that would not say.
pub(crate) fn stop(mark: &str, logs: &Path) -> Result<String, String> {
    spelled(mark).map_err(|_| format!("{mark:?} is not a mark this addresses"))?;
    let mut list = engine::command();
    list.args([
        "ps",
        "--all",
        "--filter",
        &format!("label={STEP_LABEL}={mark}"),
        "--format",
        "json",
    ]);
    let said = answers::file(logs, answers::STOP, &format!("{mark}.list"));
    let listed = engine::listed(list, engine::Asked::Behind, &said)
        .map_err(|why| format!("whether one is still running is not known: {why}"))?;
    all(carrying(&listed, mark)
        .iter()
        .map(|name| end(name, mark, logs)))
}

/// The containers a `--format json` listing holds under `mark`, by name.
/// The label is read off each row: what is done to them cannot rest on an
/// engine having read the filter.
fn carrying(listed: &str, mark: &str) -> Vec<String> {
    listed
        .lines()
        .filter(|row| {
            engine::field(row, "Labels")
                .and_then(|labels| engine::label(&labels, STEP_LABEL))
                .is_some_and(|carried| carried == mark)
        })
        .filter_map(|row| engine::field(row, "Names"))
        .collect()
}

/// What became of them, as one line: an `Err` if one of them is.
fn all(ended: impl Iterator<Item = Result<String, String>>) -> Result<String, String> {
    let ended: Vec<_> = ended.collect();
    if ended.is_empty() {
        return Ok("none was left running".to_string());
    }
    let left = ended.iter().any(Result::is_err);
    let line = ended
        .into_iter()
        .map(|one| one.unwrap_or_else(|line| line))
        .collect::<Vec<_>>()
        .join("; ");
    if left { Err(line) } else { Ok(line) }
}

/// Removes the container `name` with what runs in it, having kept what
/// that was. A look that does not come back keeps nothing from going.
fn end(name: &str, mark: &str, logs: &Path) -> Result<String, String> {
    let said = answers::file(logs, answers::STOP, &format!("{mark}-{name}"));
    let mut look = engine::command();
    look.args(["exec", name, "sh", "-c", STANDING, "pgg-stop"]);
    let stood = stood(
        bounded_both_streams(
            "what stands in the step's container",
            look,
            STOP_CEILING,
            &said,
        ),
        &said,
    );
    removed(name, logs, "it ends with its command")
        .map(|line| format!("{stood}, {line}"))
        .map_err(|line| format!("{stood}, {line}"))
}

/// [`STANDING`]'s answer as the failure line says it: how many stood, and
/// the file that names them.
fn stood(answer: Answer, said: &Path) -> String {
    let count = match answer {
        Answer::Ended { status, stdout } if status.success() => stdout
            .lines()
            .last()
            .unwrap_or("the look in it said nothing")
            .to_string(),
        Answer::Ended { status, .. } => format!("the look in it exited {:?}", status.code()),
        Answer::OutOfTime { after, .. } => format!(
            "the look in it did not come back within {:.0}s",
            after.as_secs_f32()
        ),
        Answer::Unstarted(why) => why,
    };
    format!("{count} (its account: {})", said.display())
}

/// What is run in a container about to be ended: each process in it but
/// this shell, by name and by the start of its command line — two
/// compilers differ by the crate they were started for — and how many
/// there were. `printf`, where `echo` would read the backslashes of a
/// command line.
const STANDING: &str = "n=0\n\
     for p in /proc/[0-9]*; do\n\
     \x20 pid=${p#/proc/}\n\
     \x20 [ \"$pid\" = \"$$\" ] && continue\n\
     \x20 name=$(cat \"$p/comm\" 2>/dev/null) || continue\n\
     \x20 line=$(tr '\\0\\n' '  ' 2>/dev/null < \"$p/cmdline\" | cut -c1-200)\n\
     \x20 n=$((n + 1))\n\
     \x20 printf 'pgg-stop found %s (%s) %s\\n' \"$pid\" \"$name\" \"$line\"\n\
     done\n\
     echo \"pgg-stop: $n process(es) stood in it\"\n";

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{STEP_LABEL, all, carrying, stood, stop};
    use crate::subprocess::Answer;
    use crate::yard::Yard;

    /// A row of the engine's listing, its labels as an engine writes them:
    /// beside others, and beside one holding commas of its own.
    fn row(name: &str, labels: &str) -> String {
        format!("{{\"Names\":\"{name}\",\"Labels\":\"{labels}\",\"Status\":\"Up 20 minutes\"}}\n")
    }

    /// What is ended is removed whole, so a container of another step, of
    /// the gate's own or of nobody's is never among them — also where the
    /// engine lists more than it was asked for.
    #[test]
    fn only_a_container_under_the_mark_is_ended() {
        let mark = "1758-40-linux-03";
        let listed = [
            row(
                "quiet_hopper",
                &format!("a=1,{STEP_LABEL}={mark},wslc={{x,y}}"),
            ),
            row("busy_noether", &format!("{STEP_LABEL}={mark}1")),
            row("pgg-linux-gate-c-1758-40", "pgg.tree=c,pgg.gate=40"),
            row("somebody-elses", ""),
        ]
        .concat();
        assert_eq!(carrying(&listed, mark), ["quiet_hopper"]);
        assert!(carrying("", mark).is_empty());
    }

    /// Refused ahead of the engine: every question to it leaves its answer
    /// in `logs`.
    #[test]
    fn a_stop_is_addressed_to_a_mark_and_nothing_else() {
        let logs = Yard::new("own-stop");
        for mark in ["", "a b", "m --filter label=x", "$(id)"] {
            assert!(stop(mark, &logs).is_err(), "{mark:?}");
            let asked = std::fs::read_dir(&*logs).expect("the logs").count();
            assert_eq!(asked, 0, "{mark:?} reached the engine");
        }
    }

    /// One container that would not go is a stop that left something.
    #[test]
    fn a_stop_is_green_only_with_nothing_left() {
        let went = || Ok("a removed".to_string());
        let stayed = || Err("b was not removed".to_string());
        assert!(all(std::iter::empty()).is_ok());
        assert!(all([went(), went()].into_iter()).is_ok());
        let line = all([went(), stayed()].into_iter()).expect_err("one stayed");
        assert!(
            line.contains("a removed") && line.contains("b was"),
            "{line}"
        );
    }

    /// Whatever became of the look, the line names its account.
    #[test]
    fn a_look_that_did_not_come_back_is_said_as_one() {
        let said = Path::new("linux-stop-m-quiet_hopper.txt");
        for answer in [
            Answer::OutOfTime {
                pid: 1,
                after: std::time::Duration::from_secs(30),
                ended: Ok(()),
            },
            Answer::Unstarted("no engine here".to_string()),
        ] {
            let line = stood(answer, said);
            assert!(!line.contains("process(es)"), "{line}");
            assert!(line.contains("quiet_hopper.txt"), "{line}");
        }
    }

    /// Linux only, where `/proc` is what it reads; the container runs this
    /// crate's tests every gate.
    #[test]
    #[cfg(target_os = "linux")]
    fn what_stands_is_listed_with_its_command_line() {
        use std::process::{Command, Stdio};
        let mut sleeper = Command::new("sleep")
            .arg("300")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("a sleeper");
        let found = format!("pgg-stop found {} (sleep) sleep 300", sleeper.id());
        // `spawn` returns ahead of the child showing the program it became.
        let said = crate::wait::until(
            "the sleeper in the listing",
            || {
                let ran = Command::new("sh")
                    .args(["-c", super::STANDING, "pgg-stop"])
                    .output()
                    .expect("sh");
                String::from_utf8_lossy(&ran.stdout).into_owned()
            },
            |said| said.contains(&found),
        );
        let _ = sleeper.kill();
        let _ = sleeper.wait();
        let counted = said
            .lines()
            .filter(|line| line.starts_with("pgg-stop found "))
            .count();
        assert!(
            said.trim_end()
                .ends_with(&format!("pgg-stop: {counted} process(es) stood in it")),
            "{said}"
        );
    }
}
