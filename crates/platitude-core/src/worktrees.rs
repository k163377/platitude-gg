//! Worktrees: the listing (`git worktree list --porcelain -z`) and the
//! writes that add, move and remove one.

use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use crate::Oid;
use crate::error::GitError;
use crate::opstate::{CHERRY_PICK_HEAD, REVERT_HEAD};
use crate::process::{GitCommand, GitExecutor};
use crate::relied_messages;
use crate::repo::{RefStore, RepoInfo, looked_up};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    /// Absolute path of the worktree root (as git prints it).
    pub path: String,
    /// Checked-out branch (short name); `None` when detached or bare.
    pub branch: Option<String>,
    /// HEAD commit id (hex); `None` where it stands on no commit: a bare
    /// entry, and a worktree on a branch with no commits yet — git prints an
    /// all-zero `HEAD` there, which names no object
    /// (`a_worktree_with_no_commits_yet_stands_on_no_commit`).
    pub head_hex: Option<String>,
    pub bare: bool,
    pub detached: bool,
    pub locked: bool,
    /// What `git worktree lock --reason` was given. Empty when unlocked
    /// and when locked without one; `locked` is the flag.
    pub lock_reason: String,
    /// `git worktree prune` would drop this entry: still listed, but the
    /// `.git` it left in its folder is gone, the folder with it or not
    /// (`folder_gone`). Never on a locked one nor on the repository's own,
    /// whose folders git does not look at
    /// (`git_lists_a_locked_worktree_whose_folder_is_gone`).
    pub prunable: bool,
    /// The folder of a prunable entry is gone too; `false` where it stands
    /// without its `.git`, which git lists in the same words.
    pub folder_gone: bool,
    /// Why git would drop it, in git's own words (`gitdir file points to
    /// non-existent location`). Empty when `prunable` is false.
    pub prune_reason: String,
    /// The repository's own worktree. git has no attribute for it:
    /// the listing opens on it wherever it is run from (git-worktree(1)).
    /// A bare repository's bare entry takes that place and is still the
    /// main one; the caller drops it for having no working tree.
    pub main: bool,
    /// The branch a rebase or bisect standing in this worktree is about,
    /// and which of the two ([`kept_at`]): listed `detached`, yet
    /// git keeps the branch to this worktree as if it were checked out
    /// (`worktree add`, `switch` and `branch -d` elsewhere say `is already
    /// used by worktree at`) — and turns a rename of it down from any
    /// worktree, the stopped one included (builtin/branch.c
    /// `reject_rebase_or_bisect_branch`; a branch merely checked out is
    /// renamed, HEAD with it). So the name box turns it down before the press
    /// (`NavSectionModel.heldByOperation`), and `note_worktree_holders` and
    /// nav's `worktree_with` count it as checked out. A bisect is detached
    /// only once it checks out a midpoint: with none between good and bad it
    /// stays on the branch. `None` elsewhere. Net:
    /// `a_branch_a_stopped_rebase_or_bisect_holds_is_named_by_the_listing`.
    pub kept: Option<KeptBranch>,
    /// An operation stands in this detached worktree: a merge, rebase, cherry-pick,
    /// revert or bisect stopped there, read off its git directory's markers
    /// ([`crate::opstate::detect_at`]) and, for the two a reftable shows in no
    /// file, out of the reftable — by [`load_in`] alone, which the readers of
    /// this ask. git takes no `switch` there meanwhile (a bisect's moves the
    /// worktree off under it), so a road in makes no branch there. `false`
    /// elsewhere, and for a worktree on a branch.
    pub stopped: bool,
}

impl WorktreeEntry {
    /// Whether its git directory is read for what stands in it: on no
    /// branch, with a folder to read it through.
    fn read_for_operations(&self) -> bool {
        self.detached && !self.bare && !self.prunable
    }
}

/// A branch an operation standing in a worktree keeps to it
/// ([`WorktreeEntry::kept`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptBranch {
    pub branch: String,
    pub by: Keeper,
}

/// What keeps a branch to a worktree listed `detached` ([`KeptBranch`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keeper {
    Rebase,
    Bisect,
}

impl Keeper {
    /// The word the screen branches on.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rebase => "rebase",
            Self::Bisect => "bisect",
        }
    }

    /// The kind [`Self::as_str`] names; `None` for any other word.
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        [Self::Rebase, Self::Bisect]
            .into_iter()
            .find(|by| by.as_str() == word)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("malformed worktree list output")]
pub struct WorktreeParseError;

