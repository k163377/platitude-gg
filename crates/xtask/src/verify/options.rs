//! The command line `verify-ui` takes.

use std::path::PathBuf;

/// The run's ceiling, and the height every other one here is set from:
/// the app's own watchdog is handed this (`_PGG_AUTO_WATCHDOG_MS`), the
/// deadline thread looks past it, and the parent reaps behind them both
/// (`super::child`).
///
/// A backstop for detecting failure (.claude/rules/core.md
/// §非同期・並行テスト), high enough that load cannot reach it, as core's
/// `tests/it/support/wait::OVERALL_BUDGET` is: a 120 s ceiling breaks
/// under load — a verb that passes alone runs past it while another
/// session's gate shares the machine. Held under core's all the same,
/// because a red here is paid in wall clock, and an all-red `--keep-going`
/// run stacks one ceiling per verb (`gate::sides::verbs` runs one alone
/// until a green comes back). What a person pays is one ceiling, to the
/// first red (the gate prints each red as its verb ends); a green run pays
/// nothing (the `Timer` never fires). The overrun's mechanism is
/// unreproduced, so the height is not set as a multiple of the stretch
/// measured: that would set it against a mechanism nobody measured.
///
/// Rejected: firing a watchdog red again and calling it red only when
/// both are — a red from the clock thinned by the clock, against waiting
/// by cause. How the two reds read is `super::outcome::loop_was_turning`.
/// Lower it with `--watchdog-ms` only to diagnose the wait itself.
pub(crate) const WATCHDOG_MS: u64 = 600_000;

