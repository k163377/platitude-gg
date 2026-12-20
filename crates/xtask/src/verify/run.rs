//! The run itself, in the order it happens: what the verb needs made for
//! it, what it is allowed to own while it runs, and then the app
//! ([`super::child`]) and the verdict ([`super::outcome`]).

use std::collections::BTreeSet;

use super::options::parse;
use super::ownership::{claim_dir, claim_resource, fresh_shot_dir};
use super::repos::{body_for, folder_for, seed_merge_tool};
use super::shim::stage_shim;
use super::{child, outcome, repos, seed};
use crate::app_build::{BuildEnv, app_binary};

/// The verbs that bring an old git of their own, so the line is just
/// `verify-ui old-git`: the band's `OLD GIT`, alone or among the rest.
const OLD_GIT_VERBS: [&str; 5] = [
    "old-git",
    "old-git-card",
    "old-git-fold",
    "badges-all",
    "badges-all-hover",
];
/// Likewise a git without Git LFS: a desk's Git for Windows carries it
/// (the container's git has none of its own), and the band's `NO LFS`
/// stands only where git cannot run it.
const NO_LFS_VERBS: [&str; 4] = ["no-lfs", "no-lfs-card", "badges-all", "badges-all-hover"];

/// Likewise the late git a verb is about, so its line is just the verb: a
/// graph walk that says nothing behind the commit the verb makes (its
/// subject says `silent` — `AutoActSilenceVerbs`), held past the run, or,
/// for `walk-silent landed`, until the run has seen the product's silence
/// budget run out (`platitude_core::session::walk_silence`) and leaves its
/// let-go mark — the budget is the product's clock, which no clock of the
/// shim's can be sure to outlast; the
/// `git add` of `stage-held`, held until the app is on its way out — past
/// the pictures, before the exit joins the write — so the run photographs
/// what stands while a stage press is out (`AutoActFileRowVerbs`); and the
/// same way the `git push` of `force-push-hold`, so its picture is of the
/// force push under way, on the branch still diverged (`WindowBandActs`),
/// the `git commit` of `wip-commit-half during`, so its picture is of the
/// commit under way, HEAD unmoved (`AutoActWipVerbs`), and the
/// `push --delete` of `menu-wait push`, so the menu is photographed while a
/// remote branch's delete is out (`AutoActMenuWaitVerbs`) — for
/// `menu-wait push-twice` until the driver lets both go —, and the
/// `git remote add` of `menu-wait remote`, so the menu is photographed
/// while the remotes' configuration is being written (`git remote` runs
/// for nothing else there); and the `git --version` of `gate-checking`,
/// so the start-up gate is photographed while it asks (`WindowDialogActs`)
/// — inside the ask's own timeout, which would answer it as failed; and
/// the reflogs of the discard log's whole read for `recover-open` with
/// `first` — the form `platitude_core::discards` asks every line of them
/// in, which its read of the newest lines goes on from with a count — so
/// the list is photographed on its first answer, the rest unread
/// (`AutoActRecoverVerbs`), until the driver lets the whole land (`whole`)
/// — inside that read's own timeout, which would answer the ask as failed;
/// and the read a rewrite is answered behind (`rev-list -1`, the commits it
/// left) for `rebase-stops <name>:drawn` and `rebase-plan-run drawn`, until
/// the driver has seen a poll draw the stop or the new line the answer is
/// still to bring (`AutoActHistoryVerbs`, `AutoActPlanVerbs`); and the walk
/// behind that plan for its `away` and `chosen`, known by the subject the
/// run ends the branch on, until the driver has pressed a row ahead of it.
fn slow_git_for(verb: &str, arg: &str) -> &'static str {
    match (verb, arg) {
        ("walk-silent", "landed") => "walk:3600000:head=silent:until=writes-joining",
        ("walk-silent" | "walk-silent-quit" | "walk-silent-card", _) => "walk:3600000:head=silent",
        ("stage-held" | "stage-held-amend", _) => "add:3600000:until=writes-joining",
        ("force-push-hold", _) => "push:3600000:until=writes-joining",
        ("wip-commit-half", "during") => "commit:3600000:until=writes-joining",
        ("menu-wait", "push" | "push-twice") => "push:3600000:until=writes-joining",
        ("menu-wait", "remote") => "remote:3600000:until=writes-joining",
        ("gate-checking", _) => "version:3600000:until=writes-joining",
        ("rebase-stops", form) if form.ends_with(":drawn") => {
            "rev-list -1:3600000:until=writes-joining"
        }
        ("rebase-plan-run", "drawn") => "rev-list -1:3600000:until=writes-joining",
        ("rebase-plan-run", "away" | "chosen") => "walk:3600000:head=fourth:until=writes-joining",
        ("recover-open", looks) if looks.split(',').any(|look| look == "first") => {
            "log --walk-reflogs --ignore-missing --date=unix --format=%H%x1f%gD%x1f%gs \
             --branches:3600000:until=writes-joining"
        }
        _ => "",
    }
}