/// Parses `--porcelain -z` output: NUL-terminated attribute lines, an
/// empty line between entries. Unknown attributes are ignored (forward
/// compatibility).
pub fn parse_worktrees(bytes: &[u8]) -> Result<Vec<WorktreeEntry>, WorktreeParseError> {
    let mut out = Vec::new();
    let mut cur: Option<WorktreeEntry> = None;
    for token in bytes.split(|b| *b == 0) {
        if token.is_empty() {
            if let Some(entry) = cur.take() {
                out.push(entry);
            }
            continue;
        }
        let line = String::from_utf8_lossy(token);
        if let Some(path) = line.strip_prefix("worktree ") {
            if let Some(entry) = cur.take() {
                out.push(entry);
            }
            cur = Some(WorktreeEntry {
                path: path.to_string(),
                // After the push above: no closed entry means this is the
                // first.
                main: out.is_empty(),
                branch: None,
                head_hex: None,
                bare: false,
                detached: false,
                locked: false,
                lock_reason: String::new(),
                prunable: false,
                folder_gone: false,
                prune_reason: String::new(),
                kept: None,
                stopped: false,
            });
            continue;
        }
        let Some(entry) = cur.as_mut() else {
            return Err(WorktreeParseError);
        };
        if let Some(head) = line.strip_prefix("HEAD ") {
            let head = head.trim();
            entry.head_hex = (!head.bytes().all(|b| b == b'0')).then(|| head.to_string());
        } else if let Some(branch) = line.strip_prefix("branch ") {
            let branch = branch.trim();
            entry.branch = Some(branch.trim_prefix("refs/heads/").to_string());
        } else if line.as_ref() == "bare" {
            entry.bare = true;
        } else if line.as_ref() == "detached" {
            entry.detached = true;
        } else if let Some(reason) = annotation(&line, "locked") {
            entry.locked = true;
            entry.lock_reason = reason.to_string();
        } else if let Some(reason) = annotation(&line, "prunable") {
            entry.prunable = true;
            entry.prune_reason = reason.to_string();
        }
    }
    if let Some(entry) = cur.take() {
        out.push(entry);
    }
    Ok(out)
}

/// A flag line that may carry a reason (`locked`, `prunable`): `Some("")`
/// for the bare word, `Some(reason)` with one, `None` otherwise. The word
/// has to end there: a future `lockedsomething` is another attribute.
fn annotation<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    if line == word {
        return Some("");
    }
    line.strip_prefix(word)
        .and_then(|rest| rest.strip_prefix(' '))
        .map(str::trim)
}

/// The listing, with what files tell of each entry beside git's own words
/// (`kept`, `folder_gone`, and `stopped` as far as they go).
pub async fn load(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<WorktreeEntry>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["worktree", "list", "--porcelain", "-z"]);
    let out = executor.run(cmd, cancel).await?;
    let mut entries = parse_worktrees(&out.stdout).map_err(|e| GitError::UnexpectedOutput {
        command: "git worktree list".to_string(),
        message: e.to_string(),
    })?;
    let common = match entries.iter().find(|entry| entry.main) {
        Some(own) => crate::repo::git_dir_listed_at(Path::new(&own.path)).await,
        None => return Ok(entries),
    };
    for entry in entries
        .iter_mut()
        .filter(|entry| entry.read_for_operations())
    {
        // What is stopped in a repository put in the folder keeps no branch of
        // this one.
        let path = Path::new(&entry.path);
        if crate::repo::is_worktree_of(&common, path).await != Some(true) {
            continue;
        }
        let git_dir = crate::repo::git_dir_listed_at(path).await;
        entry.kept = kept_at(&git_dir);
        entry.stopped = crate::opstate::detect_at(&git_dir).any();
    }
    for entry in entries.iter_mut().filter(|entry| entry.prunable) {
        entry.folder_gone = !crate::repo::folder_stands(Path::new(&entry.path)).await;
    }
    Ok(entries)
}

/// The listing of the opened `repo`: [`load`], and the cherry-picks and
/// reverts a reftable shows in no file (`crate::opstate`) asked of git.
pub async fn load_in(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<Vec<WorktreeEntry>, GitError> {
    let mut entries = load(executor, &repo.workdir, cancel).await?;
    if repo.ref_store == RefStore::Reftable {
        stopped_in_the_tables(&mut entries, executor, &repo.workdir, cancel).await?;
    }
    Ok(entries)
}

/// Marks `stopped` each worktree whose `CHERRY_PICK_HEAD` or `REVERT_HEAD`
/// stands in the reftable: one `cat-file` for them all, none where the files
/// answered for every one. It names them as `worktrees/<id>/…` and
/// `main-worktree/…` (git-worktree(1) §REFS) and runs in `workdir`, never in
/// the worktree asked of: Windows deletes and renames no folder a git stands
/// in, and no removal or move waits this read out (`session::folders`).
async fn stopped_in_the_tables(
    entries: &mut [WorktreeEntry],
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let mut asked = Vec::new();
    let mut names = String::new();
    for entry in entries
        .iter_mut()
        .filter(|entry| entry.read_for_operations() && !entry.stopped)
    {
        let refs = if entry.main {
            "main-worktree".to_string()
        } else {
            let git_dir = crate::repo::git_dir_of(Path::new(&entry.path)).await;
            let Some(id) = git_dir.as_deref().and_then(Path::file_name) else {
                continue;
            };
            format!("worktrees/{}", id.to_string_lossy())
        };
        names.push_str(&format!(
            "{refs}/{CHERRY_PICK_HEAD}\n{refs}/{REVERT_HEAD}\n"
        ));
        asked.push(entry);
    }
    if asked.is_empty() {
        return Ok(());
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["cat-file", "--batch-check"])
        .input(names);
    let out = executor.run(cmd, cancel).await?;
    // A line a name, in order: the commit's id first, or the name back.
    let text = out.stdout_utf8();
    let standing: Vec<bool> = text
        .lines()
        .map(|line| Oid::from_hex_str(line.split(' ').next().unwrap_or_default()).is_ok())
        .collect();
    for (entry, its) in asked.into_iter().zip(standing.chunks(2)) {
        entry.stopped = its.contains(&true);
    }
    Ok(())
}

/// The branch a rebase or bisect standing in the worktree whose own git
/// directory is `git_dir` is about, read off the files git keeps for it:
/// `rebase-merge/head-name` / `rebase-apply/head-name` (a full ref), and
/// `BISECT_START` beside `BISECT_LOG` (a short name, or a commit where the
/// bisect started detached). What git's own `is_shared_symref` reads before
/// refusing the branch to any other worktree — the listing only says
/// `detached` — and what `git branch` lists HEAD as (`(no branch, rebasing
/// main)`).
///
/// Plain file reads, a few per detached worktree: no git process. `None`
/// where nothing stands.
pub fn kept_at(git_dir: &Path) -> Option<KeptBranch> {
    let read = |name: &str| {
        std::fs::read_to_string(git_dir.join(name))
            .ok()
            .map(|text| text.trim().to_string())
    };
    let kept = |branch: &str, by| KeptBranch {
        branch: branch.to_string(),
        by,
    };
    for head_name in ["rebase-merge/head-name", "rebase-apply/head-name"] {
        if let Some(branch) = read(head_name)
            .as_deref()
            .and_then(|full| full.strip_prefix("refs/heads/"))
        {
            return Some(kept(branch, Keeper::Rebase));
        }
    }
    if !git_dir.join("BISECT_LOG").exists() {
        return None;
    }
    let start = read("BISECT_START")?;
    let branch = start.trim_prefix("refs/heads/");
    let detached = branch.len() >= 40 && branch.bytes().all(|b| b.is_ascii_hexdigit());
    (!branch.is_empty() && !detached && !branch.starts_with("refs/"))
        .then(|| kept(branch, Keeper::Bisect))
}

/// What a new worktree is made to stand on. Always a branch: every
/// road into one from the screen lands on a branch, as a move does
/// (デザイン規約 §ブランチ・コミットへの移動「この GUI の行き先は必ずブランチ」).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorktreeOn {
    /// A branch made for it at `start` (`-b`) — the commit, tag or ref the
    /// menu was opened on.
    NewBranch { name: String, start: String },
    /// A local branch no worktree has out.
    Branch(String),
    /// A remote branch's local one, made at the commit its row showed
    /// (`at`, `-b`) and set to track `reading` once the worktree stands, as
    /// a `switch` makes one ([`crate::branch::CheckoutTarget::Create`]).
    Tracking {
        local: String,
        at: crate::Oid,
        reading: crate::remote::TrackingRef,
    },
}

