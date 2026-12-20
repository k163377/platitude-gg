//! The tables asked: what a run has to say, and which of their rows no
//! run reaches.

use super::claims::claims_for;
use super::row::{Typed, Verb};
use super::{
    diff, fetch, find, github, graph, graph_walk, identity, nav, panes, recover, remote, sequencer,
    stash, switch, window,
};
use crate::verify::options;

/// Every table, asked in no particular order — `no_verb_is_claimed_twice`
/// is what makes the order not matter.
const TABLES: &[&[Verb]] = &[
    diff::TABLE,
    fetch::TABLE,
    find::TABLE,
    github::TABLE,
    graph::TABLE,
    graph_walk::TABLE,
    identity::TABLE,
    nav::TABLE,
    panes::TABLE,
    recover::TABLE,
    remote::TABLE,
    sequencer::TABLE,
    stash::TABLE,
    switch::TABLE,
    window::TABLE,
];

/// What `run`'s verb has to say for its picture to be worth anything, or
/// `None` when the picture is the whole of it.
pub(in crate::verify) fn must_say(run: &Typed) -> Option<&'static str> {
    let found = TABLES
        .iter()
        .copied()
        .flatten()
        .find(|v| v.name == run.verb)?;
    Some(
        found
            .when
            .iter()
            .find(|(when, _)| when.answers(run))
            .map_or(found.plain, |(_, line)| *line),
    )
}

/// What a registered line's run is judged on besides its pictures, as
/// text for the gate's cache key (`gate::plan::Step::contract`): the
/// must-say row and the claims its verb owes. A line that cannot be parsed
/// is its own error text — a key of its own, run again until it reads.
pub(crate) fn judgment_of(line: &str) -> String {
    let words: Vec<String> = line.split_whitespace().map(str::to_string).collect();
    match options::parse(&words) {
        Ok(opts) => {
            let run = Typed::of(&opts);
            format!(
                "must_say={}\nclaims={}",
                must_say(&run).unwrap_or("-"),
                claims_for(&run).join(" ")
            )
        }
        Err(why) => format!("unreadable: {why}"),
    }
}

