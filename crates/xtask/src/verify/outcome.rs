//! What the run is judged on, how the judgement is made off its own
//! lines, and how it is said.

use std::path::PathBuf;

/// What the run is judged on. A refused write counts against it — a
/// picture of the state it never reached proves nothing — unless the verb
/// walks a refusal (`--allow-write-failure`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Outcome {
    pub(super) exit_ok: bool,
    pub(super) saved: bool,
    pub(super) timed_out: bool,
    /// Whether the app's own watchdog ended the run: a red, though the app
    /// quits cleanly and may already have saved one shot of a pair.
    pub(super) watchdog_expired: bool,
    pub(super) write_failures: usize,
    pub(super) allow_write_failure: bool,
    /// Whether the run said its write barrier's contract broke
    /// (`WriteContract.broke`): a red `--allow-write-failure` does not
    /// reach. That flag excuses git turning a write down; this is the run's
    /// own contract broken (what it waits on is no longer the write it
    /// pressed for), final in the app too (`repo_tab::write_watch`).
    pub(super) contract_broken: bool,
    /// Whether the app was refused the settings it was handed, for a verb
    /// that did not stage that itself ([`super::child`]). A run's config
    /// directory is its own, so this is two runs given one — a red whatever
    /// else the run said. Read off the run's lines once it has ended, like
    /// every other reading here: the line does not end the run, and an app
    /// standing at the "already running" gate goes on until it ends itself
    /// — at its watchdog, for a verb that waits on a repository.
    pub(super) store_refused: bool,
    /// What a verb whose failure the camera cannot see has to be caught
    /// saying (`super::verbs::must_say`).
    pub(super) must_say: Option<&'static str>,
    pub(super) said: bool,
    /// What the run's contract owed and did not deliver
    /// (`super::contract::breaches`): a claim never read or fallen, a
    /// picture the window moved under, a part the row promised and the
    /// picture lacks, a stage off its operation's chain. Empty for a run that
    /// kept it; a red whatever else the run said.
    pub(super) contract: Vec<String>,
    /// Whether the identity a held save wrote is in the run's gitconfig
    /// once the app has ended — the witness outside the app that the exit
    /// waited for the save (`quit-save-held`,
    /// `super::shim::held_save_landed`). `None` for every other verb.
    pub(super) held_save_landed: Option<bool>,
    /// Whether the git path a seeded settings file held is still there as
    /// written once the app has ended — the box writes back only a value
    /// that moved (`settings-git-path stored-missing`,
    /// `super::seed::stored_path_kept`). `None` for every other run.
    pub(super) stored_path_kept: Option<bool>,
    /// The loops Qt said (`super::loops`): one that nothing allows is a red
    /// whatever else the run said.
    pub(super) loops: Vec<super::loops::Met>,
    /// The faults nothing but a line of the run's shows (`super::nets`):
    /// a red whatever else the run said.
    pub(super) caught: Vec<super::nets::Caught>,
    /// What QML threw (`super::thrown`): a red whatever else the run said.
    /// None is allowed here — a throw stands only in a test that stands a
    /// part without what it reads, and the app has all of it.
    pub(super) thrown: Vec<super::thrown::Met>,
}

impl Outcome {
    pub(super) fn passed(&self) -> bool {
        self.exit_ok
            && self.saved
            && !self.timed_out
            && !self.watchdog_expired
            && !self.write_sank_it()
            && !self.contract_broken
            && !self.store_refused
            && (self.must_say.is_none() || self.said)
            && self.contract.is_empty()
            && self.held_save_landed.is_none_or(|landed| landed)
            && self.stored_path_kept.is_none_or(|kept| kept)
            && !self.looped()
            && self.caught.is_empty()
            && self.thrown.is_empty()
    }

    /// Whether QML said a loop nothing allows.
    pub(super) fn looped(&self) -> bool {
        self.loops.iter().any(|met| met.allowed.is_none())
    }

    /// Whether the failing writes are what the verdict turns on — the one
    /// reason worth a line of its own, since the run looks well otherwise.
    pub(super) fn write_sank_it(&self) -> bool {
        self.write_failures > 0 && !self.allow_write_failure
    }
}

/// What the verdict puts in front of each line the run said, so a reader of
/// the verdict (`super::shot_check`) tells the run's lines from its own.
pub(super) const ECHOED: &str = "  | ";