/// Which gits a run is staged with.
struct Gits<'a> {
    /// What the staged copy answers `--version` with (`--old-git` on
    /// PATH, `--other-git` beside the pictures); empty when neither.
    version: &'a str,
    /// Whether the copy on PATH answers `git lfs` as missing.
    no_lfs: bool,
    /// The subcommand the copy on PATH answers late (`--slow-git`); empty
    /// when none.
    slow: &'a str,
    /// The PATH the app is handed.
    child_path: std::ffi::OsString,
    /// Where a second git stands.
    other: Option<std::path::PathBuf>,
}

/// The gits a run is staged with. `--old-git` / `--no-lfs` / `--slow-git`
/// stand one copy on PATH; `--other-git` stands one beside it, reading
/// the same variables — so a run takes one or the other.
fn gits_for<'a>(
    opts: &'a super::options::Options,
    shot_dir: &std::path::Path,
    path: &std::ffi::OsString,
) -> Result<Gits<'a>, String> {
    // Below any minimum this app will ever have.
    let old_git = match opts.old_git.as_str() {
        "" if OLD_GIT_VERBS.contains(&opts.verb.as_str()) => "2.42.0",
        asked => asked,
    };
    let no_lfs = opts.no_lfs || NO_LFS_VERBS.contains(&opts.verb.as_str());
    let slow = match opts.slow_git.as_str() {
        "" => slow_git_for(&opts.verb, &opts.arg),
        asked => asked,
    };
    let on_path = !old_git.is_empty() || no_lfs || !slow.is_empty();
    if on_path && !opts.other_git.is_empty() {
        return Err(
            "--old-git / --no-lfs / --slow-git and --other-git stage one copy of git each; a run \
             takes one"
                .into(),
        );
    }
    if on_path {
        let staged = stage_shim(shot_dir, path)?;
        println!(
            "git for this run: {}{}{} (real git behind it)",
            if old_git.is_empty() {
                "this machine's"
            } else {
                old_git
            },
            if no_lfs { ", without Git LFS" } else { "" },
            if slow.is_empty() {
                String::new()
            } else {
                format!(", answering {slow} late")
            }
        );
        return Ok(Gits {
            version: old_git,
            no_lfs,
            slow,
            child_path: staged,
            other: None,
        });
    }
    // Likewise the second-git runs: without one they would wait out the
    // watchdog for a path never staged. Any version at or above
    // the supported minimum; if the minimum passes it, the shots turn red.
    let asks_for_one = opts.verb == "settings-git-leave"
        || (opts.verb == "settings-git-path"
            && matches!(opts.arg.as_str(), "other" | "undo" | "undo-tip"));
    let other = match (opts.other_git.as_str(), asks_for_one) {
        ("", true) => "2.55.0",
        (asked, _) => asked,
    };
    if other.is_empty() {
        return Ok(Gits {
            version: "",
            no_lfs: false,
            slow: "",
            child_path: path.clone(),
            other: None,
        });
    }
    let staged = super::shim::stage_other_git(shot_dir)?;
    println!(
        "a second git for this run: {} answering {other}",
        staged.display()
    );
    Ok(Gits {
        version: other,
        no_lfs: false,
        slow: "",
        child_path: path.clone(),
        other: Some(staged),
    })
}

/// What this run takes of the machine for as long as it runs — an app
/// and its git, or a release build when it builds (`crate::budget`).
/// Taken before the measurement is announced, by every run: a verb
/// beside another seat's gate is load like any other. Under a gate, the
/// gate's ticket covers it.
fn room_for(opts: &super::options::Options) -> Result<crate::budget::Admitted, String> {
    crate::budget::standalone(
        &crate::tree::workspace_root(),
        if opts.build {
            crate::budget::COMPILE
        } else {
            crate::budget::LIGHT
        },
        // A headless verb is a test, whoever started it: the rank above
        // it is for a window somebody is waiting at (`gui::launch`).
        crate::budget::Rank::Normal,
        &format!("verify-ui {}", opts.verb),
    )
}