pub(super) struct Options {
    pub(super) verb: String,
    pub(super) arg: String,
    /// Repositories to open, in tab order. Both flags repeat: a gesture on
    /// the tab strip needs a second tab.
    pub(super) repo: Vec<PathBuf>,
    pub(super) preset: Vec<String>,
    pub(super) build: bool,
    pub(super) select: bool,
    /// Ask for the window shape of the two platforms that cannot fold the
    /// band into the title bar (`_PGG_SYSTEM_TITLE_BAR`), to photograph it
    /// from a machine that merges. A flag because `app_env` clears the
    /// parent shell's `_PGG_*`, so the variable alone never reaches the app.
    pub(super) system_title_bar: bool,
    /// Diagnostic ceiling for a run whose causal completion never arrives
    /// ([`WATCHDOG_MS`]).
    pub(super) watchdog_ms: u64,
    /// Variables set on the app alone, not on this runner's own git
    /// (`--app-env KEY=VALUE`): what makes git answer the app one way for
    /// a verb — `GIT_TEST_ASSUME_DIFFERENT_OWNER=1` for the untrusted
    /// folder's screen, which the runner's reads of the same folder must
    /// not see.
    pub(super) app_env: Vec<(String, String)>,
    /// Hold the app at the station this names, for good (`_PGG_FAULT_HANG`;
    /// the words are `harness::deadline`'s). A run that always fails, for
    /// `super::faults`.
    pub(super) fault_hang: String,
    /// Start the app with no deadline thread (`_PGG_FAULT_NO_DEADLINE`), so
    /// it leaves no report of its own — the shape a wedge past `exiting`
    /// has anyway.
    pub(super) fault_no_deadline: bool,
    /// Swallow the verb's completion (`_PGG_FAULT_HOLD_ACT`), so the run
    /// ends at the ceiling with the loop still turning. A run that always
    /// fails, for `super::faults`.
    pub(super) fault_hold_act: bool,
    /// Hold every configuration save the app makes until the station
    /// this names (`_PGG_FAULT_HOLD_SAVE`), so a close can land on one
    /// provably out and the exit can be read joining it. Set unasked for
    /// the verb whose subject that is (`super::child`); any other verb
    /// may carry it. A station past the join (`exiting`) never lets the
    /// save go, so that run stands until the ceiling.
    pub(super) fault_hold_save: String,
    /// Have one picture's readings of the page say a read is on its way
    /// (`_PGG_FAULT_OWED_AT_SHOT=<artifact>-<when>[-<read>]`), so the
    /// picture taken again can be read from outside: driven by
    /// `shot-check` (`super::shot_check`).
    pub(super) fault_owed_at_shot: String,
    /// Hold the command log's records back from the write's first asked
    /// command until a wait stands on them alone (`_PGG_FAULT_HOLD_RECORDS`):
    /// driven by `records-check` (`super::records_check`).
    pub(super) fault_hold_records: bool,
    /// Stall the parent's own look at a run reaped at the ceiling
    /// (`super::look::look_at`) — the one fault that is the runner's own,
    /// driven by `wedge-check`.
    pub(super) fault_stall_look: bool,
    pub(super) shot_dir: Option<PathBuf>,
    /// Where the run keeps its settings and state: a fresh directory per
    /// run unless one is named, so this machine's are left alone.
    pub(super) config_dir: Option<PathBuf>,
    /// Let the app put back the tabs its config directory remembers,
    /// the way a plain launch does.
    pub(super) restore: bool,
    /// Whether a write git refused is part of what the verb is showing.
    pub(super) allow_write_failure: bool,
    /// Run the app against a git that answers `--version` with this and
    /// passes everything else to the real one (`git_shim`). Empty: the git
    /// this machine has.
    pub(super) old_git: String,
    /// Run the app against a git that answers one subcommand late
    /// (`<subcommand>:<ms>[:quiet][:head=<word>][:until=<station>]`,
    /// `git_shim`): the order a slow read gives by chance, made the run's
    /// own, for a verb whose completion is held against it. Empty: git as
    /// it is. No registered line spells it — a diagnostic run.
    pub(super) slow_git: String,
    /// Run the app against a git that answers `git lfs` as a git without
    /// Git LFS does, and passes everything else to the real one
    /// (`git_shim`). Off: whatever this machine has.
    pub(super) no_lfs: bool,
    /// Run the app with no identity in its global git configuration
    /// (`shim::global_seed`): a film whose repository brings its own, or
    /// gets one set from outside, as the identity verbs start. Off: the
    /// fixture identity.
    pub(super) no_identity: bool,
    /// Run the app with no identity in its global git configuration but
    /// one it includes for the run's repositories (`includeIf "gitdir:"`),
    /// whose own `user.*` a fixture built for the run loses
    /// (`shim::included_identity`): an identity git finds only inside the
    /// repository. Implied by the verb `identity-included` — read it
    /// through [`Options::included_identity`].
    pub(super) included_identity: bool,
    /// A second git the run may point the settings box at, answering
    /// `--version` with this: staged beside the pictures, off PATH
    /// (`shim::stage_other_git`).
    pub(super) other_git: String,
    /// What the pictures show, for the board, in the language the board
    /// is read in (`shots::written_label`). Empty falls back to the verb
    /// and its argument.
    pub(super) label: String,
    /// Keep this run off the board: for runs nobody asked to look at — a
    /// flakiness sweep, or the runs a suite drives (`verify::suite_words`).
    pub(super) no_board: bool,
    /// The offscreen platform's one screen at a size of the run's own
    /// (`--screen <W>x<H>`): a work area lower or narrower than the
    /// window's floor, which a maximise lays the window into as Windows'
    /// and KWin's do
    /// (デザイン規約 §窓の床) — the app holds every size it sets itself
    /// to the floor, so no other road reaches it. `None`: the platform's
    /// own 800x800.
    pub(super) screen: Option<Screen>,
    /// Which tree's build plays the run, written beside its pictures
    /// (`crate::side`): the seat's unless `--side base` or a candidate is
    /// named.
    pub(super) side: crate::side::Side,
}

/// A screen's size as `--screen` spells it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Screen {
    pub(super) width: u32,
    pub(super) height: u32,
}

impl Screen {
    fn parse(raw: &str) -> Result<Self, String> {
        let refused =
            || format!("--screen takes <width>x<height> in pixels (960x420); got {raw:?}");
        let (width, height) = raw.split_once('x').ok_or_else(refused)?;
        Ok(Screen {
            width: width.parse().map_err(|_| refused())?,
            height: height.parse().map_err(|_| refused())?,
        })
    }

    fn spelled(self) -> String {
        format!("{}x{}", self.width, self.height)
    }
}