/// `git worktree add`: a new folder at `path` with `on` checked out in it.
/// `name` is the worktree as the screen names it (its folder), which a
/// refusal's heading is written from.
///
/// Unforced, so git keeps everything it refuses for — a folder already
/// there, a branch another worktree has out, a name taken or malformed. The
/// menus answer those before the press; what reaches git anyway is a
/// report ([`crate::report::worktree_not_added`]).
///
/// A folder holding something is turned down here, before git: git makes
/// the `-b` branch first and only then looks at the folder, so its own
/// refusal leaves the branch behind (the minimum and 2.55 alike:
/// `git_makes_the_branch_before_it_turns_the_folder_down`). A path still
/// listed for a worktree whose folder is gone is turned down by git after
/// the branch too (`git_makes_the_branch_before_it_turns_a_listed_place_down`);
/// the screen answers that one before the press.
///
/// So is a folder of a name this system does not take ([`Disk::refuses`]),
/// which the menus answer before the press too: git makes no worktree
/// there — its record's folder under `.git/worktrees` takes the same name
/// first —, but leaves the `-b` branch behind
/// (`git_makes_the_branch_before_windows_turns_the_folder_down`).
///
/// So is a `-b` name opening with `-`, which the name box never sends
/// (`ref_name::refusal`): git hands the name to its own `git branch`
/// with nothing to end the options before it, and it runs as one (`-m`
/// renames the branch out here:
/// `git_hands_a_dash_led_name_to_its_branch_as_an_option`).
///
/// `--quiet` reaches the checkout's own `reset`, whose progress git
/// writes to the pipe too once it runs past two seconds — ahead of any
/// refusal after it (`a_slow_checkout_says_nothing_before_a_refusal`).
///
/// A non-zero answer is read against what git recorded and left: a
/// `post-checkout` hook that ended non-zero in its trace failed over a
/// worktree git made and kept ([`crate::report::worktree_hook_failed`]).
/// Otherwise a `-b` branch there now was git's — made before it turned the
/// rest down; the branch's own refusal (its name taken since) ends the
/// command with 255 before anything else.
pub async fn add(
    executor: &GitExecutor,
    workdir: &Path,
    path: &str,
    on: &WorktreeOn,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let made = match on {
        WorktreeOn::NewBranch { name, .. } | WorktreeOn::Tracking { local: name, .. } => Some(name),
        WorktreeOn::Branch(_) => None,
    };
    if let Some(made) = made.filter(|made| crate::branch::reads_as_option(made)) {
        return Err(GitError::Rejected {
            message: format!("'{made}' opens with '-', which git would read as an option"),
        });
    }
    let leaf = Path::new(path).file_name().and_then(|leaf| leaf.to_str());
    if leaf.is_some_and(|leaf| Disk::HERE.refuses(leaf).is_some()) {
        return Err(GitError::Rejected {
            message: format!("'{path}' is not a folder this system can hold"),
        });
    }
    let place = PathBuf::from(path);
    if !looked_up("git worktree add", move || folder_free(&place)).await? {
        return Err(crate::report::worktree_folder_taken(name, path));
    }
    let cmd = GitCommand::new()
        .cwd(workdir)
        .traced()
        .args(["worktree", "add", "--quiet"]);
    let cmd = match on {
        WorktreeOn::NewBranch { name, start } => cmd.args(["-b", name.as_str(), "--", path, start]),
        WorktreeOn::Branch(branch) => cmd.args(["--", path, branch.as_str()]),
        WorktreeOn::Tracking { local, at, .. } => cmd
            .args(["--no-track", "-b", local.as_str(), "--", path])
            .arg(at.to_hex()),
    };
    let command = cmd.describe();
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code == 0 {
        return Ok(());
    }
    // git runs the hook only once the worktree is whole, and keeps it over
    // the hook's no (builtin/worktree.c, the minimum to 2.55); its trace has
    // the hook's end — a worktree left behind by a take-back that failed is
    // no hook's.
    if out.trace.hook_failed(&["post-checkout"]) {
        return Err(crate::report::worktree_hook_failed(name, command, &out));
    }
    // A read that fails here answers "none left": git's refusal is the
    // answer to report, not this read's failure.
    let left = match made {
        Some(made) if out.code != BRANCH_REFUSED => {
            crate::branch::has_branch(executor, workdir, made, cancel)
                .await
                .is_ok_and(|there| there)
                .then_some(made.as_str())
        }
        _ => None,
    };
    Err(crate::report::worktree_not_added(name, command, &out, left))
}