/// What core's warning of a refused write says (`session::write`), which a
/// run's refused writes are counted by. `records-check` walks a refusal and
/// reads the count back (`super::records_check`), so words that part from
/// core's are a red there: here they would pass every refusal by.
const REFUSED: &str = "write failed";

/// What the verdict's line says ahead of that count.
pub(super) const WRITE_FAILURES: &str = "write-failures ";

/// What the run's own lines make of it — and, for the runs that have one,
/// what the witness on disk says (`config` is the run's gitconfig,
/// `config_dir` its settings directory). `run` is the run's id, which its
/// structured lines carry; `declared` is what its registered row promises
/// to show, `None` for a run nobody could type again.
pub(super) fn judge(
    opts: &super::options::Options,
    ran: &super::child::Ran,
    config: &std::path::Path,
    config_dir: &std::path::Path,
    run: &str,
    declared: Option<&std::collections::BTreeSet<String>>,
) -> Outcome {
    let (status, err_lines, out_lines, timed_out) =
        (&ran.status, &ran.err_lines, &ran.out_lines, ran.timed_out);

    // Held against the fixture as built: a run that named no preset
    // stands on the default, and a row keyed on it judges that run.
    let presets = super::repos::presets_as_built(opts);
    let must_say = super::verbs::must_say(&opts.verb, &opts.arg, &presets);
    let every_line: Vec<String> = err_lines.iter().chain(out_lines.iter()).cloned().collect();
    let said = super::contract::read(&every_line, run);
    Outcome {
        exit_ok: status.as_ref().is_some_and(|s| s.success()),
        // The contract's reading of the capture line, so a line quoting it saves nothing.
        saved: said.saved.contains("app"),
        timed_out,
        watchdog_expired: err_lines
            .iter()
            .chain(out_lines.iter())
            .any(|l| l.contains("auto-act watchdog expired")),
        write_failures: err_lines.iter().filter(|l| l.contains(REFUSED)).count(),
        allow_write_failure: opts.allow_write_failure,
        contract_broken: err_lines
            .iter()
            .chain(out_lines.iter())
            .any(|l| l.contains("write_contract ")),
        // A `tracing` line (the app's `claim_store`), so UTF-8 on both
        // sides; only Qt's own lines come in a Windows code page (verify-ui skill).
        store_refused: !super::child::stages_a_held_store(&opts.verb)
            && err_lines
                .iter()
                .chain(out_lines.iter())
                .any(|l| l.contains("another platitude-gg is using these settings")),
        must_say,
        said: must_say.is_none_or(|wanted| said.satisfies(wanted)),
        contract: super::contract::breaches(
            &said,
            super::verbs::claims_for(&opts.verb, &opts.arg, &presets),
            declared,
        ),
        held_save_landed: super::shim::held_save_landed(&opts.verb, config),
        stored_path_kept: super::seed::stored_path_kept(&opts.verb, &opts.arg, config_dir),
        loops: super::loops::met(every_line.iter().map(String::as_str)),
        caught: super::nets::caught(every_line.iter().map(String::as_str)),
        thrown: super::thrown::met(every_line.iter().map(|line| (line.as_str(), None))),
    }
}

/// Which of the two reds this is: the one no ceiling ended. The app's
/// watchdog is a QML `Timer` (`auto/AutoShotDriver.qml`), so a run it
/// ended had its event loop turning when it fired — which says nothing
/// about earlier stalls. Exclusive with the ceiling's reading
/// (`super::wedge`), whose account is the fuller one and already carries
/// the machine's load.
pub(super) fn loop_was_turning(outcome: &Outcome, ran: &super::child::Ran) -> bool {
    outcome.watchdog_expired && !super::wedge::at_a_ceiling(ran)
}

/// The pictures the run left, named, and filed on the board whatever the
/// verdict — a failing run's picture is the one most worth looking at.
fn filed_shots(opts: &super::options::Options, shot_dir: &std::path::Path) -> Vec<PathBuf> {
    let mut shots: Vec<PathBuf> = std::fs::read_dir(shot_dir)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "png"))
                .collect()
        })
        .unwrap_or_default();
    shots.sort();
    for shot in &shots {
        println!("shot: {}", shot.display());
    }
    if !shots.is_empty() && !opts.no_board {
        let label = if opts.label.is_empty() {
            format!("{} {}", opts.verb, opts.arg).trim().to_string()
        } else {
            opts.label.clone()
        };
        match crate::shots::record(&label, &opts.verb, &shots, &crate::shots::Beside::Unsaid) {
            Ok(page) => println!("board: {}", crate::shots::shown(&page)),
            // A board that could not be updated leaves the verdict alone.
            Err(message) => println!("board: not updated ({message})"),
        }
    }
    shots
}