impl Options {
    /// Turns on the option a flag with no value names; false for any other
    /// word.
    fn switch_on(&mut self, flag: &str) -> bool {
        let switch = match flag {
            "--select" => &mut self.select,
            "--system-title-bar" => &mut self.system_title_bar,
            "--no-board" => &mut self.no_board,
            "--fault-no-deadline" => &mut self.fault_no_deadline,
            "--fault-hold-act" => &mut self.fault_hold_act,
            "--fault-stall-look" => &mut self.fault_stall_look,
            "--fault-hold-records" => &mut self.fault_hold_records,
            "--restore" => &mut self.restore,
            "--allow-write-failure" => &mut self.allow_write_failure,
            "--no-lfs" => &mut self.no_lfs,
            "--no-identity" => &mut self.no_identity,
            "--included-identity" => &mut self.included_identity,
            _ => return false,
        };
        *switch = true;
        true
    }

    /// Whether the run's identity is the one included for its repositories
    /// (`--included-identity`, or the verb that is about it).
    pub(super) fn included_identity(&self) -> bool {
        self.included_identity || self.verb == super::shim::INCLUDED_IDENTITY_VERB
    }

    /// The line a run is registered under (`gate::lines`): what somebody
    /// would type to run it again, less the options that only move its
    /// output. None for a run nobody can type again elsewhere (`--repo`,
    /// `--restore`) or made to stop.
    pub(crate) fn typable_line(&self) -> Option<String> {
        if !self.repo.is_empty()
            || self.restore
            || self.config_dir.is_some()
            // A run made to wedge never reaches its picture.
            || !self.fault_hang.is_empty()
            || self.fault_no_deadline
            || self.fault_hold_act
            // A run made to see one order of the reads, or a read land in its picture.
            || !self.slow_git.is_empty()
            || !self.fault_owed_at_shot.is_empty()
            || self.fault_hold_records
            // Read back one word per argument (`suite_words`): an argument
            // with a space comes back as several and the replay is refused.
            || self.arg.contains(char::is_whitespace)
            // Another tree's build: what this tree's lines promise is not
            // its to keep.
            || self.side != crate::side::Side::Seat
        {
            return None;
        }
        let mut words = vec![self.verb.clone()];
        if !self.arg.is_empty() {
            words.push(self.arg.clone());
        }
        // A preset that builds what leaving it off would is left out: the
        // table is keyed by the line (`repos::preset_is_the_default`).
        if !super::repos::preset_is_the_default(&self.verb, &self.arg, &self.preset) {
            for preset in &self.preset {
                words.push("--preset".to_string());
                words.push(preset.clone());
            }
        }
        if self.select {
            words.push("--select".to_string());
        }
        if self.system_title_bar {
            words.push("--system-title-bar".to_string());
        }
        if self.allow_write_failure {
            words.push("--allow-write-failure".to_string());
        }
        if !self.old_git.is_empty() {
            words.push("--old-git".to_string());
            words.push(self.old_git.clone());
        }
        if self.no_lfs {
            words.push("--no-lfs".to_string());
        }
        if self.no_identity {
            words.push("--no-identity".to_string());
        }
        if self.included_identity {
            words.push("--included-identity".to_string());
        }
        if !self.other_git.is_empty() {
            words.push("--other-git".to_string());
            words.push(self.other_git.clone());
        }
        if let Some(screen) = self.screen {
            words.push("--screen".to_string());
            words.push(screen.spelled());
        }
        Some(words.join(" "))
    }
}

/// The words after `verify-ui` when a suite drives the run: the line as
/// typed, and `--no-board` — a suite's pictures would drown the ones
/// somebody asked for. The flag rides in the line because `keepsakes`
/// files the container's pictures from the host off the same line.
pub(crate) fn suite_words(line: &str) -> Vec<String> {
    let mut words: Vec<String> = line.split_whitespace().map(String::from).collect();
    words.push("--no-board".to_string());
    words
}

/// A path off the command line, pinned to where it was typed: the app
/// starts in a directory of its own (`run`), where a relative path would
/// name another place.
fn typed_path(raw: &str) -> PathBuf {
    let path = PathBuf::from(raw);
    match path.is_absolute() {
        true => path,
        false => std::env::current_dir().map_or(path, |cwd| cwd.join(raw)),
    }
}