/// The code `worktree add` ends with where its own `git branch` for `-b`
/// failed: the child's failure returns -1 from the command
/// (builtin/worktree.c `add`, the minimum to 2.55).
const BRANCH_REFUSED: i32 = 255;

/// The folder every worktree made here lives in: beside the
/// repository's own worktree `main`, of the repository's name with `.worktrees`
/// after it (git's paths, `/` throughout). Not `<repo>-<branch>` beside the
/// repository: the screen calls a worktree by its folder, and every such name
/// would open with the repository's. `None` for a `main` with no parent.
#[must_use]
pub fn worktrees_folder(main: &str) -> Option<String> {
    match main.trim_end_matches('/').rsplit_once('/') {
        Some((parent, repo)) if !repo.is_empty() => Some(format!("{parent}/{repo}.worktrees")),
        _ => None,
    }
}

/// Where a new worktree for `branch` goes: in `worktrees_folder`, as the
/// branch's name with each `/` a `-` — so the folder a worktree is named by on
/// screen spells its whole branch. Empty for a `main` with no parent or a
/// branch with no name.
#[must_use]
pub fn new_worktree_path(main: &str, branch: &str) -> String {
    let folder = branch.replace('/', "-");
    match worktrees_folder(main) {
        Some(root) if !folder.is_empty() => format!("{root}/{folder}"),
        _ => String::new(),
    }
}

/// Whether git would make a worktree at `path`: nothing there, or a folder
/// with nothing in it (git-worktree(1) takes either). A file, or a folder
/// that cannot be read, is taken.
#[must_use]
pub fn folder_free(path: &Path) -> bool {
    match std::fs::read_dir(path) {
        Ok(mut entries) => entries.next().is_none(),
        Err(err) => err.kind() == std::io::ErrorKind::NotFound,
    }
}

/// `git worktree remove -- <path>`: the folder and git's record of it. The
/// branch it had out stays. `name` is the worktree as the screen names it,
/// which a refusal's heading is written from.
///
/// Unforced, so git keeps what it refuses for (uncommitted changes, a
/// lock — which one `-f` does not pass either, it takes `-f -f` —
/// submodules); ignored files go with the folder uncounted
/// (git-worktree(1)), and a worktree whose folder is gone loses its record
/// alone. Every refusal is a report
/// ([`crate::report::worktree_not_removed`]) but one: a worktree git does
/// not know — removed elsewhere since the menu opened — is gone as asked.
/// Run from inside the worktree it removes, git stops part-way, so the
/// card greys the row of the worktree the tab stands in
/// (`menu::Why::ShownHere`).
pub async fn remove(
    executor: &GitExecutor,
    workdir: &Path,
    path: &str,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["worktree", "remove", "--", path]);
    let command = cmd.describe();
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code == 0 {
        return Ok(());
    }
    let said = out.stderr_utf8();
    if out.code == 128 && names_no_worktree(&said, path) {
        return Ok(());
    }
    Err(crate::report::worktree_not_removed(
        name,
        command,
        &out,
        relied_messages::WORKTREE_LOCKED.found_in(&said),
    ))
}

/// Whether git said it knows no worktree at `path`, the one it was handed:
/// a line of its own, whole. git writes a folder's name and a lock's reason
/// into its other refusals, where either may hold these words, and a
/// refusal taken for this answer would report a worktree still standing as
/// gone.
///
/// git spells the path as it was handed it, but for a control character
/// (`?`, usage.c) and, on macOS, a decomposed letter (composed,
/// `precompose_argv_prefix`): such a path reads as a refusal, the safe side.
fn names_no_worktree(said: &str, path: &str) -> bool {
    let lead = relied_messages::FATAL_LEAD.text();
    let words = relied_messages::NOT_A_WORKTREE.text();
    let whole = format!("{lead}'{path}{words}");
    said.lines().any(|line| line == whole)
}