/// Prints what the run said, files its pictures, and gives the verdict.
pub(super) fn announce(
    opts: &super::options::Options,
    shot_dir: &std::path::Path,
    ran: &super::child::Ran,
    outcome: &Outcome,
) -> Result<(), String> {
    let passed = outcome.passed();
    let (status, err_lines, out_lines, timed_out, elapsed) = (
        &ran.status,
        &ran.err_lines,
        &ran.out_lines,
        ran.timed_out,
        ran.elapsed,
    );

    for line in err_lines.iter().chain(out_lines.iter()) {
        println!("{ECHOED}{line}");
    }
    let shots = filed_shots(opts, shot_dir);

    println!(
        "{}: {} in {:.1}s (exit {}, screenshot saved={}, {WRITE_FAILURES}{}{})",
        if passed { "PASS" } else { "FAIL" },
        opts.verb,
        elapsed.as_secs_f32(),
        status.map_or_else(
            || "?".into(),
            |s| s.code().map_or("signal".into(), |c| c.to_string())
        ),
        outcome.saved,
        outcome.write_failures,
        // Two different ends, and the words `wedge-check` reads them by
        // (`super::faults`).
        match (&ran.held_at, timed_out) {
            (Some(station), _) => format!(", HELD AT {station}"),
            (None, true) => ", TIMED OUT".to_string(),
            (None, false) => String::new(),
        },
    );
    say_how_it_ended(shot_dir, ran, &shots);
    if let Some(wanted) = outcome.must_say
        && !outcome.said
    {
        println!(
            "  the run never said `{wanted}` — and this verb's picture reads the same \
             whether it should have or not."
        );
    }
    say_the_witnesses_on_disk(outcome);
    if outcome.watchdog_expired {
        say_the_watchdog(shot_dir, ran, outcome);
    }
    if outcome.write_sank_it() {
        println!(
            "  git refused the write this verb asked for — the shot is of the state it \
             never reached. If the refusal is what the verb shows, say so with \
             --allow-write-failure."
        );
    }
    for breach in &outcome.contract {
        println!("  contract: {breach}");
    }
    if !outcome.contract.is_empty() {
        println!(
            "  the run's contract was not kept (反映前テストの機械化 §検証時点): what it completed on, what \
             its row promises and what its pictures show have to be one state, said under this \
             run's id — a red whatever else the run said."
        );
    }
    if outcome.contract_broken {
        println!(
            "  the harness broke its own write barrier's contract — the `write_contract` line \
             above says which press and what it was armed over. The run ended there, and its \
             picture is of whatever page it had got to; a red whatever the flags say, because \
             the run stopped being about the write it was pressed for."
        );
    }
    if outcome.store_refused {
        println!(
            "  the settings this run was handed were already held, so the window it \
             opened is the one that says so. Nothing else knows that directory, so \
             two runs were given one: on the container side, the host directory \
             mounted at /out."
        );
    }
    for met in &outcome.loops {
        println!("  loop: {met}");
    }
    if outcome.looped() {
        println!("  {}", super::loops::MEANING);
    }
    for caught in &outcome.caught {
        println!("{caught}");
    }
    for met in &outcome.thrown {
        println!("  threw: {met}\n    first said: {}", met.first);
    }
    if !outcome.thrown.is_empty() {
        println!("  {}", super::thrown::MEANING);
    }
    if passed {
        Ok(())
    } else {
        Err(format!("verify-ui {} failed", opts.verb))
    }
}