/// The name this run's pictures go up under, held to the board's rule
/// where it is typed (`shots::written_label`).
fn typed_label(word: Option<&String>) -> Result<String, String> {
    crate::shots::written_label(word.ok_or("--label needs a phrase")?)
}

/// A run the command line says nothing about but its verb: built, and
/// under the stock ceiling.
impl Default for Options {
    fn default() -> Self {
        Options {
            verb: String::new(),
            arg: String::new(),
            repo: Vec::new(),
            preset: Vec::new(),
            build: true,
            select: false,
            system_title_bar: false,
            watchdog_ms: WATCHDOG_MS,
            app_env: Vec::new(),
            fault_hang: String::new(),
            fault_no_deadline: false,
            fault_hold_act: false,
            fault_hold_save: String::new(),
            fault_owed_at_shot: String::new(),
            fault_hold_records: false,
            fault_stall_look: false,
            shot_dir: None,
            config_dir: None,
            restore: false,
            allow_write_failure: false,
            old_git: String::new(),
            slow_git: String::new(),
            no_lfs: false,
            no_identity: false,
            included_identity: false,
            other_git: String::new(),
            label: String::new(),
            no_board: false,
            screen: None,
            side: crate::side::Side::Seat,
        }
    }
}

/// The spelling a typable line is registered under (`gate::lines`): the
/// line parsed as `verify-ui` would and read back. `Ok(None)` for a line
/// nobody can type again (one with a space in its argument); an error for
/// one `verify-ui` would refuse.
pub(crate) fn canonical_line(line: &str) -> Result<Option<String>, String> {
    let words: Vec<String> = line.split_whitespace().map(String::from).collect();
    Ok(parse(&words)?.typable_line())
}

pub(super) fn parse(args: &[String]) -> Result<Options, String> {
    let mut opts = Options::default();
    let mut positional: Vec<&str> = Vec::new();
    let mut sides = crate::side::Flags::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            flag if sides.take(flag, &mut it)? => {}
            flag if opts.switch_on(flag) => {}
            "--repo" => opts
                .repo
                .push(typed_path(it.next().ok_or("--repo needs a path")?)),
            "--preset" => opts
                .preset
                .push(it.next().ok_or("--preset needs a name")?.clone()),
            "--no-build" => opts.build = false,
            "--label" => opts.label = typed_label(it.next())?,
            "--quit-ms" => {
                return Err(
                    "unknown verify-ui option: --quit-ms (shots follow the act's completion; use --watchdog-ms only as a diagnostic ceiling)"
                        .into(),
                );
            }
            "--watchdog-ms" => {
                opts.watchdog_ms = it
                    .next()
                    .ok_or("--watchdog-ms needs a number")?
                    .parse()
                    .map_err(|e| format!("--watchdog-ms: {e}"))?;
            }
            "--app-env" => {
                let pair = it.next().ok_or("--app-env needs KEY=VALUE")?;
                let (key, value) = pair
                    .split_once('=')
                    .filter(|(key, _)| !key.is_empty())
                    .ok_or_else(|| format!("--app-env takes KEY=VALUE; got {pair:?}"))?;
                opts.app_env.push((key.to_string(), value.to_string()));
            }
            "--fault-hang" => {
                opts.fault_hang = it
                    .next()
                    .ok_or("--fault-hang needs a station (e.g. exiting)")?
                    .clone();
            }
            "--fault-hold-save" => {
                opts.fault_hold_save = it
                    .next()
                    .ok_or("--fault-hold-save needs a station (e.g. writes-joining)")?
                    .clone();
            }
            "--fault-owed-at-shot" => {
                let asked = it.next().ok_or(
                    "--fault-owed-at-shot needs <artifact>-<before|during|shown>[-<read>] (e.g. app-during)",
                )?;
                owed_at_shot(asked)?;
                opts.fault_owed_at_shot = asked.clone();
            }
            "--shot-dir" => {
                opts.shot_dir = Some(typed_path(it.next().ok_or("--shot-dir needs a path")?));
            }
            "--config-dir" => {
                opts.config_dir = Some(typed_path(it.next().ok_or("--config-dir needs a path")?));
            }
            "--old-git" => {
                opts.old_git = it.next().ok_or("--old-git needs a version")?.clone();
            }
            "--slow-git" => {
                let asked = it.next().ok_or(
                    "--slow-git needs <subcommand>:<ms>[:quiet][:head=<word>][:until=<station>] \
                     (status:1500:quiet)",
                )?;
                super::git_shim::Slow::parse(asked)?;
                opts.slow_git = asked.clone();
            }
            "--other-git" => {
                opts.other_git = it.next().ok_or("--other-git needs a version")?.clone();
            }
            "--screen" => {
                opts.screen = Some(Screen::parse(
                    it.next().ok_or("--screen needs <width>x<height>")?,
                )?);
            }
            // A misspelled flag stops the run here: riding on as a verb
            // argument, it would go out under conditions nobody asked for.
            other if other.starts_with("--") => {
                return Err(format!("unknown verify-ui option {other}"));
            }
            other => positional.push(other),
        }
    }
    opts.side = sides.side()?.unwrap_or(crate::side::Side::Seat);
    name_the_verb(&mut opts, &positional)?;
    Ok(opts)
}