/// The rows no line in `lines` reaches, each as `<verb>: <what the row is
/// for>` — a row a rename on the QML side left behind, or a state no
/// registered line puts the app in, which its runs would then pass on the
/// picture alone. The plain row of a verb is reached by any line of it.
pub(crate) fn unreached_rows(lines: &[Typed]) -> Vec<String> {
    let mut out = Vec::new();
    for verb in TABLES.iter().copied().flatten() {
        let of_verb: Vec<&Typed> = lines.iter().filter(|line| line.verb == verb.name).collect();
        if of_verb.is_empty() {
            out.push(format!(
                "{}: the table's rows (no line of the verb)",
                verb.name
            ));
            continue;
        }
        for (when, _) in verb.when {
            if !of_verb.iter().any(|line| when.names(line)) {
                out.push(format!("{}: the row for {}", verb.name, when.describe()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{TABLES, Typed};

    fn every_verb() -> impl Iterator<Item = &'static super::Verb> {
        TABLES.iter().copied().flatten()
    }

    #[test]
    fn no_verb_is_claimed_twice() {
        let mut seen: Vec<&str> = Vec::new();
        for verb in every_verb() {
            assert!(
                !seen.contains(&verb.name),
                "`{}` is on two tables — one of the two rows is never read",
                verb.name
            );
            seen.push(verb.name);
        }
    }

    /// A row begins and ends on a word, and `*` is its end alone: one that
    /// opens or closes on a blank asks for two in a row, which no report
    /// says.
    #[test]
    fn every_row_begins_and_ends_on_a_word() {
        for verb in every_verb() {
            for row in verb.when.iter().map(|(_, row)| *row).chain([verb.plain]) {
                let words = row
                    .strip_suffix(crate::verify::contract::GOES_ON)
                    .unwrap_or(row);
                assert!(
                    !words.is_empty()
                        && !words.contains(crate::verify::contract::GOES_ON)
                        && !words.starts_with(char::is_whitespace)
                        && !row.ends_with(char::is_whitespace),
                    "{}: {row:?}",
                    verb.name
                );
            }
        }
    }

    /// A rename on the QML side leaves a row nothing reaches: `must_say`
    /// goes quiet and the run is judged on the picture alone (see
    /// `Verb`). Only this direction
    /// can be asked — most verbs are judged on their picture and have no
    /// row.
    #[test]
    fn every_verb_is_one_the_drivers_dispatch() {
        // Every file of the harness module is a driver, so no name filter
        // (.claude/rules/app-ui.md「QML モジュール」).
        let auto = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/platitude-app/src/auto");
        let mut drivers = String::new();
        let mut found = 0;
        for entry in std::fs::read_dir(&auto).unwrap_or_else(|e| panic!("{}: {e}", auto.display()))
        {
            let entry = entry.unwrap_or_else(|e| panic!("{}: {e}", auto.display()));
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".qml") {
                continue;
            }
            drivers.push_str(
                &std::fs::read_to_string(entry.path()).unwrap_or_else(|e| panic!("{name}: {e}")),
            );
            found += 1;
        }
        assert!(
            found > 2,
            "found {found} harness file(s) under {} — the search stopped matching, and a test that \
             reads nothing passes every row",
            auto.display()
        );
        for verb in every_verb() {
            assert!(
                drivers.contains(&format!("\"{}\"", verb.name)),
                "no driver spells `{}` — the row is unreachable and its runs pass on the picture",
                verb.name
            );
        }
    }

    fn presets(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_string()).collect()
    }

    fn must_say(verb: &str, arg: &str, presets: &[String]) -> Option<&'static str> {
        super::must_say(&Typed {
            verb: verb.to_string(),
            arg: arg.to_string(),
            presets: presets.to_vec(),
            system_title_bar: false,
        })
    }

    #[test]
    fn the_narrow_row_answers_before_the_plain_one() {
        assert_eq!(
            must_say("remote-menu", "origin:marked", &[]),
            Some("remote_menu open=true rows=4 greyed=1")
        );
        assert_eq!(
            must_say("remote-menu", "anything else", &[]),
            Some("remote_menu open=true rows=4 greyed=0")
        );
        assert_eq!(
            must_say("remote-menu", "", &[]),
            must_say("remote-menu", "anything else", &[])
        );
    }

    /// A Windows row answers on Windows alone, and the same argument's next
    /// row answers everywhere else.
    #[test]
    fn a_windows_row_answers_only_on_windows() {
        let said = must_say("worktree-rename-box", "detached=CON", &[]);
        let row = |os: &str| {
            format!(
                "worktree_rename_box where=nav open=true kind=worktreeFolder \
                 placeholder=Worktree name text=CON refused={} tip={} mark= noticed= why={}",
                os == "windows",
                os == "windows",
                if os == "windows" {
                    "Not a folder name on Windows — CON is kept for a device"
                } else {
                    ""
                }
            )
        };
        let here = if cfg!(windows) { "windows" } else { "posix" };
        assert_eq!(said.map(str::to_string), Some(row(here)));
    }

    #[test]
    fn a_row_may_answer_to_the_preset_rather_than_the_argument() {
        assert_eq!(
            must_say("corner", "1", &presets(&["basic"])),
            Some("git_corner pane=details shown=true")
        );
        assert_eq!(
            must_say("corner", "1", &presets(&["long"])),
            Some("git_corner pane=details shown=false room=0")
        );
        assert_ne!(
            must_say("corner", "1", &presets(&["basic"])),
            must_say("corner", "1", &presets(&["long"])),
            "the pair is two states or it is one run twice"
        );
        // The argument outranks the preset where the pane decides alone:
        // the working tree's foot is the commit button's.
        for preset in [&["basic"][..], &["long"][..]] {
            assert_eq!(
                must_say("corner", "wip", &presets(preset)),
                Some("git_corner pane=wip shown=false room=0")
            );
        }
    }

    /// The option beside the verb picks the row, the argument and the presets
    /// the same.
    #[test]
    fn a_row_may_answer_to_the_title_bar_the_system_draws() {
        let said = |system_title_bar| {
            super::must_say(&Typed {
                verb: "band".to_string(),
                arg: String::new(),
                presets: presets(&["basic"]),
                system_title_bar,
            })
        };
        assert_eq!(
            said(true),
            Some("band merged=false systemTitleBar=true grabRun=0 seamRun=0 buttonsX=0")
        );
        assert_ne!(said(true), said(false));
    }

    #[test]
    fn a_verb_no_table_claims_says_nothing() {
        assert_eq!(must_say("no-such-verb", "", &[]), None);
    }
}