/// Where the worktree at `from` goes when its folder is renamed `name`:
/// beside where it stands, in the same parent (git's paths, `/` throughout).
/// Only the name changes (user decision — ask before changing): a worktree
/// made outside `worktrees_folder` is renamed where it is, never moved in.
/// Empty for a `from` with no parent.
#[must_use]
pub fn renamed_worktree_path(from: &str, name: &str) -> String {
    match from.trim_end_matches('/').rsplit_once('/') {
        Some((parent, _)) => format!("{parent}/{name}"),
        None => String::new(),
    }
}

/// Whether `name` is one folder's name: not empty, not `.` or `..`, and no
/// separator that would make it a path to somewhere else — `\` too, on
/// every disk, since the screen spells every path with `/`. What one system
/// keeps out of a name beyond that is [`Disk::refuses`].
#[must_use]
pub fn is_folder_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\'])
}

/// Whose rules a folder's name answers to beyond [`is_folder_name`]: Windows
/// keeps characters, device names and a name's last letter for itself; Linux
/// and macOS take anything else. Each system's own rules only (user
/// decision — ask before changing): a name Windows refuses is not refused
/// on Linux or macOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disk {
    Windows,
    Posix,
}

/// What Windows keeps out of a folder's name, as `git worktree move` meets it;
/// `git worktree add` makes no worktree under any of them ([`add`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskRefusal {
    /// One of `< > : " | ? *`: git answers `Invalid argument` and nothing moves.
    Character(char),
    /// A device's name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`),
    /// with an extension or without: git moves the folder to a name only a
    /// `\\?\` path reaches, cannot write the worktree's `.git` there, and
    /// leaves the worktree broken (`NUL` it turns down outright).
    Device,
    /// A dot or a space at the end, which Windows drops: the folder would land
    /// under another name than the one asked for.
    Trailing(char),
}

impl Disk {
    /// The rules of the system this runs on.
    pub const HERE: Self = if cfg!(windows) {
        Self::Windows
    } else {
        Self::Posix
    };

    /// What this system keeps out of `name`, a name [`is_folder_name`]
    /// answered; `None` where it takes it. Asked before the press (the
    /// `taken` of a rename's place and of a new worktree's) and again before
    /// git runs ([`check_move`], [`add`] — only a test on Windows sees them
    /// ask). The verbs pair an
    /// `Arg::IsOnWindows` row with the same argument's row for the other
    /// systems.
    #[must_use]
    pub fn refuses(self, name: &str) -> Option<DiskRefusal> {
        if self == Self::Posix {
            return None;
        }
        if let Some(c) = name.chars().find(|c| "<>:\"|?*".contains(*c)) {
            return Some(DiskRefusal::Character(c));
        }
        let stem = name.split('.').next().unwrap_or_default();
        let numbered = |prefix: &str| {
            stem.len() == 4
                && stem
                    .get(..3)
                    .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
                && matches!(stem.as_bytes().get(3), Some(b'1'..=b'9'))
        };
        if ["CON", "PRN", "AUX", "NUL"]
            .iter()
            .any(|device| stem.eq_ignore_ascii_case(device))
            || numbered("COM")
            || numbered("LPT")
        {
            return Some(DiskRefusal::Device);
        }
        name.chars()
            .last()
            .filter(|c| matches!(c, '.' | ' '))
            .map(DiskRefusal::Trailing)
    }
}

/// Whether nothing at all is at `path` — a file, a folder, an empty one, a
/// link. `git worktree move` moves into a folder that is there instead of
/// refusing it, so anything there is in the way. A path that cannot be
/// looked at is taken.
#[must_use]
pub fn path_free(path: &Path) -> bool {
    matches!(std::fs::symlink_metadata(path), Err(err) if err.kind() == std::io::ErrorKind::NotFound)
}

/// What [`move_to`] turns down before git runs.
async fn check_move(from: &str, to: &str, name: &str) -> Result<(), GitError> {
    let leaf = to
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    // Never sent by the name box, which turns such a name down as it is typed —
    // one Windows keeps for itself too, which would leave the worktree broken.
    if !is_folder_name(leaf)
        || Disk::HERE.refuses(leaf).is_some()
        || renamed_worktree_path(from, leaf) != to
    {
        return Err(GitError::Rejected {
            message: format!("'{to}' is not a folder beside '{from}'"),
        });
    }
    let place = PathBuf::from(to);
    if !looked_up("git worktree move", move || path_free(&place)).await? {
        return Err(crate::report::worktree_rename_refused(
            name,
            format!("'{to}' already exists"),
        ));
    }
    Ok(())
}