/// The `window-fill` forms that read the window against its floor, each on
/// a `--screen` of its own (`WindowFrameActs.qml`'s `fillActTimer`).
const WINDOW_FILL_SCREENED: [&str; 8] = [
    "log",
    "narrow",
    "narrow-open",
    "narrow-back",
    "narrow-right",
    "narrow-diff",
    "narrow-open-diff",
    "narrow-right-diff",
];

/// The verb and its one argument off the positional words, and the verbs
/// refused without theirs.
fn name_the_verb(opts: &mut Options, positional: &[&str]) -> Result<(), String> {
    match positional {
        [] => return Err("verify-ui needs a verb (see `cargo xtask`)".into()),
        [verb] => opts.verb = (*verb).to_string(),
        [verb, arg] => {
            opts.verb = (*verb).to_string();
            opts.arg = (*arg).to_string();
        }
        more => return Err(format!("too many positional arguments: {more:?}")),
    }
    if opts.verb == "publish-new-go"
        && !opts
            .arg
            .split_once('|')
            .is_some_and(|(_, url)| !url.trim().is_empty())
    {
        return Err("publish-new-go needs <name>|<url> with a non-empty URL".into());
    }
    // No default pane: a bare run meaning `wip` would be one path run
    // twice, and a default that is one of the answers can stop being
    // passed without going red (rules-refs/app-ui.md「その kind だけが持つ側」).
    if opts.verb == "corner" && opts.arg.is_empty() {
        return Err("corner needs the pane it is about: wip, or the row to land on".into());
    }
    // Judged on where the window stands against its floor (`under=`),
    // which the form's screen sets and the platform's own 800x800 does not
    // say: the run could only go red, or green by accident.
    if opts.verb == "window-fill"
        && WINDOW_FILL_SCREENED.contains(&opts.arg.as_str())
        && opts.screen.is_none()
    {
        return Err(format!(
            "window-fill {} needs --screen <W>x<H> against the window's floor (960x420 for log, \
             560x700 or 720x700 for narrow, 600x700 for narrow-back, 700x700 for narrow-open, \
             860x700 for narrow-right, 720x700 for narrow-diff, 700x700 for narrow-open-diff, 860x700 for \
             narrow-right-diff)",
            opts.arg
        ));
    }
    Ok(())
}