/// The verb's argument: the one typed, or what a verb typed without one
/// is given — a body of its own, or a folder made for it.
fn argument_for(
    opts: &super::options::Options,
    shot_dir: &std::path::Path,
    path: &std::ffi::OsStr,
) -> Result<String, String> {
    Ok(match opts.arg.is_empty() {
        true => match body_for(&opts.verb) {
            Some(body) => body,
            None => folder_for(&opts.verb, shot_dir, path)?,
        },
        // The seed is the whole of this one (`seed::config`): nothing is
        // put in the box.
        false if opts.verb == "settings-git-path" && opts.arg == "stored-missing" => String::new(),
        false => opts.arg.clone(),
    })
}

/// The `running:` line: the verb, its argument and what it opens.
fn announce(opts: &super::options::Options, arg: &str, repos: &[std::path::PathBuf]) {
    let opened = if opts.restore {
        "the tabs it remembers".to_string()
    } else if repos.is_empty() {
        "no repository".to_string()
    } else {
        repos
            .iter()
            .map(|r| r.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    println!(
        "running: {} (arg: {}) against {opened}",
        opts.verb,
        if arg.is_empty() { "-" } else { arg },
    );
}

/// The build that plays the run, and the PATH it runs with: a film plays
/// its side's kept build (`film shoot` keeps it), a run of base plays base's
/// (`crate::side`), each loading the Qt it links; anything else is this
/// tree's own build, with `path`.
fn build_for(
    opts: &super::options::Options,
    root: &std::path::Path,
    path: std::ffi::OsString,
) -> Result<(std::path::PathBuf, std::ffi::OsString), String> {
    use crate::side::{Side, base_build, kept};
    let kept = if opts.verb == "film" {
        kept(root, opts.side).map(|(_, kept)| kept).ok_or_else(|| {
            format!(
                "no build of {} is kept for the film to play: `film shoot` makes it",
                opts.side.shown()
            )
        })?
    } else if opts.side == Side::Base {
        base_build(root, opts.build)?
    } else {
        let binary = app_binary(root, &path, BuildEnv::default(), opts.build, &[])?;
        return Ok((binary, path));
    };
    let path = crate::qt::of_version(&kept.qt)?.path()?;
    Ok((kept.binary, path))
}

/// Git reads "who is sitting here" from a config file and from the
/// directory it runs in, so every run gets both of its own: a gitconfig
/// (`shim::global_seed`, which the identity verbs write to) and a working
/// directory of its own where git finds no repository: the checkout around
/// it is kept out (`temp::stop_git_above`), and in the container a
/// checkout's `.git` names a Windows path git calls fatal.
/// `repos` are the run's, which `--included-identity` gives an identity to.
fn gitconfig_for(
    opts: &super::options::Options,
    repos: &[std::path::PathBuf],
    shot_dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let home = gitconfig_home(
        std::env::var_os(crate::linux::environment::IN_CONTAINER).is_some(),
        shot_dir,
    )?;
    let config = home.join("gitconfig");
    let included = opts.included_identity();
    let mut seed = super::shim::global_seed(&opts.verb, opts.no_identity || included).to_string();
    if included {
        seed.push_str(&super::shim::included_identity(&home, repos)?);
    }
    std::fs::write(&config, seed).map_err(|e| e.to_string())?;
    println!("git config for this run: {}", config.display());
    Ok(config)
}

/// What the registered table promises for this line, or nothing for a line
/// it does not hold. A table that cannot be read fails the run: judged
/// without its row's promise, the run would pass on the picture alone.
fn promised(root: &std::path::Path, line: &str) -> Result<Option<BTreeSet<String>>, String> {
    crate::gate::Lines::load(root)
        .map(|lines| lines.declared(line))
        .map_err(|why| {
            format!(
                "verify: the registered table could not be read ({why}), so the row's promise \
                 cannot be held against this run"
            )
        })
}

pub fn run(args: &[String]) -> Result<(), String> {
    let opts = parse(args)?;
    let _room = room_for(&opts)?;
    // waits(measured): the run's own wall clock, said on the `spent` line and judged by nothing
    let whole = std::time::Instant::now();
    let (root, _busy) = crate::still::announced("verify-ui")?;
    let path = crate::qt::path_with_qt()?;
    // waits(measured): what the fixture took, said on the `spent` line and judged by nothing
    let at = std::time::Instant::now();
    let repos = repos::for_run(&opts)?;
    let fixture = at.elapsed();

    // A `--repo` belongs to one verify-ui process at a time: two would mix
    // git writes and can make a false PASS. Fresh presets need no claim —
    // their directory is already this run's.
    let mut claimed = BTreeSet::new();
    let mut resource_claims = Vec::new();
    if !opts.repo.is_empty() {
        for repo in &repos {
            if let Some(claim) = claim_resource(repo, "repository", &mut claimed)? {
                resource_claims.push(claim);
            }
        }
    }

    // Written after the claim above, so a repository this run was handed
    // is owned before it is added to.
    seed_merge_tool(&opts.verb, &opts.arg, &repos, &path)?;

    // The build's PATH: the git shim below goes onto the child's PATH
    // only, so the build never sees it.
    // waits(measured): what the build took, said on the `spent` line and judged by nothing
    let at = std::time::Instant::now();
    let (binary, path) = build_for(&opts, &root, path)?;
    let build = at.elapsed();

    // Inside a container this claim guards nothing: it lands in the
    // container's own `/tmp`, and the host side claims the mount
    // (`keepsakes::bridge`).
    let shot_dir = match &opts.shot_dir {
        Some(dir) => {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            if let Some(claim) = claim_resource(dir, "shot directory", &mut claimed)? {
                resource_claims.push(claim);
            }
            dir.clone()
        }
        None => fresh_shot_dir(&opts.verb)?,
    };
    // The board names the pictures' column by it (`crate::side`).
    crate::side::write(&shot_dir, opts.side)?;

    // The run's own unless one is named; naming one lets a run read what
    // the last one wrote.
    let config_dir = match &opts.config_dir {
        Some(dir) => dir.clone(),
        None => shot_dir.join("config"),
    };
    std::fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
    if opts.config_dir.is_some()
        && let Some(claim) = claim_resource(&config_dir, "config directory", &mut claimed)?
    {
        resource_claims.push(claim);
    }
    println!("config dir: {}", config_dir.display());
    seed::config(&config_dir, &opts.verb, &opts.arg, &opts.preset)?;

    let arg = argument_for(&opts, &shot_dir, &path)?;
    announce(&opts, &arg, &repos);
    let gits = gits_for(&opts, &shot_dir, &path)?;

    let config = gitconfig_for(&opts, &repos, &shot_dir)?;

    // Who was already running, taken at the last moment before the app
    // exists (`ownership::give_back_claimed`).
    let beside = crate::reap::others_in_this_group();

    let ran = child::run_app(&child::Start {
        binary: &binary,
        shot_dir: &shot_dir,
        config_dir: &config_dir,
        config: &config,
        child_path: &gits.child_path,
        path: &path,
        arg: &arg,
        shim_version: gits.version,
        shim_no_lfs: gits.no_lfs,
        shim_slow: gits.slow,
        other_git: gits.other.as_deref(),
        repos: &repos,
        opts: &opts,
    })?;
    // The run's id is its picture directory's name, which the harness
    // says on every structured line (`Awaited.runId`); what its row
    // promises is held against the picture's census (`outcome::judge`).
    let run_id = shot_dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let typable = opts.typable_line();
    let declared = match typable.as_deref() {
        Some(line) => promised(&root, line)?,
        None => None,
    };
    let verdict = outcome::judge(
        &opts,
        &ran,
        &config,
        &config_dir,
        &run_id,
        declared.as_ref(),
    );
    // What the run met beyond its row, beside its pictures — said, never
    // judged (`super::observed`); what it lacked is the judgment's.
    for line in super::observed::note(
        &root,
        &shot_dir,
        typable.as_deref(),
        if verdict.passed() { "PASS" } else { "FAIL" },
        &ran.err_lines,
    ) {
        println!("{line}");
    }
    if verdict.passed() {
        let gone = super::ownership::give_back_claimed(beside.as_deref());
        if gone > 0 {
            println!("demo repositories given back: {gone}");
        }
    }
    say_what_it_spent(whole, fixture, build, ran.elapsed);
    outcome::announce(&opts, &shot_dir, &ran, &verdict)
}

/// The three parts of a run worth telling apart, and the rest — one
/// line the gate's ledger reads back off this log (`gate::record`).
///
/// Separate because a block of verbs shares one release, built by
/// whichever uncached verb came first (`gate::sides::verbs`), and a
/// preset's first run builds its template (`demo::template`): by wall
/// clock those verbs would rank as the expensive ones. `app` is what the
/// verb itself costs. `rest` (seeds, shim, judging, the walk's note,
/// pictures) is not split — nobody measured its parts.
fn say_what_it_spent(
    whole: std::time::Instant,
    fixture: std::time::Duration,
    build: std::time::Duration,
    app: std::time::Duration,
) {
    let whole = whole.elapsed();
    let rest = whole
        .saturating_sub(fixture)
        .saturating_sub(build)
        .saturating_sub(app);
    println!(
        "spent fixture={}ms build={}ms app={}ms rest={}ms whole={}ms",
        fixture.as_millis(),
        build.as_millis(),
        app.as_millis(),
        rest.as_millis(),
        whole.as_millis(),
    );
}

/// Where a run's gitconfig stands: beside its pictures, except inside a
/// container, where it goes to a leaf of the container's `/tmp`.
///
/// A rename on the `/out` mount is not atomic: git replaces its config by
/// renaming a lock over it, and a reader past `access(2)` then opens
/// nothing — `repo_read_config` dies with `unknown error occurred while
/// reading the configuration files`. The identity verbs rewrite this file
/// while `status` and `for-each-ref` read it. Pictures and settings stay
/// on `/out`: only the app writes those, and it reads back what it
/// finished writing.
fn gitconfig_home(
    in_container: bool,
    shot_dir: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    if !in_container {
        return Ok(shot_dir.to_path_buf());
    }
    claim_dir(&crate::temp::root().join("pgg-verify"), "gitconfig")
}

#[cfg(test)]
mod tests {
    /// The held `git add` is let go where the held save is: the station
    /// the exit joins its writes at, spelled once (`super::child`).
    #[test]
    fn a_held_add_is_let_go_where_the_exit_joins_its_writes() {
        for verb in ["stage-held", "stage-held-amend"] {
            let asked = super::slow_git_for(verb, "b.txt");
            let slow = super::super::git_shim::Slow::parse(asked).expect("a hold the shim reads");
            assert_eq!(slow.subcommand, "add");
            assert_eq!(
                slow.until.as_deref(),
                Some(super::super::child::WRITES_JOINING)
            );
        }
    }

    #[test]
    fn the_gitconfig_leaves_the_mount_inside_a_container() {
        let shot_dir = std::path::Path::new("/out/shots-1");
        assert_eq!(
            super::gitconfig_home(false, shot_dir).expect("beside the pictures"),
            shot_dir
        );
        let own = super::gitconfig_home(true, shot_dir).expect("a leaf of its own");
        assert!(
            !own.starts_with(shot_dir),
            "{} is under the mount",
            own.display()
        );
        assert!(own.starts_with(crate::temp::root().join("pgg-verify")));
        let _ = std::fs::remove_dir_all(&own);
    }

    /// A run writes nothing of the tree: what it met goes beside its
    /// pictures, and a tree with no table says so instead of failing the
    /// run (`super::observed`).
    #[test]
    fn what_a_run_met_goes_beside_its_pictures_and_never_into_the_tree() {
        let root = super::claim_dir(&crate::temp::root().join("pgg-census"), "noted")
            .expect("a root of this test's own");
        let shots = root.join("shots");
        std::fs::create_dir_all(&shots).expect("shot dir");
        let said = super::super::observed::note(
            &root,
            &shots,
            Some("wip"),
            "PASS",
            &[
                "INFO bench: census run=r1 page=settled state=open keys=none unnamed=none"
                    .to_string(),
                "INFO bench: census=WipPane".to_string(),
            ],
        );
        assert_eq!(said.len(), 1, "{said:?}");
        let text = std::fs::read_to_string(shots.join(super::super::observed::FILE))
            .expect("the note beside the pictures");
        assert!(
            text.contains("line=wip\n") && text.contains("census=WipPane\n"),
            "{text}"
        );
        assert!(
            !root.join("crates").exists(),
            "nothing of the tree was written: {text}"
        );
    }
}