/// What the end of the run says beside its verdict line: a stream left
/// open past the app's end, and why the parent gave up on the run or the
/// account of the ceiling that ended it.
fn say_how_it_ended(shot_dir: &std::path::Path, ran: &super::child::Ran, shots: &[PathBuf]) {
    // Said, not judged: the run is read off what was read.
    if let Some(open) = &ran.left_open {
        println!("  note: {open}");
    }
    // A run the parent stopped waiting on says why itself, and the
    // ceiling's diagnostics are about a run whose reason is unknown.
    if let Some(why) = super::wedge::gave_up_early(ran) {
        println!("  {why}");
    }
    // A run ended by a ceiling says nothing for itself: the account is
    // the whole of what the next occurrence is read from (`super::wedge`).
    else if super::wedge::at_a_ceiling(ran) {
        for line in super::wedge::account(shot_dir, ran, shots) {
            println!("{line}");
        }
    }
}

/// What the files a run left say, for the runs that have such a witness.
/// Said either way, so a reader knows what the pass read.
fn say_the_witnesses_on_disk(outcome: &Outcome) {
    match outcome.held_save_landed {
        Some(true) => println!(
            "  witness on disk: the identity the held save wrote is in the run's gitconfig \
             — the exit waited for the save"
        ),
        Some(false) => println!(
            "  witness on disk: the identity the held save wrote is NOT in the run's gitconfig \
             — the process ended without waiting for the save, or the save did not land"
        ),
        None => {}
    }
    match outcome.stored_path_kept {
        Some(true) => println!(
            "  witness on disk: the git path the run's settings file was seeded with is there \
             as written — the box wrote back nothing it only respelled"
        ),
        Some(false) => println!(
            "  witness on disk: the git path the run's settings file was seeded with is NOT \
             there as written — the box wrote back its own spelling of a value that never moved"
        ),
        None => {}
    }
}