/// `_PGG_FAULT_OWED_AT_SHOT` as it is read (`WindowHarness.owedForPicture`):
/// one of the three pictures and the reading the injected read lands in,
/// and after `before` or `during` the name that read goes by. The harness
/// splits the value and asks nothing of its parts, so one refused here
/// would run as another injection, or as none, without saying so: a
/// picture it has none of injects nothing, a moment it has none of stands
/// the mark as `shown` does, and an empty name, a fourth part and a name
/// beside `shown` — which injects no read to go by one — are dropped. The
/// name itself is free: what a picture makes of it is
/// `WindowHarness.faultRead`'s to say.
fn owed_at_shot(asked: &str) -> Result<(), String> {
    let pictures = ["app", "overlay", "scene"];
    let parts: Vec<&str> = asked.split('-').collect();
    let fits = match parts.as_slice() {
        [artifact, when] => {
            pictures.contains(artifact) && ["before", "during", "shown"].contains(when)
        }
        [artifact, when, read] => {
            pictures.contains(artifact) && ["before", "during"].contains(when) && !read.is_empty()
        }
        _ => false,
    };
    if fits {
        return Ok(());
    }
    Err(format!(
        "--fault-owed-at-shot takes <app|overlay|scene>-<before|during|shown>, and a read's name after \
         before or during (scene-during-records); got {asked:?}"
    ))
}

#[cfg(test)]
mod tests {
    use super::{parse, suite_words};

    /// The injected read names one of the three pictures at one of its three moments, and where it is injected —
    /// before the grab or as it answers — may go by a name of its own; any other value refuses the run.
    #[test]
    fn the_injected_read_is_one_of_the_pictures_at_one_of_its_moments() {
        let line = |fault: &str| {
            parse(&[
                "commit-menu".to_string(),
                "--fault-owed-at-shot".to_string(),
                fault.to_string(),
            ])
        };
        assert_eq!(
            line("app-during")
                .expect("a picture and a moment")
                .fault_owed_at_shot,
            "app-during"
        );
        assert!(line("scene-shown").is_ok());
        // `wipRow`: the page's names are not all small letters (`PageSettled.missing`).
        for named in [
            "scene-during-records",
            "app-before-records",
            "overlay-during-wipRow",
        ] {
            assert_eq!(
                line(named)
                    .expect("a picture, a moment and the read's name")
                    .fault_owed_at_shot,
                named
            );
        }
        for wrong in [
            "app-durng",
            "window-during",
            "during",
            "app-",
            "app-during-",
            "app-during-records-twice",
            "scene-shown-records",
        ] {
            assert!(line(wrong).is_err(), "{wrong}");
        }
    }

    /// The flag goes last, where the runner's `--no-build` can follow it,
    /// and `parse` takes it there.
    #[test]
    fn a_suite_run_stays_off_the_board() {
        let words = suite_words("co-authors 4 --preset co-authors");
        assert_eq!(
            words,
            ["co-authors", "4", "--preset", "co-authors", "--no-board"].map(String::from)
        );
        let opts = parse(&words).expect("the line a suite hands verify-ui");
        assert!(opts.no_board);
        assert_eq!(opts.verb, "co-authors");
        assert_eq!(opts.arg, "4");
        assert_eq!(opts.preset, ["co-authors"]);
        // The table cannot tell the two apart.
        let typed = parse(&words[..words.len() - 1]).expect("the same line, boarded");
        assert!(!typed.no_board);
        assert_eq!(opts.typable_line(), typed.typable_line());
    }

    /// `--label` is the second door onto the board after `shots add`, and
    /// a name is held to the same rule at both (`shots::written_label`).
    #[test]
    fn a_run_is_named_in_the_language_the_board_is_read_in() {
        let labelled = |label: &str| {
            parse(&[
                "tab-carry".to_string(),
                "--label".to_string(),
                label.to_string(),
            ])
        };
        let named = labelled("チップの余白").expect("a verb and the name its pictures go up under");
        assert_eq!(named.label, "チップの余白");
        assert!(
            labelled("chip padding").is_err(),
            "a name written past the rule is refused where it is typed"
        );
    }

    /// Two keys would be the verb run twice by every gate that owes it
    /// (`repos::preset_is_the_default`).
    #[test]
    fn the_default_preset_named_and_left_off_is_one_line() {
        let named = parse(&[
            "delete-gone".to_string(),
            "v0.3-local".to_string(),
            "--preset".to_string(),
            "basic".to_string(),
        ])
        .expect("a verb, its argument and the default preset");
        let unsaid = parse(&["delete-gone".to_string(), "v0.3-local".to_string()])
            .expect("the same run with the flag left off");
        // The run itself is untouched: only the line is the same.
        assert_eq!(named.preset, ["basic"]);
        assert!(unsaid.preset.is_empty());
        assert_eq!(named.typable_line(), unsaid.typable_line());
        assert_eq!(
            named.typable_line().as_deref(),
            Some("delete-gone v0.3-local")
        );
        // The spelling the table takes is the one read back (`canonical_line`).
        assert_eq!(
            super::canonical_line("delete-gone v0.3-local --preset basic").expect("a line"),
            Some("delete-gone v0.3-local".to_string())
        );
    }

