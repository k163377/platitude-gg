//! What reading the discard log costs (`discards::read_repo`), a git at a
//! time, on a repository named in the environment: somebody's own, or one
//! built here with far more thrown away in it than a repository in use has
//! had the time to gather (`pile`).
//!
//! ```text
//! _PGG_DISCARDS_PILE=<folder to make> <it binary> --ignored --exact --nocapture discards_costs::pile
//! _PGG_DISCARDS_REPO=<path> <it binary> --ignored --exact --nocapture discards_costs::read
//! ```
//!
//! `read` reads `_PGG_DISCARDS_REPO` as the application reads it — PATH's
//! git, the machine's own configuration — to `_PGG_DISCARDS_LIMIT` lines
//! (whole without it), `_PGG_DISCARDS_ROUNDS` times over (5 without it);
//! `_PGG_DISCARDS_SINCE_HOURS` reads what was taken away in that many hours
//! alone, as the list reads its first fold before the rest
//! (`discards::read_since`) — with `_PGG_DISCARDS_BESIDE` set, the whole
//! read under way beside it as the list has it, and the round's line says
//! when the first answer came (`first_ms`) and when the whole one did.
//! Nothing is written there; `_PGG_DISCARDS_DUMP` names a file the entries
//! read are written out to, for two builds' answers to be held against each
//! other. One line per git of each round — when it was asked and when it
//! ended, from the read's start, its wait to be started and its own run — so
//! the time between one git's end and the next one's ask is what the
//! process itself spent there; then the round's line: the whole read by
//! the clock, the processor time it and its gits spent (`cpu_ms`: what a
//! machine busy with other work stretches far less than the clock), and
//! the entries found, those of the last day apart; then the rounds' least
//! and middle. **On a machine with other work, read the least and the
//! processor time**: other work only ever adds to the clock.
//!
//! `pile` builds its repository under the folder `_PGG_DISCARDS_PILE`
//! names, which must not be there yet (`<folder>/repo`, its linked
//! worktrees beside it), in the shape a repository of several worktrees
//! rebased day after day leaves: every branch moved onto a chain of commits
//! and back off it, cycle after cycle and day after day, so each cycle
//! leaves one move that took a chain no ref reaches; half the branches out
//! in a worktree, whose HEAD holds the same lines; and a record of copies
//! and notes written every day. `_PGG_PILE_DAYS`, `_PGG_PILE_CYCLES` (a
//! branch's cycles a day) and `_PGG_PILE_TAGS` size it (30, 16 and 16
//! without them: 57 600 lines in the twelve branches' reflogs and 38 400
//! in the eight worktrees' HEADs, 46 080 commits no ref reaches, 2 400
//! lines of the record).

// Test scaffolding may panic; `allow-*-in-tests` only covers `#[test]` fns.
#![allow(clippy::panic, clippy::expect_used, clippy::unwrap_used)]

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use platitude_core::OperationId;
use platitude_core::discards;
use platitude_core::process::{CommandEnd, CommandObserver, GitExecutor, Kept};
use tokio_util::sync::CancellationToken;

use crate::input_costs::os::Children;

/// One git: its line, when it was asked and ended, and what it reported.
struct Run {
    display: String,
    asked: Instant,
    ended: Option<Instant>,
    waited_ms: u64,
    elapsed_ms: u64,
}

#[derive(Default)]
struct Clock {
    runs: Mutex<Vec<Run>>,
}

impl CommandObserver for Clock {
    fn records(&self, _kept: Kept) -> bool {
        true
    }

    fn started(&self, display: &str, _full: &str, _kept: Kept, _op: Option<OperationId>) -> u64 {
        let mut runs = self.runs.lock().unwrap();
        runs.push(Run {
            display: display.to_string(),
            // waits(measured): when a git was asked is the measurement and judges nothing
            asked: Instant::now(),
            ended: None,
            waited_ms: 0,
            elapsed_ms: 0,
        });
        runs.len() as u64 - 1
    }

    fn finished(&self, id: u64, _end: CommandEnd, waited_ms: u64, elapsed_ms: u64, _message: &str) {
        let mut runs = self.runs.lock().unwrap();
        if let Some(run) = runs.get_mut(id as usize) {
            // waits(measured): when a git ended is the measurement and judges nothing
            run.ended = Some(Instant::now());
            run.waited_ms = waited_ms;
            run.elapsed_ms = elapsed_ms;
        }
    }
}

fn knob(name: &str) -> Option<usize> {
    std::env::var(name).ok()?.parse().ok()
}