/// What a run the app's own watchdog ended is read by.
fn say_the_watchdog(shot_dir: &std::path::Path, ran: &super::child::Ran, outcome: &Outcome) {
    println!(
        "  the app's own watchdog ended this run — the act, screenshot, and the window's walk \
         did not all finish; a run stalled between grabs can still leave app.png behind."
    );
    if loop_was_turning(outcome, ran) {
        println!(
            "  the loop answered its watchdog — this does not rule out earlier stalls. {}",
            super::wedge::lanes_line()
        );
        // The trail includes the teardown after the watchdog asked to
        // quit: reaching `exiting` does not say which completion was missing.
        for line in super::wedge::trail(shot_dir) {
            println!("{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Outcome, loop_was_turning};
    use crate::verify::tests::one_breach;

    /// A run that reached the end and took its picture.
    const WELL: Outcome = Outcome {
        exit_ok: true,
        saved: true,
        timed_out: false,
        watchdog_expired: false,
        write_failures: 0,
        allow_write_failure: false,
        contract_broken: false,
        store_refused: false,
        must_say: None,
        said: true,
        contract: Vec::new(),
        held_save_landed: None,
        stored_path_kept: None,
        loops: Vec::new(),
        caught: Vec::new(),
        thrown: Vec::new(),
    };

    /// A loop QML said is a red however well the run went otherwise, and
    /// one the table allows is said and judged by nothing.
    #[test]
    fn a_loop_qml_said_fails_the_run_unless_it_is_allowed() {
        let opts = super::super::options::parse(&["wip".to_string()]).expect("a line");
        let dir = crate::yard::Yard::new("verify-loop");
        let said = super::super::child::Ran {
            err_lines: vec![
                "qrc:/qt/qml/platitude/ui/NavSections.qml:162:5: QML NavList: Binding loop \
                 detected for property \"topMargin\":"
                    .to_string(),
                "qrc:/qt/qml/platitude/ui/NavSections.qml:178:9".to_string(),
            ],
            ..ran(false, Some(0))
        };
        let outcome = super::judge(&opts, &said, &dir, &dir, "r1", None);
        assert_eq!(outcome.loops.len(), 1, "{outcome:?}");
        let looped = Outcome {
            loops: outcome.loops,
            ..WELL
        };
        assert!(looped.looped() && !looped.passed());
        let mut allowed = looped.loops.clone();
        allowed[0].allowed = Some("a reason");
        let allowed = Outcome {
            loops: allowed,
            ..WELL
        };
        assert!(!allowed.looped() && allowed.passed());
    }

    /// A menu row with no part, a name a QML type takes from its base type
    /// and a record from QML that did not read are each said in one line
    /// and shown by nothing (`super::super::nets`): a red by itself.
    #[test]
    fn a_fault_said_in_one_line_alone_fails_the_run() {
        let opts = super::super::options::parse(&["wip".to_string()]).expect("a line");
        let dir = crate::yard::Yard::new("verify-nets");
        let judged = |line: &str| Outcome {
            saved: true,
            contract: Vec::new(),
            ..super::judge(
                &opts,
                &super::super::child::Ran {
                    err_lines: vec![line.to_string()],
                    ..ran(false, Some(0))
                },
                &dir,
                &dir,
                "r1",
                None,
            )
        };
        assert!(judged("INFO bench: nothing of the kind").passed());
        let mut passed = vec![
            "qrc:/qt/qml/platitude/ui/MenuLines.qml:128: MenuLines: a row with no part: pull",
            "qt.qml.invalidOverride: qrc:/qt/qml/platitude/ui/GitWaitDialog.qml:41:12: Duplicate \
             signal name: invalid override of property change signal or superclass signal",
            "2026-12-19T01:02:03.456789Z  WARN platitude_gg::encode::wire: a record handed back \
             from QML did not read record=\"platitude_core::menu::facts::TreeReading\"",
        ];
        passed.retain(|line| judged(line).passed());
        assert!(passed.is_empty(), "{passed:#?}");
    }

    /// What QML threw is a red however well the run went otherwise
    /// (`super::super::thrown`), the throw a test is allowed among them.
    #[test]
    fn a_throw_fails_the_run() {
        let opts = super::super::options::parse(&["wip".to_string()]).expect("a line");
        let dir = crate::yard::Yard::new("verify-thrown");
        let allowed = &super::super::thrown::ALLOWED[0];
        let said = super::super::child::Ran {
            err_lines: vec![
                "qrc:/qt/qml/platitude/ui/CodeChip.qml:12: TypeError: x".to_string(),
                format!(
                    "qrc:/qt/qml/platitude/ui/{}:1: {}",
                    allowed.file, allowed.said
                ),
            ],
            ..ran(false, Some(0))
        };
        let outcome = super::judge(&opts, &said, &dir, &dir, "r1", None);
        assert_eq!(outcome.thrown.len(), 2, "{outcome:?}");
        for met in outcome.thrown {
            assert!(
                !Outcome {
                    thrown: vec![met],
                    ..WELL
                }
                .passed()
            );
        }
    }

    /// The picture is of another state than the one the verb completed on
    /// (`Awaited.pictured`), or the claim its row requires was never read
    /// at the picture: a red whatever the must-say line said.
    #[test]
    fn a_claim_that_did_not_hold_or_was_never_read_at_the_picture_fails_the_run() {
        let broken = Outcome {
            contract: vec!["a breach".to_string()],
            ..WELL
        };
        assert!(!broken.passed());
        let opts = super::super::options::parse(&["card-latch".to_string()]).expect("a line");
        let said = |pictured: &str| -> Vec<String> {
            [
                "INFO bench: begin run=r1 owner=page op=card_latch gen=1",
                "INFO bench: stage run=r1 owner=page op=card_latch gen=1 from=start to=complete seq=1",
                "INFO bench: complete run=r1 verb=card-latch owner=page op=card_latch gen=1 stages=1",
                "INFO bench: pictures run=r1 wanted=app",
                "screenshot saved=true ink=0 path=x/app.png",
                "INFO bench: picture run=r1 artifact=app saved=true",
                pictured,
                "INFO bench: pictured run=r1 artifact=app name=window holds=true gained=none lost=none page=settled",
                "INFO bench: census run=r1 page=settled state=open keys=none unnamed=none",
                "INFO bench: census=Main,RepoPage",
            ]
            .iter()
            .map(|s| (*s).to_string())
            .collect()
        };
        let dir = crate::yard::Yard::new("verify-claim");
        let fell = super::super::child::Ran {
            err_lines: said("INFO bench: pictured run=r1 artifact=app name=card_latch holds=false"),
            ..ran(false, Some(0))
        };
        let outcome = super::judge(&opts, &fell, &dir, &dir, "r1", None);
        one_breach(&outcome.contract, &["card_latch"]);
        assert!(!outcome.passed(), "{outcome:?}");
        let unread = super::super::child::Ran {
            err_lines: said(
                "INFO bench: card_latch stage=back card=true menu=false latched=false tremor_card=false",
            ),
            ..ran(false, Some(0))
        };
        let outcome = super::judge(&opts, &unread, &dir, &dir, "r1", None);
        one_breach(&outcome.contract, &["card_latch"]);
        assert!(!outcome.passed(), "{outcome:?}");
        let held = super::super::child::Ran {
            err_lines: said("INFO bench: pictured run=r1 artifact=app name=card_latch holds=true"),
            ..ran(false, Some(0))
        };
        let outcome = super::judge(&opts, &held, &dir, &dir, "r1", None);
        assert!(outcome.contract.is_empty(), "{outcome:?}");
    }

    /// The app's picture is saved by the capture line itself, read at the
    /// line's start as the contract reads it: a line quoting it is not one.
    #[test]
    fn only_the_capture_line_itself_says_the_picture_was_saved() {
        let opts = super::super::options::parse(&["wip".to_string()]).expect("a line");
        let dir = crate::yard::Yard::new("verify-saved");
        let saved = |line: &str| {
            let said = super::super::child::Ran {
                err_lines: vec![line.to_string()],
                ..ran(false, Some(0))
            };
            super::judge(&opts, &said, &dir, &dir, "r1", None).saved
        };
        assert!(saved("screenshot saved=true ink=0 path=x/app.png"));
        assert!(saved("qml: screenshot saved=true ink=0 path=x/app.png"));
        assert!(!saved(
            "INFO bench: said run=r1 owner=page op=wip gen=1 stage=start: \
             screenshot saved=true ink=0 path=x/app.png"
        ));
        assert!(!saved("screenshot saved=false ink=0 path=x/app.png"));
    }

    #[test]
    fn a_broken_contract_fails_the_run_whatever_else_it_did() {
        let broken = Outcome {
            contract_broken: true,
            ..WELL
        };
        assert!(WELL.passed(), "the same run otherwise");
        assert!(!broken.passed());
        assert!(
            !Outcome {
                allow_write_failure: true,
                ..broken
            }
            .passed(),
            "and the flag for a refused write does not reach it"
        );
    }

    /// A run that printed every line and left the gitconfig without the
    /// identity ended before its save wrote — the failure the verb is for.
    #[test]
    fn the_held_saves_witness_on_disk_decides_where_it_exists() {
        let waited = Outcome {
            held_save_landed: Some(true),
            ..WELL
        };
        assert!(waited.passed());
        let left = Outcome {
            held_save_landed: Some(false),
            ..WELL
        };
        assert!(!left.passed());
        assert!(WELL.passed(), "and every other verb has no such witness");
    }

    /// A run whose every line held and whose settings file lost the seeded
    /// spelling wrote the screen's back — what the run is there to catch.
    #[test]
    fn the_stored_paths_witness_on_disk_decides_where_it_exists() {
        assert!(
            Outcome {
                stored_path_kept: Some(true),
                ..WELL
            }
            .passed()
        );
        assert!(
            !Outcome {
                stored_path_kept: Some(false),
                ..WELL
            }
            .passed()
        );
    }

    /// The refusal does not end the run: the app goes on to its watchdog,
    /// and the line is read off what the run said by then — a red of its
    /// own beside the watchdog's, which says only that the verb never
    /// finished.
    #[test]
    fn a_run_refused_its_own_settings_is_read_off_its_lines_once_it_ends() {
        let refused_then_ran_out = |verb: &str| {
            let opts = super::super::options::parse(&[verb.to_string()]).expect("a line");
            let dir = crate::yard::Yard::new("verify-store");
            let said = super::super::child::Ran {
                err_lines: vec![
                    "WARN platitude_app: another platitude-gg is using these settings store=x"
                        .to_string(),
                    format!("qml: auto-act watchdog expired verb={verb}"),
                ],
                ..ran(false, Some(0))
            };
            super::judge(&opts, &said, &dir, &dir, "r1", None)
        };
        let refused = refused_then_ran_out("wip");
        assert!(
            refused.store_refused && refused.watchdog_expired && !refused.passed(),
            "{refused:?}"
        );
        assert!(
            !Outcome {
                store_refused: true,
                ..WELL
            }
            .passed(),
            "and a red by itself, however well the rest of the run went"
        );
        assert!(
            !refused_then_ran_out("solo").store_refused,
            "a verb that holds the settings itself is refused them on purpose"
        );
    }

    #[test]
    fn a_verb_the_harness_stages_has_to_be_caught_saying_so() {
        let quiet = Outcome {
            must_say: Some("solo blocked=true"),
            said: false,
            ..WELL
        };
        assert!(!quiet.passed());
        assert!(
            !quiet.write_sank_it(),
            "nothing was refused; the staging did not take"
        );
        assert!(
            Outcome {
                said: true,
                ..quiet
            }
            .passed()
        );
    }

    #[test]
    fn a_refused_write_sinks_the_run_however_good_the_picture() {
        assert!(WELL.passed());
        let refused = Outcome {
            write_failures: 1,
            ..WELL
        };
        assert!(!refused.passed());
        assert!(refused.write_sank_it());
    }

    #[test]
    fn a_verb_that_walks_a_refusal_says_so_and_passes() {
        let expected = Outcome {
            write_failures: 3,
            allow_write_failure: true,
            ..WELL
        };
        assert!(expected.passed());
        assert!(!expected.write_sank_it());
    }

    #[test]
    fn a_run_that_reached_its_ceiling_fails_with_a_picture_in_hand() {
        let wedged = Outcome {
            watchdog_expired: true,
            ..WELL
        };
        assert!(!wedged.passed());
        assert!(!wedged.write_sank_it());
    }

    /// A run that said nothing and ended however this one says.
    fn ran(timed_out: bool, code: Option<i32>) -> super::super::child::Ran {
        super::super::child::Ran {
            out_lines: Vec::new(),
            err_lines: Vec::new(),
            out_at: Vec::new(),
            err_at: Vec::new(),
            status: code.map(exit_status),
            timed_out,
            held_at: None,
            elapsed: Duration::from_secs(602),
            quiet_for: None,
            reaped: None,
            looked: Vec::new(),
            gave_up: None,
            left_open: None,
        }
    }

    #[cfg(windows)]
    fn exit_status(code: i32) -> std::process::ExitStatus {
        use std::os::windows::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(code.unsigned_abs())
    }

    #[cfg(unix)]
    fn exit_status(code: i32) -> std::process::ExitStatus {
        use std::os::unix::process::ExitStatusExt;
        std::process::ExitStatus::from_raw(code << 8)
    }

    /// The load is said under exactly one of the two reds: how full the
    /// machine was tells a verb that is wrong from one that was starved.
    #[test]
    fn a_watchdog_red_is_told_from_a_process_that_stopped_answering() {
        let wedged = Outcome {
            watchdog_expired: true,
            ..WELL
        };
        assert!(loop_was_turning(&wedged, &ran(false, Some(0))));
        // Both ceilings are the other reading, which says the load itself.
        assert!(!loop_was_turning(&wedged, &ran(true, None)));
        assert!(!loop_was_turning(&wedged, &ran(false, Some(97))));
        // And none without the watchdog.
        assert!(!loop_was_turning(&WELL, &ran(false, Some(0))));
        assert!(!loop_was_turning(
            &Outcome {
                write_failures: 1,
                ..WELL
            },
            &ran(false, Some(0))
        ));
    }

    /// The verdict is the judgment's alone: what the run met beside its
    /// registered row is said, never judged (`super::observed`).
    #[test]
    fn a_run_judged_well_passes_on_the_judgment_alone() {
        let opts = super::super::options::parse(&["wip".to_string(), "--no-board".to_string()])
            .expect("a line");
        let shot_dir =
            super::super::ownership::claim_dir(&crate::temp::root().join("pgg-verify"), "shots")
                .expect("a shot dir of this test's own");
        let well = super::announce(&opts, &shot_dir, &ran(false, Some(0)), &WELL);
        let _ = std::fs::remove_dir_all(&shot_dir);
        assert!(well.is_ok(), "{well:?}");
    }

    #[test]
    fn the_other_ways_to_fail_are_not_blamed_on_the_write() {
        for broken in [
            Outcome {
                exit_ok: false,
                ..WELL
            },
            Outcome {
                saved: false,
                ..WELL
            },
            Outcome {
                timed_out: true,
                ..WELL
            },
            Outcome {
                watchdog_expired: true,
                ..WELL
            },
        ] {
            assert!(!broken.passed(), "{broken:?}");
            assert!(!broken.write_sank_it(), "{broken:?}");
        }
    }
}