    /// The replay splits the line on whitespace, so `find` would come back
    /// with three words and be refused.
    #[test]
    fn an_argument_with_a_space_is_no_line_for_the_table() {
        let spaced = parse(&[
            "find".to_string(),
            "filler commit 150".to_string(),
            "--preset".to_string(),
            "deep".to_string(),
        ])
        .expect("a query with spaces, typed as one argument");
        assert_eq!(spaced.arg, "filler commit 150");
        assert_eq!(spaced.typable_line(), None);
        assert!(
            parse(&suite_words("find filler commit 150 --preset deep")).is_err(),
            "the line read back is not the run that was recorded"
        );
    }

    /// A second preset is a second tab, and a verb that builds its own
    /// fixture is outside the rule: both lines stay as typed.
    #[test]
    fn a_preset_the_default_does_not_answer_for_stays_in_the_line() {
        let two = parse(&[
            "tab-carry".to_string(),
            "--preset".to_string(),
            "basic".to_string(),
            "--preset".to_string(),
            "stashes".to_string(),
        ])
        .expect("two presets, two tabs");
        let strip = parse(&[
            "tab-widths".to_string(),
            "short".to_string(),
            "--preset".to_string(),
            "basic".to_string(),
        ])
        .expect("a verb that builds its own strip");
        assert_eq!(
            two.typable_line().as_deref(),
            Some("tab-carry --preset basic --preset stashes")
        );
        assert_eq!(
            strip.typable_line().as_deref(),
            Some("tab-widths short --preset basic")
        );
    }

    /// A run against the wrong repository still photographs a window that
    /// opened — the failure that passes.
    #[test]
    fn a_path_off_the_command_line_is_pinned_where_it_was_typed() {
        let opts = parse(&[
            "commit".to_string(),
            "--repo".to_string(),
            "demo".to_string(),
            "--shot-dir".to_string(),
            "shots".to_string(),
            "--config-dir".to_string(),
            "conf".to_string(),
        ])
        .expect("a verb and three paths");
        let shot = opts.shot_dir.as_ref().expect("--shot-dir");
        let config = opts.config_dir.as_ref().expect("--config-dir");
        for path in [&opts.repo[0], shot, config] {
            assert!(path.is_absolute(), "{} stayed relative", path.display());
        }
        assert!(opts.repo[0].ends_with("demo"));

        // An absolute one is left as it stands: the container is handed
        // paths of its own (`linux`).
        let typed = if cfg!(windows) {
            "C:\\tmp\\demo"
        } else {
            "/tmp/demo"
        };
        let kept = parse(&[
            "commit".to_string(),
            "--repo".to_string(),
            typed.to_string(),
        ])
        .expect("an absolute path");
        assert_eq!(kept.repo[0], std::path::Path::new(typed));
    }

    /// The screen is part of what the run shows, so it stays in the line
    /// the table keys the run by; a size the platform could not be handed
    /// refuses the run where it is typed.
    #[test]
    fn a_screen_of_the_runs_own_size_stays_in_its_line() {
        let opts = parse(&[
            "window-fill".to_string(),
            "log".to_string(),
            "--screen".to_string(),
            "960x420".to_string(),
        ])
        .expect("a verb, its argument and a screen");
        assert_eq!(
            opts.screen,
            Some(super::Screen {
                width: 960,
                height: 420
            })
        );
        assert_eq!(
            opts.typable_line().as_deref(),
            Some("window-fill log --screen 960x420")
        );
        for form in super::WINDOW_FILL_SCREENED {
            assert!(
                parse(&["window-fill".to_string(), form.to_string()]).is_err(),
                "the {form} form asks nothing on the platform's own screen"
            );
        }
        for wrong in ["960", "960x", "x420", "960×420", "960x420.5"] {
            let refused = parse(&[
                "window-fill".to_string(),
                "log".to_string(),
                "--screen".to_string(),
                wrong.to_string(),
            ]);
            assert!(refused.is_err(), "{wrong}");
        }
    }