/// `git worktree move -- <from> <to>`: the worktree's folder renamed, its
/// branch, HEAD and changes going with it. `name` is the worktree as the
/// screen names it (its folder now), which a refusal's heading is written
/// from. `cwd` is where git runs: anywhere in the repository but the
/// worktree being moved, whose folder Windows will not rename while a
/// process stands in it.
///
/// Turned down here, before git: a `to` that is not one folder in `from`'s
/// parent, and anything already at `to` — git moves into a folder that is
/// there, empty or not, and would put the worktree inside it (a file there
/// it refuses, `already exists`) ([`crate::report::worktree_rename_refused`]).
/// A rename that changes only the letter case is the same on a disk that
/// ignores case: the folder itself is there (the box says `Only the letter
/// case differs` before the press).
///
/// Unforced, so git keeps everything else it refuses for: the repository's
/// own worktree, a lock, submodules with contents, a folder that is gone,
/// and a path still listed for another worktree
/// ([`crate::report::worktree_not_renamed`]). The boxes answer only the
/// folder's name, what the system takes, a free place and the other
/// worktrees' records; the rest is git's, its words in the log. Measured in
/// `tests/it/worktree_move.rs`: the same answers on 2.55 on Windows and the
/// minimum 2.43 on Linux.
pub async fn move_to(
    executor: &GitExecutor,
    cwd: &Path,
    from: &str,
    to: &str,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    check_move(from, to, name).await?;
    let cmd = GitCommand::new()
        .cwd(cwd)
        .args(["worktree", "move", "--", from, to]);
    let command = cmd.describe();
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(()),
        _ => Err(crate::report::worktree_not_renamed(name, command, &out)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;
    use crate::report::ReportKind;

    fn z(lines: &[&str]) -> Vec<u8> {
        let mut v = Vec::new();
        for l in lines {
            v.extend_from_slice(l.as_bytes());
            v.push(0);
        }
        v
    }

    #[test]
    fn parses_main_linked_and_detached() {
        let bytes = z(&[
            "worktree C:/repo",
            "HEAD 1111111111111111111111111111111111111111",
            "branch refs/heads/main",
            "",
            "worktree C:/repo/.claude/worktrees/worktree-1",
            "HEAD 2222222222222222222222222222222222222222",
            "detached",
            "",
        ]);
        let list = parse_worktrees(&bytes).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].path, "C:/repo");
        assert_eq!(list[0].branch.as_deref(), Some("main"));
        assert!(!list[0].detached);
        assert!(list[1].detached);
        assert_eq!(list[1].branch, None);
    }

    /// Every entry but the first answers no, the bare one included.
    #[test]
    fn the_entry_git_opens_the_listing_with_is_the_main_worktree() {
        let bytes = z(&[
            "worktree C:/repo",
            "HEAD 1111111111111111111111111111111111111111",
            "branch refs/heads/main",
            "",
            "worktree C:/repo/../topic",
            "HEAD 2222222222222222222222222222222222222222",
            "branch refs/heads/feature/topic-a",
            "",
        ]);
        let list = parse_worktrees(&bytes).unwrap();
        assert!(list[0].main);
        assert!(!list[1].main);

        let bare = z(&[
            "worktree /srv/repo.git",
            "bare",
            "",
            "worktree /srv/worktree",
            "",
        ]);
        let list = parse_worktrees(&bare).unwrap();
        assert!(list[0].main && list[0].bare);
        assert!(!list[1].main);
    }

    #[test]
    fn parses_bare_and_locked() {
        let bytes = z(&[
            "worktree /srv/repo.git",
            "bare",
            "",
            "worktree /srv/worktree",
            "HEAD 3333333333333333333333333333333333333333",
            "branch refs/heads/dev",
            "locked reason text",
            "",
        ]);
        let list = parse_worktrees(&bytes).unwrap();
        assert!(list[0].bare);
        assert!(list[1].locked);
        assert_eq!(list[1].lock_reason, "reason text");
        assert_eq!(list[1].branch.as_deref(), Some("dev"));
    }

    /// Copied off a real listing (git 2.55.0.windows.3).
    #[test]
    fn parses_every_state_of_a_real_listing() {
        let bytes = z(&[
            "worktree C:/tmp/worktree-probe/main",
            "HEAD 8cd5289c16c24ae01dd41d6a1a4afec20f6ba99d",
            "branch refs/heads/master",
            "",
            "worktree C:/tmp/worktree-probe/worktree-det",
            "HEAD 8cd5289c16c24ae01dd41d6a1a4afec20f6ba99d",
            "detached",
            "",
            "worktree C:/tmp/worktree-probe/worktree-gone",
            "HEAD 8cd5289c16c24ae01dd41d6a1a4afec20f6ba99d",
            "branch refs/heads/gone",
            "prunable gitdir file points to non-existent location",
            "",
            "worktree C:/tmp/worktree-probe/worktree-lock",
            "HEAD 8cd5289c16c24ae01dd41d6a1a4afec20f6ba99d",
            "branch refs/heads/locked",
            "locked seat held by claude",
            "",
            "worktree C:/tmp/worktree-probe/worktree-lock2",
            "HEAD 8cd5289c16c24ae01dd41d6a1a4afec20f6ba99d",
            "branch refs/heads/locked2",
            "locked",
            "",
        ]);
        let list = parse_worktrees(&bytes).unwrap();
        assert_eq!(list.len(), 5);
        assert!(!list[0].locked && !list[0].prunable && !list[0].detached);
        assert!(list[1].detached);
        assert!(list[2].prunable);
        assert_eq!(
            list[2].prune_reason,
            "gitdir file points to non-existent location"
        );
        assert!(!list[2].locked);
        assert!(list[3].locked);
        assert_eq!(list[3].lock_reason, "seat held by claude");
        // Locked without a reason: flag on, no words (a row would
        // otherwise draw `Locked —` with nothing after it).
        assert!(list[4].locked);
        assert_eq!(list[4].lock_reason, "");
    }

    #[test]
    fn an_attribute_that_only_starts_like_a_flag_is_ignored() {
        let bytes = z(&[
            "worktree /srv/worktree",
            "HEAD 3333333333333333333333333333333333333333",
            "lockedness whatever",
            "prunableness whatever",
            "",
        ]);
        let list = parse_worktrees(&bytes).unwrap();
        assert!(!list[0].locked);
        assert!(!list[0].prunable);
    }

    #[test]
    fn a_new_worktree_goes_under_the_repositorys_worktrees_folder_by_its_branch() {
        assert_eq!(
            new_worktree_path("C:/work/platitude-gg", "feature/login"),
            "C:/work/platitude-gg.worktrees/feature-login"
        );
        assert_eq!(
            new_worktree_path("/srv/repo/", "fix"),
            "/srv/repo.worktrees/fix"
        );
        assert_eq!(new_worktree_path("C:/repo", "x"), "C:/repo.worktrees/x");
    }

    #[test]
    fn no_place_without_a_parent_or_a_name() {
        assert_eq!(new_worktree_path("repo", "x"), "");
        assert_eq!(worktrees_folder("repo"), None);
        assert_eq!(worktrees_folder("C:/"), None, "a drive's root");
        assert_eq!(worktrees_folder("/"), None, "the root everywhere else");
        assert_eq!(new_worktree_path("C:/work/repo", ""), "");
        assert_eq!(
            worktrees_folder("C:/work/repo").as_deref(),
            Some("C:/work/repo.worktrees")
        );
    }

    #[test]
    fn a_renamed_worktree_stays_in_its_parent() {
        assert_eq!(
            renamed_worktree_path("C:/work/repo.worktrees/old", "feature-x"),
            "C:/work/repo.worktrees/feature-x"
        );
        assert_eq!(
            renamed_worktree_path("/srv/repo/.claude/worktrees/a/", "b"),
            "/srv/repo/.claude/worktrees/b"
        );
        assert_eq!(renamed_worktree_path("loose", "x"), "");
    }

    #[test]
    fn a_folder_name_is_one_folder() {
        assert!(is_folder_name("feature-x"));
        assert!(is_folder_name(".hidden"));
        assert!(is_folder_name("-dash"));
        for not in ["", ".", "..", "a/b", "a\\b", "../out"] {
            assert!(!is_folder_name(not), "{not:?}");
        }
    }

    /// Windows keeps its characters, its devices' names — an extension does not
    /// free one, a longer name is not one — and a name's trailing dot or space;
    /// Linux and macOS take every one of them.
    #[test]
    fn windows_keeps_what_the_others_take() {
        use DiskRefusal::{Character, Device, Trailing};
        let kept = [
            ("a<b", Character('<')),
            ("a>b", Character('>')),
            ("a:b", Character(':')),
            ("a\"b", Character('"')),
            ("a|b", Character('|')),
            ("why?", Character('?')),
            ("a*b", Character('*')),
            ("CON", Device),
            ("con.txt", Device),
            ("Nul", Device),
            ("aux", Device),
            ("prn.tar.gz", Device),
            ("COM1", Device),
            ("lpt9.log", Device),
            ("dot.", Trailing('.')),
            ("space ", Trailing(' ')),
        ];
        for (name, why) in kept {
            assert_eq!(Disk::Windows.refuses(name), Some(why), "{name:?}");
            assert_eq!(Disk::Posix.refuses(name), None, "{name:?}");
        }
        for taken in [
            "conx",
            "COM0",
            "com10",
            "lpt",
            "a.con",
            "ノート",
            "éé",
            "x.y",
        ] {
            assert_eq!(Disk::Windows.refuses(taken), None, "{taken:?}");
        }
    }

    /// A path beside this crate's `Cargo.toml` that nothing is at, as git
    /// spells one.
    fn free_place() -> String {
        refusing::nowhere()
            .with_file_name("no-such-folder")
            .to_string_lossy()
            .replace('\\', "/")
    }

    /// On both roads that make a `-b` branch: git would run the name as an
    /// option of its own `git branch` ([`add`]).
    #[tokio::test]
    async fn a_dash_led_branch_name_is_turned_down_before_git() {
        for on in [
            WorktreeOn::NewBranch {
                name: "-m".to_string(),
                start: "0123abcd".to_string(),
            },
            WorktreeOn::Tracking {
                local: "-m".to_string(),
                at: crate::Oid::from_hex_str(&"1".repeat(40)).unwrap(),
                reading: crate::remote::TrackingRef::listed("origin/main"),
            },
        ] {
            let (exec, asked) = refusing::git();
            let err = add(
                &exec,
                &refusing::nowhere(),
                &free_place(),
                &on,
                "dashed",
                &CancellationToken::new(),
            )
            .await
            .expect_err("git would take the name for an option");
            assert!(matches!(err, GitError::Rejected { .. }), "{on:?}: {err}");
            assert_eq!(asked.count(), 0, "{on:?}: {:?}", asked.displays());
        }
    }

    /// A folder that holds something, and a file: git would look only once
    /// the `-b` branch was made ([`add`]).
    #[tokio::test]
    async fn a_place_holding_something_is_turned_down_before_git() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        for taken in [folder, &refusing::nowhere()] {
            let (exec, asked) = refusing::git();
            let err = add(
                &exec,
                &refusing::nowhere(),
                &taken.to_string_lossy(),
                &WorktreeOn::NewBranch {
                    name: "occ".to_string(),
                    start: "0123abcd".to_string(),
                },
                "occupied",
                &CancellationToken::new(),
            )
            .await
            .expect_err("nothing goes where something is");
            let report = err.report().expect("a refusal is a report");
            assert_eq!(report.kind, ReportKind::WorktreeFolderTaken, "{taken:?}");
            assert_eq!(report.name, "occupied");
            assert!(report.fact.is_empty(), "the screen writes the reason");
            assert_eq!(asked.count(), 0, "{taken:?}: {:?}", asked.displays());
        }
    }

    #[test]
    fn a_new_worktrees_place_is_looked_at_off_the_runtime_s_workers() {
        let (exec, asked) = refusing::git();
        let here = refusing::nowhere();
        let on = WorktreeOn::Branch("occ".to_string());
        let taken = here.to_string_lossy();
        let cancel = CancellationToken::new();
        let adding = add(&exec, &here, &taken, &on, "occupied", &cancel);
        let answer = crate::wait::answered_off_the_workers("the new place", adding);
        let refused = answer.expect_err("nothing goes where something is");
        let report = refused.report().expect("a refusal is a report");
        assert_eq!(report.kind, ReportKind::WorktreeFolderTaken);
        assert_eq!(asked.count(), 0, "{:?}", asked.displays());
    }

    /// Asked of git, it would leave the `-b` branch behind ([`add`]).
    #[cfg(windows)]
    #[tokio::test]
    async fn a_folder_windows_keeps_is_turned_down_before_git() {
        for name in ["con", "a|b"] {
            let (exec, asked) = refusing::git();
            let err = add(
                &exec,
                &refusing::nowhere(),
                &renamed_worktree_path(&free_place(), name),
                &WorktreeOn::NewBranch {
                    name: name.to_string(),
                    start: "0123abcd".to_string(),
                },
                name,
                &CancellationToken::new(),
            )
            .await
            .expect_err("no folder of that name");
            assert!(matches!(err, GitError::Rejected { .. }), "{name:?}: {err}");
            assert_eq!(asked.count(), 0, "{name:?}: {:?}", asked.displays());
        }
    }

    /// Renames the worktree at `from`, which the screen names `loose`, over
    /// an executor that cannot: its refusal, and how many gits were asked for.
    async fn refused_rename(from: &str, to: &str) -> (GitError, usize) {
        let (exec, asked) = refusing::git();
        let cancel = CancellationToken::new();
        let err = move_to(&exec, &refusing::nowhere(), from, to, "loose", &cancel)
            .await
            .expect_err("there is no git here to move it with");
        (err, asked.count())
    }

    #[test]
    fn a_renames_new_place_is_looked_at_off_the_runtime_s_workers() {
        let parent = crate::temp::dir();
        std::fs::write(parent.path().join("file"), "mine\n").unwrap();
        let from = parent.path().join("loose");
        let from = from.to_string_lossy().replace('\\', "/");
        let to = renamed_worktree_path(&from, "file");
        let renaming = refused_rename(&from, &to);
        let (refused, asked) = crate::wait::answered_off_the_workers("the new place", renaming);
        let report = refused.report().expect("a refusal is a report");
        assert_eq!(report.kind, ReportKind::WorktreeRenameTaken);
        assert_eq!(asked, 0);
    }

    /// An empty folder and a file alike: git would move the worktree into the
    /// folder ([`move_to`]).
    #[tokio::test]
    async fn anything_at_a_renames_new_place_is_turned_down_before_git() {
        let parent = crate::temp::dir();
        let from = parent.path().join("loose");
        std::fs::create_dir(parent.path().join("folder")).unwrap();
        std::fs::write(parent.path().join("file"), "mine\n").unwrap();
        let from = from.to_string_lossy().replace('\\', "/");
        for taken in ["folder", "file"] {
            let (err, asked) = refused_rename(&from, &renamed_worktree_path(&from, taken)).await;
            let report = err.report().expect("a refusal is a report");
            assert_eq!(report.kind, ReportKind::WorktreeRenameTaken, "{taken}");
            assert_eq!(report.name, "loose", "the heading names the old folder");
            assert!(report.fact.is_empty(), "the screen writes the reason");
            assert_eq!(asked, 0, "{taken}");
        }
    }

    /// The box never sends one, so it is a caller's bug and no report.
    #[tokio::test]
    async fn a_path_that_is_no_folder_beside_the_old_one_is_no_rename() {
        let from = free_place();
        for to in [
            format!("{from}/inside"),
            renamed_worktree_path(&from, ".."),
            renamed_worktree_path(&from, "a\\b"),
            renamed_worktree_path(&from, "elsewhere/loose"),
        ] {
            let (err, asked) = refused_rename(&from, &to).await;
            assert!(matches!(err, GitError::Rejected { .. }), "{to}: {err}");
            assert_eq!(asked, 0, "{to}");
        }
    }

    /// Asked of git, a device's name would leave the worktree broken
    /// ([`DiskRefusal::Device`]).
    #[cfg(windows)]
    #[tokio::test]
    async fn a_name_windows_keeps_is_no_rename_there() {
        let from = free_place();
        for name in ["CON", "con.txt", "why?", "dot."] {
            let (err, asked) = refused_rename(&from, &renamed_worktree_path(&from, name)).await;
            assert!(matches!(err, GitError::Rejected { .. }), "{name:?}: {err}");
            assert_eq!(asked, 0, "{name:?}");
        }
    }

    #[test]
    fn empty_output_is_empty() {
        assert!(parse_worktrees(b"").unwrap().is_empty());
    }

    #[test]
    fn attribute_before_worktree_is_an_error() {
        assert!(parse_worktrees(&z(&["branch refs/heads/x"])).is_err());
    }
}