fn now_secs() -> i64 {
    // waits(measured): the moment a measurement's days are counted back from, which judges nothing
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("a clock after 1970")
        .as_secs() as i64
}

/// What one round reads: the whole log, or its last `since_hours` — alone,
/// or with the whole read beside it (`beside`), then answering the whole
/// and when the first answer came, in milliseconds from `started`.
async fn round_read(
    exec: &GitExecutor,
    repo: &Path,
    limit: Option<usize>,
    (since_hours, beside): (Option<usize>, bool),
    started: Instant,
) -> (Vec<discards::Discard>, Option<f64>) {
    let cancel = CancellationToken::new();
    let whole = discards::read_repo(exec, repo, limit, &cancel);
    let Some(hours) = since_hours else {
        return (whole.await.expect("the read"), None);
    };
    let since = now_secs() - hours as i64 * 3_600;
    let first = async {
        let found = discards::read_since(exec, repo, limit, since, &cancel).await;
        (
            found.expect("the first read"),
            started.elapsed().as_secs_f64() * 1e3,
        )
    };
    if !beside {
        return (first.await.0, None);
    }
    let ((_, at), whole) = tokio::join!(first, whole);
    (whole.expect("the read"), Some(at))
}

/// The least and the middle of `values`.
fn least_and_middle(values: &mut [f64]) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    (values[0], values[(values.len() - 1) / 2])
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement for ci/baseline: run by hand against a repository named in the environment"]
#[expect(
    clippy::print_stdout,
    reason = "the measurement's lines are its output"
)]
async fn read() {
    let repo = PathBuf::from(std::env::var_os("_PGG_DISCARDS_REPO").expect("_PGG_DISCARDS_REPO"));
    let limit = knob("_PGG_DISCARDS_LIMIT");
    let rounds = knob("_PGG_DISCARDS_ROUNDS").unwrap_or(5);
    let since_hours = knob("_PGG_DISCARDS_SINCE_HOURS");
    let beside = std::env::var_os("_PGG_DISCARDS_BESIDE").is_some();
    let children = Children::start();
    let (mut wholes, mut cpus, mut firsts) = (Vec::new(), Vec::new(), Vec::new());
    for round in 1..=rounds {
        let clock = Arc::new(Clock::default());
        let exec = GitExecutor::new(crate::support::exec::path_git())
            .without_stock_timeouts()
            .observed(Arc::clone(&clock) as Arc<dyn CommandObserver>, Kept::Asked);
        let cpu_before = children.cpu_ms();
        // waits(measured): the read's own time is the measurement and judges nothing
        let started = Instant::now();
        let (found, first) = round_read(&exec, &repo, limit, (since_hours, beside), started).await;
        let whole = started.elapsed().as_secs_f64() * 1e3;
        let cpu = children
            .cpu_ms()
            .zip(cpu_before)
            .map(|(after, before)| after - before);
        if let Some(to) = std::env::var_os("_PGG_DISCARDS_DUMP") {
            std::fs::write(to, format!("{found:#?}\n")).expect("the entries written out");
        }
        let now = now_secs();
        let runs = clock.runs.lock().unwrap();
        let ms = |at: Instant| at.duration_since(started).as_secs_f64() * 1e3;
        for run in runs.iter() {
            println!(
                "discards_costs round={round} asked_ms={:.1} ended_ms={:.1} waited_ms={} run_ms={} git={}",
                ms(run.asked),
                run.ended.map_or(f64::NAN, ms),
                run.waited_ms,
                run.elapsed_ms,
                run.display,
            );
        }
        println!(
            "discards_costs round={round} {}whole_ms={whole:.1} cpu_ms={} gits={} gits_run_ms={} \
             entries={} last_day={} parts={} lost={}",
            first.map_or(String::new(), |at| format!("first_ms={at:.1} ")),
            cpu.map_or("unread".to_string(), |cpu| format!("{cpu:.0}")),
            runs.len(),
            runs.iter().map(|run| run.elapsed_ms).sum::<u64>(),
            found.len(),
            found.iter().filter(|entry| now - entry.at < 86_400).count(),
            found.iter().map(|entry| entry.parts.len()).sum::<usize>(),
            found.iter().map(|entry| entry.lost().len()).sum::<usize>(),
        );
        wholes.push(whole);
        cpus.extend(cpu);
        firsts.extend(first);
    }
    if !firsts.is_empty() {
        let (least, middle) = least_and_middle(&mut firsts);
        println!(
            "discards_costs rounds={rounds} least_first_ms={least:.1} middle_first_ms={middle:.1}"
        );
    }
    let (least, middle) = least_and_middle(&mut wholes);
    let cpu = if cpus.is_empty() {
        "cpu_ms=unread".to_string()
    } else {
        let (least, middle) = least_and_middle(&mut cpus);
        format!("least_cpu_ms={least:.0} middle_cpu_ms={middle:.0}")
    };
    println!(
        "discards_costs rounds={rounds} least_whole_ms={least:.1} middle_whole_ms={middle:.1} {cpu}"
    );
}