    /// The seat's build plays unless a side is named, and a run of another
    /// side keeps none of this tree's registered lines.
    #[test]
    fn a_side_is_the_seat_unless_named_and_another_is_off_the_registry() {
        let words =
            |line: &str| -> Vec<String> { line.split_whitespace().map(String::from).collect() };
        let seat = parse(&words("band")).expect("verb only");
        assert_eq!(seat.side, crate::side::Side::Seat);
        assert_eq!(seat.typable_line().as_deref(), Some("band"));
        let base = parse(&words("band --side base")).expect("a side");
        assert_eq!(base.side, crate::side::Side::Base);
        assert_eq!(base.verb, "band");
        assert_eq!(base.typable_line(), None);
        let candidate = parse(&words("band --candidate a --over seat")).expect("a candidate");
        assert_eq!(
            candidate.side,
            crate::side::Side::Candidate {
                letter: 'a',
                over: crate::side::Over::Seat
            }
        );
        assert_eq!(candidate.typable_line(), None);
        assert!(parse(&words("band --candidate a")).is_err());
    }

    #[test]
    fn the_flag_is_off_until_it_is_asked_for() {
        let plain = parse(&["commit".to_string()]).expect("verb only");
        assert!(!plain.allow_write_failure);
        let asked = parse(&[
            "fetch-fail".to_string(),
            "3".to_string(),
            "--allow-write-failure".to_string(),
        ])
        .expect("verb, arg and flag");
        assert!(asked.allow_write_failure);
        assert_eq!(asked.verb, "fetch-fail");
        assert_eq!(asked.arg, "3");
    }

    /// The runner's own fault changes nothing the app shows, so the line
    /// is the verb's.
    #[test]
    fn a_stalled_look_is_asked_for_and_leaves_the_line_alone() {
        let plain = parse(&["band".to_string()]).expect("verb only");
        assert!(!plain.fault_stall_look);
        let asked =
            parse(&["band".to_string(), "--fault-stall-look".to_string()]).expect("verb and fault");
        assert!(asked.fault_stall_look);
        assert_eq!(asked.typable_line(), plain.typable_line());
    }

    #[test]
    fn a_held_act_is_asked_for_and_is_no_line_of_the_table() {
        let plain = parse(&["band".to_string()]).expect("verb only");
        assert!(!plain.fault_hold_act);
        let asked =
            parse(&["band".to_string(), "--fault-hold-act".to_string()]).expect("verb and fault");
        assert!(asked.fault_hold_act);
        assert!(asked.typable_line().is_none());
        assert!(plain.typable_line().is_some());
    }

    #[test]
    fn the_watchdog_is_the_only_time_ceiling() {
        let plain = parse(&["commit".to_string()]).expect("verb only");
        assert_eq!(plain.watchdog_ms, 600_000);

        let asked = parse(&[
            "commit".to_string(),
            "--watchdog-ms".to_string(),
            "9000".to_string(),
        ])
        .expect("diagnostic ceiling");
        assert_eq!(asked.watchdog_ms, 9000);
    }

    #[test]
    fn the_removed_shot_clock_fails_fast() {
        let clocked = parse(&[
            "commit".to_string(),
            "--quit-ms".to_string(),
            "2500".to_string(),
        ]);
        assert!(
            clocked.is_err(),
            "wall-clock screenshot selection must stay removed"
        );
    }

    #[test]
    fn publish_new_go_fails_before_launch_without_a_remote_url() {
        let answered = [
            "publish-new-go".to_string(),
            "origin|https://example.com/r.git".to_string(),
        ];
        assert!(parse(&answered).is_ok());
        for args in [
            vec!["publish-new-go".to_string()],
            vec!["publish-new-go".to_string(), "origin|".to_string()],
        ] {
            assert!(
                parse(&args).is_err(),
                "an unanswerable dialog is refused before the launch: {args:?}"
            );
        }
    }
}