/// Branches moved in the pile: the first is `main`, the next
/// [`WORKTREES`] each out in a linked worktree, the rest in none.
const BRANCHES: usize = 12;
const WORKTREES: usize = 7;
/// Commits of one chain: what a move off its tip leaves no ref reaching.
const CHAIN: usize = 8;
/// Lines the record takes a day, three in ten of them notes of a branch
/// deleted off a chain's tip, the rest copies of thrown-away work.
const RECORDS_A_DAY: usize = 80;

/// A git of the builder's own, in `dir`, by an identity of its own and off
/// this machine's configuration; its reflog lines dated `at`, its stdin
/// `input`. What it printed.
fn git(dir: &Path, at: i64, args: &[&str], input: &[u8]) -> String {
    let mut child = Command::new(crate::support::exec::path_git())
        .current_dir(dir)
        .args(args)
        .envs(crate::support::exec::isolated_env())
        .env("GIT_AUTHOR_NAME", "pile")
        .env("GIT_AUTHOR_EMAIL", "pile@example.invalid")
        .env("GIT_COMMITTER_NAME", "pile")
        .env("GIT_COMMITTER_EMAIL", "pile@example.invalid")
        .env("GIT_COMMITTER_DATE", format!("{at} +0000"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("git started");
    // Small beside a pipe's width but for the import's, which git reads as
    // it comes and answers nothing to until its end.
    child
        .stdin
        .take()
        .expect("the child's stdin")
        .write_all(input)
        .expect("the input taken");
    let out = child.wait_with_output().expect("git ended");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// One `update-ref --stdin` step: a transaction of its own, so a line of
/// its own in the reflog.
fn step(steps: &mut String, reference: &str, to: &str) {
    steps.push_str(&format!("start\nupdate {reference} {to}\ncommit\n"));
}

/// The pile's size, and where it is built.
struct Pile {
    root: PathBuf,
    repo: PathBuf,
    now: i64,
    days: usize,
    cycles: usize,
    tags: usize,
    /// `main`'s own commits, the import's marks 1 to this: long enough for
    /// every tag to stand on a commit of its own.
    main: usize,
}

/// What the import made: each mark's commit, the chains' marks
/// (`chains[branch][day][cycle]`, a chain's tip last) and each day's lines
/// of the record.
struct Made {
    ids: Vec<String>,
    chains: Vec<Vec<Vec<Vec<usize>>>>,
    recorded: Vec<Vec<usize>>,
}

/// A commit off the mark `from`, held by no ref of its own once the import
/// is over; its mark.
fn scratch(stream: &mut String, marks: &mut usize, at: i64, message: &str, from: usize) -> usize {
    *marks += 1;
    stream.push_str(&format!(
        "commit refs/pile/scratch\nmark :{marks}\ncommitter pile <pile@example.invalid> {at} +0000\n\
         data {}\n{message}\nfrom :{from}\n",
        message.len()
    ));
    *marks
}

fn branch_name(branch: usize) -> String {
    if branch == 0 {
        "main".to_string()
    } else {
        format!("seat-{branch}")
    }
}

impl Pile {
    /// The moment the lines of the day `d` days back are dated: within the
    /// last day for `d` = 0.
    fn day(&self, d: usize) -> i64 {
        self.now - d as i64 * 86_400 - 3_600
    }

    /// Where a branch stands between a day's chains, as a mark: `main` on
    /// its own tip every day, the others further back the older the day.
    fn base(&self, branch: usize, d: usize) -> usize {
        if branch == 0 {
            self.main
        } else {
            self.main - d * self.main / (self.days + 1)
        }
    }

    /// `main`'s history, a file in its first commit, and the tags along
    /// it, every other one annotated.
    fn history(&self, stream: &mut String) {
        let oldest = self.day(self.days) - self.main as i64 * 60;
        for at in 0..self.main {
            let message = format!("m{at}");
            stream.push_str(&format!(
                "commit refs/heads/main\nmark :{}\ncommitter pile <pile@example.invalid> {} +0000\n\
                 data {}\n{message}\n",
                at + 1,
                oldest + at as i64 * 60,
                message.len()
            ));
            if at == 0 {
                stream.push_str("M 100644 inline f.txt\ndata 2\n1\n");
            }
            stream.push('\n');
        }
        for tag in 0..self.tags {
            let on = 1 + tag * self.main / self.tags;
            if tag % 2 == 0 {
                stream.push_str(&format!("reset refs/tags/t{tag}\nfrom :{on}\n\n"));
            } else {
                stream.push_str(&format!(
                    "tag t{tag}\nfrom :{on}\ntagger pile <pile@example.invalid> {} +0000\ndata 1\nt\n",
                    self.now
                ));
            }
        }
    }

    /// Every branch's chains, day by day and cycle by cycle, each off the
    /// branch's base of the day.
    fn chains(&self, stream: &mut String, marks: &mut usize) -> Vec<Vec<Vec<Vec<usize>>>> {
        (0..BRANCHES)
            .map(|branch| {
                (0..self.days)
                    .map(|d| {
                        (0..self.cycles)
                            .map(|cycle| {
                                let mut chain: Vec<usize> = Vec::new();
                                for link in 0..CHAIN {
                                    let from =
                                        chain.last().copied().unwrap_or(self.base(branch, d));
                                    let message = format!("b{branch} d{d} c{cycle} l{link}");
                                    chain.push(scratch(stream, marks, self.day(d), &message, from));
                                    stream.push('\n');
                                }
                                chain
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect()
    }

    /// Each day's lines of the record, as `record` writes them: a note of a
    /// branch deleted off a chain's tip, or a copy of work thrown away from
    /// `f.txt` — the stash-shaped commit, on `main`'s tip and the index's.
    fn record(
        &self,
        stream: &mut String,
        marks: &mut usize,
        chains: &[Vec<Vec<Vec<usize>>>],
    ) -> Vec<Vec<usize>> {
        let index = scratch(stream, marks, self.now, "index", self.main);
        stream.push('\n');
        (0..self.days)
            .map(|d| {
                (0..RECORDS_A_DAY)
                    .map(|line| {
                        let nonce = d * RECORDS_A_DAY + line;
                        if line % 10 < 3 {
                            let chain = &chains[1 + line % (BRANCHES - 1)][d][line % self.cycles];
                            let message = format!(
                                "delete branch gone-{nonce}\n\nOperation: delete branch\n\
                                 Branch: gone-{nonce}\nNonce: {nonce}"
                            );
                            let made =
                                scratch(stream, marks, self.day(d), &message, chain[CHAIN - 1]);
                            stream.push('\n');
                            return made;
                        }
                        let message = format!(
                            "discard f.txt\n\nOperation: discard\nWorktree-path: {}\nWorktree: .\n\
                             Branch: main\nNonce: {nonce}",
                            self.repo.display()
                        );
                        let made = scratch(stream, marks, self.day(d), &message, self.main);
                        let work = format!("{nonce}\n");
                        stream.push_str(&format!(
                            "merge :{index}\nM 100644 inline f.txt\ndata {}\n{work}\n",
                            work.len()
                        ));
                        made
                    })
                    .collect()
            })
            .collect()
    }

    /// Everything the pile is made of, in one import.
    fn import(&self) -> Made {
        let mut stream = String::new();
        self.history(&mut stream);
        let mut marks = self.main;
        let chains = self.chains(&mut stream, &mut marks);
        let recorded = self.record(&mut stream, &mut marks, &chains);
        let marks_file = self.root.join("marks");
        let export = format!("--export-marks={}", marks_file.display());
        git(
            &self.repo,
            self.now,
            &["fast-import", "--quiet", &export],
            stream.as_bytes(),
        );
        let mut ids: Vec<String> = vec![String::new(); marks + 1];
        for line in std::fs::read_to_string(&marks_file)
            .expect("the marks")
            .lines()
        {
            let (mark, id) = line.split_once(' ').expect("a mark and its id");
            let mark: usize = mark.trim_start_matches(':').parse().expect("a mark");
            ids[mark] = id.to_string();
        }
        git(
            &self.repo,
            self.now,
            &["update-ref", "-d", "refs/pile/scratch"],
            b"",
        );
        git(
            &self.repo,
            self.now,
            &["reset", "-q", "--hard", "main"],
            b"",
        );
        Made {
            ids,
            chains,
            recorded,
        }
    }

    /// The branches, each where its oldest day starts, the first
    /// [`WORKTREES`] of them out in a worktree beside the repository; where
    /// each branch's lines are written from, by branch.
    fn seats(&self, made: &Made) -> Vec<PathBuf> {
        let mut homes: Vec<PathBuf> = vec![self.repo.clone()];
        let made_at = self.day(self.days);
        for branch in 1..BRANCHES {
            let start = &made.ids[self.base(branch, self.days - 1)];
            let name = branch_name(branch);
            if branch <= WORKTREES {
                let home = self.root.join(format!("wt-{branch}"));
                let path = home.to_string_lossy().into_owned();
                git(
                    &self.repo,
                    made_at,
                    &["worktree", "add", "-q", "-b", &name, &path, start],
                    b"",
                );
                homes.push(home);
            } else {
                git(&self.repo, made_at, &["branch", &name, start], b"");
                homes.push(self.repo.clone());
            }
        }
        homes
    }

    /// The days, oldest first: a day's work climbs each chain a commit at
    /// a time, under a commit's words; then the moves, under a reset's —
    /// onto each chain's tip and back off it, which leaves the chain to no
    /// ref — and the day's lines of the record. A branch out in a worktree
    /// is moved from there, so that worktree's HEAD holds the lines too.
    fn write_days(&self, made: &Made, homes: &[PathBuf]) {
        for d in (0..self.days).rev() {
            for (branch, home) in homes.iter().enumerate() {
                let reference = format!("refs/heads/{}", branch_name(branch));
                let (mut climbs, mut moves) = (String::new(), String::new());
                for chain in &made.chains[branch][d] {
                    for link in chain {
                        step(&mut climbs, &reference, &made.ids[*link]);
                    }
                    step(&mut moves, &reference, &made.ids[chain[CHAIN - 1]]);
                    step(&mut moves, &reference, &made.ids[self.base(branch, d)]);
                }
                let at = self.day(d) + branch as i64;
                git(
                    home,
                    at,
                    &["update-ref", "-m", "commit: work", "--stdin"],
                    climbs.as_bytes(),
                );
                let reset = ["update-ref", "-m", "reset: moving to HEAD~8", "--stdin"];
                git(home, at, &reset, moves.as_bytes());
            }
            let mut lines = String::new();
            for line in &made.recorded[d] {
                step(&mut lines, discards::RECORD_REF, &made.ids[*line]);
            }
            let record = ["update-ref", "--create-reflog", "-m", "recorded", "--stdin"];
            git(&self.repo, self.day(d), &record, lines.as_bytes());
        }
    }
}

#[test]
#[ignore = "builds the repository a measurement reads: run by hand, with a folder named in the environment"]
#[expect(clippy::print_stdout, reason = "the builder's lines are its output")]
fn pile() {
    let named = PathBuf::from(std::env::var_os("_PGG_DISCARDS_PILE").expect("_PGG_DISCARDS_PILE"));
    // Made here or not at all: nobody else's folder is written into.
    std::fs::create_dir(&named).expect("a folder that was not there");
    // Not `canonicalize`: git takes no `\\?\` path.
    let root = std::path::absolute(&named).expect("the folder's path in full");
    let tags = knob("_PGG_PILE_TAGS").unwrap_or(16);
    let pile = Pile {
        repo: root.join("repo"),
        root,
        now: now_secs(),
        days: knob("_PGG_PILE_DAYS").unwrap_or(30),
        cycles: knob("_PGG_PILE_CYCLES").unwrap_or(16),
        tags,
        main: tags.max(5_000),
    };
    git(
        &pile.root,
        pile.now,
        &["init", "-q", "-b", "main", "repo"],
        b"",
    );
    let here = git(&pile.repo, pile.now, &["rev-parse", "--show-toplevel"], b"");
    assert_eq!(
        std::fs::canonicalize(&here).ok(),
        std::fs::canonicalize(&pile.repo).ok(),
        "the builder's gits run in the repository it made"
    );
    let made = pile.import();
    let homes = pile.seats(&made);
    pile.write_days(&made, &homes);
    // As a repository in use stands: its refs packed, its commits indexed.
    git(&pile.repo, pile.now, &["pack-refs", "--all"], b"");
    git(
        &pile.repo,
        pile.now,
        &["commit-graph", "write", "--reachable"],
        b"",
    );
    println!(
        "discards_costs pile repo={} days={} cycles={} tags={} main={} branches={BRANCHES} \
         worktrees={} reflog_lines_of_branches={} unreached_commits={} record_lines={} \
         lines_a_ref_a_day={}",
        pile.repo.display(),
        pile.days,
        pile.cycles,
        pile.tags,
        pile.main,
        WORKTREES + 1,
        BRANCHES * pile.days * pile.cycles * (CHAIN + 2),
        BRANCHES * pile.days * pile.cycles * CHAIN,
        pile.days * RECORDS_A_DAY,
        pile.cycles * (CHAIN + 2),
    );
}
