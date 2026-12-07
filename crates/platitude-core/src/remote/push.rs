//! Where a push goes and how hard it may overwrite.
//!
//! The half of the same question that runs no git — what a push could do
//! before one is sent — is [`super::standing`]; what a non-zero one *was*
//! is [`super::refusal`].

use std::path::Path;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

use super::RemoteBranch;
use super::refusal::{Sent, refusal};
use super::route::Marked;
use super::standing::PushTrack;
use crate::oid::Oid;

/// How hard a push may overwrite the remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushForce {
    /// Fast-forward only; git refuses anything else.
    None,
    /// `--force-with-lease=<branch>:<expect>`, pinned to the remote commit
    /// the user saw (デザイン規約 §相手の履歴を置き換える): the form wherever
    /// the screen shows that commit.
    ///
    /// An object name, not a string: git reads the lease's second half as a
    /// revision, so a name there — a branch's, `HEAD` — would pin to
    /// whatever it names as the push runs.
    WithLease { expect: Oid },
    /// `--force-with-lease` with no value: git leases the branch to the
    /// remote-tracking ref it has for it. For an overwrite with no commit
    /// of the far side on screen to pin to — an upstream fetched outside
    /// the remote branches is counted by git and never listed, and a count
    /// can land one read ahead of its row. A fetch since moves that ref,
    /// so this guards less than a pin; the press is offered all the same,
    /// as what git itself would do (user decision — ask before changing).
    WithTrackingLease,
    /// `--force`: unconditional. The UI confirms before choosing this.
    Force,
}

/// What a branch tracks, as configuration names it: `branch.<n>.remote` —
/// `.` for this repository — and `branch.<n>.merge`, the branch there by
/// its full name. Where a push of the branch goes when no mark sends it
/// elsewhere ([`push_spec`]); `None` where unset.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct UpstreamKeys {
    pub remote: Option<String>,
    pub merge: Option<String>,
}

impl UpstreamKeys {
    /// The remote key is this repository (`.`): a push by these keys stays
    /// here, whatever git names the upstream — a branch here, or a
    /// remote-tracking ref set by hand.
    #[must_use]
    pub fn here(&self) -> bool {
        self.remote.as_deref() == Some(super::route::THIS_REPOSITORY)
    }

    /// The keys a push is decided by: these, under `marked`.
    #[must_use]
    pub fn keys<'a>(&'a self, marked: Marked<'a>) -> SendKeys<'a> {
        SendKeys {
            marked,
            tracks: self.remote.as_deref(),
            merge: self.merge.as_deref(),
            upstream: None,
        }
    }
}

/// The keys one branch's push is decided by, as one read found them
/// ([`push_spec`]): which way the marks point, what the branch tracks
/// ([`UpstreamKeys`]), and the name the same read lists the upstream under.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SendKeys<'a> {
    pub marked: Marked<'a>,
    pub tracks: Option<&'a str>,
    pub merge: Option<&'a str>,
    /// The upstream's remote-tracking ref as git lists it (`copy/main`):
    /// where a push to the upstream lands here ([`PushSpec::lands`]). None
    /// where it does not resolve, or was not read.
    pub upstream: Option<&'a str>,
}

impl<'a> SendKeys<'a> {
    /// These keys, beside the name the same read lists the upstream under
    /// (empty for none).
    #[must_use]
    pub fn listed_as(self, upstream: Option<&'a str>) -> Self {
        Self {
            upstream: upstream.filter(|name| !name.is_empty()),
            ..self
        }
    }
}

/// What to push where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushSpec {
    /// Where it goes: the remote, and the branch's name over there.
    pub target: RemoteBranch,
    /// What is sent, as git is to read it: a branch here goes by its full
    /// name (`refs/heads/<branch>` — beside a tag of the same name the
    /// bare one is ambiguous, which git refuses: `src refspec <name>
    /// matches more than one`, exit 1), and a remote-tracking
    /// ref by its own (`remote::replace_remote_branch`). Sent as written.
    pub local: String,
    /// Record the pushed branch as upstream (`--set-upstream`).
    pub set_upstream: bool,
    pub force: PushForce,
    /// The remote-tracking ref the push moves here, by the name git lists
    /// it under: what it may change on this side, which the write's
    /// footprint and the push's door both name. A push to the upstream
    /// lands where the fetch refspec files the upstream (`copy/main` under
    /// `+refs/heads/*:refs/remotes/copy/*`, a pull request's `origin/pr/12`
    /// — [`SendKeys::upstream`]); any other where the default refspec would
    /// ([`RemoteBranch::tracking_ref`]). Two upstreams land elsewhere than
    /// this names, both held for a ref the push does not move: one the
    /// fetch files outside `refs/remotes/` (`+refs/heads/*:refs/mirror/*`)
    /// has no name in those terms — a row asks where the branch goes
    /// instead, and the toolbar's is git's own short name taken as one
    /// (`refs/remotes/mirror/…`); and a pull request's head, which the push
    /// files under the merge's own name (`refs/remotes/origin/refs/pull/…`).
    /// What they do move no row draws.
    pub lands: super::TrackingRef,
}

/// Works out where `branch` should be pushed, checked out or not, off the
/// keys a read found ([`SendKeys`]).
///
/// git's order (git-config(5)): the branch's `pushRemote`, then
/// `remote.pushDefault`, then what the branch tracks, and only then
/// `fallback_remote`. Reading only the last sends a fork workflow's pushes
/// to the repository it forked from.
///
/// The branch goes under its own name wherever it is not going to the
/// remote it tracks, as git's triangular-push refspec does.
///
/// Wherever this comes to this repository (`.`,
/// [`THIS_REPOSITORY`](super::route::THIS_REPOSITORY);
/// `PushStanding::StaysHere`) it sends nothing rather than a `git push .`,
/// whose refspec moves a branch here (exit 0; git's own plain push, under
/// the default `push.default=simple`, refuses the differing name instead):
/// a branch measured against a branch here (`branch.<name>.remote = .`)
/// and marked to no remote, and a mark naming `.` itself. Nor does a
/// repository with no remote at all. The button stands unpressable, or asks
/// where to, in each (`HeadPush::spec`), so nothing says why here. A mark
/// on a remote sends a branch measured against one here to that remote
/// under its own name, its upstream left as it was (user decision — ask
/// before changing).
///
/// **Decided as pressed, off the keys the screen drew the push from**: the
/// status tick's for the branch HEAD is on (`HeadPush::spec`), the refs
/// listing's for any other (`session::RefsSnapshot::branch_push_spec`).
/// The write sends what this says (`RemoteWrite::Push`), and what it may
/// change is named off the same value — a key moved from a terminal after
/// the read shows at the next one, and a press made before it goes where
/// the screen showed it going. The upstream is read from configuration:
/// `origin/main` cannot be split reliably (remote names and branch names
/// may both hold slashes).
///
/// Pure so this module's tests can walk every arrangement of the keys;
/// through git each would cost a clone and two bare repositories.
pub fn push_spec(
    branch: &str,
    keys: SendKeys<'_>,
    fallback_remote: &str,
    force: PushForce,
) -> Option<PushSpec> {
    let (tracks, merge) = (keys.tracks, keys.merge);
    let remote = match keys.marked {
        Marked::Here => return None,
        Marked::Remote(remote) => remote,
        Marked::Unmarked => match tracks {
            Some(super::route::THIS_REPOSITORY) => return None,
            Some(tracks) => tracks,
            None if fallback_remote.is_empty() => return None,
            None => fallback_remote,
        },
    };

    // To the upstream: under its name there, landing where it is listed.
    let (remote_branch, listed) = match (tracks, merge) {
        (Some(tracks), Some(merge)) if tracks == remote => {
            (merge.trim_prefix("refs/heads/").to_string(), keys.upstream)
        }
        _ => (branch.to_string(), None),
    };

    // Recorded only where the branch tracks nothing. A branch that already
    // tracks something keeps it: `--set-upstream` to another remote
    // rewrites `branch.<name>.remote`, where the branch fetches from.
    let set_upstream = tracks.is_none() || merge.is_none();

    let target = RemoteBranch {
        remote: remote.to_string(),
        branch: remote_branch,
    };
    let lands = listed.map_or_else(|| target.tracking_ref(), super::TrackingRef::listed);
    Some(PushSpec {
        target,
        local: format!("refs/heads/{branch}"),
        set_upstream,
        force,
        lands,
    })
}

/// Where `branch` should go when the user has just said so — the branch
/// the question named, checked out or not: HEAD may have moved in a
/// terminal while the question stood.
///
/// `expect` is the commit the question showed as being over there. None
/// pushes fast-forward only; a commit makes it a lease pinned to what was
/// on screen, so a remote that moved since is refused
/// (デザイン規約 §相手の履歴を置き換える).
pub fn publish_spec(branch: &str, target: &RemoteBranch, expect: Option<Oid>) -> PushSpec {
    PushSpec {
        target: target.clone(),
        local: format!("refs/heads/{branch}"),
        set_upstream: true,
        force: match expect {
            None => PushForce::None,
            Some(expect) => PushForce::WithLease { expect },
        },
        lands: target.tracking_ref(),
    }
}

/// The head of every push this application sends, before its options
/// and refspec.
///
/// `--porcelain` puts a fixed per-ref result on stdout; the refusal's kind
/// is not parseable from stderr's prose. `--no-follow-tags` sends the one
/// ref asked for and nothing beside it: a user's `push.followTags` would
/// add every annotated tag on the pushed commits, and the far side turning
/// one of those away fails a push whose branch landed.
///
/// Its stdout goes under a failed row in the log beside stderr: the ref
/// lines say what was refused and why, and a `pre-push` hook's words come
/// out there (transport.c leaves the hook's stdout git's own). Traced: git
/// says nothing of its own over that hook's no but `failed to push some
/// refs`, and its trace records the hook's end ([`super::refusal`]).
pub(super) fn porcelain_push(workdir: &Path, timeout: Duration) -> GitCommand {
    GitCommand::new()
        .cwd(workdir)
        .args(["push", "--porcelain", "--no-follow-tags"])
        .timeout(timeout)
        .paced_elsewhere()
        .logs_stdout()
        .traced()
}

/// `git push` for one branch.
///
/// A refusal that a fetch would answer comes back as a report whose kind
/// says so ([`crate::ReportKind::is_outdated`]): `Outdated` where the send
/// would drop the remote's commits, `Moved` for a lease it has left.
pub async fn push(
    executor: &GitExecutor,
    workdir: &Path,
    spec: &PushSpec,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let sent = Sent::branch(&spec.target, false);
    let mut cmd = porcelain_push(workdir, timeout);
    if spec.set_upstream {
        cmd = cmd.arg("--set-upstream");
    }
    match &spec.force {
        PushForce::None => {}
        PushForce::WithLease { expect } => {
            cmd = cmd.arg(format!(
                "--force-with-lease={}:{expect}",
                spec.target.branch
            ));
        }
        PushForce::WithTrackingLease => cmd = cmd.arg("--force-with-lease"),
        PushForce::Force => cmd = cmd.arg("--force"),
    }
    let refspec = format!("{}:{}", spec.local, sent.refname);
    cmd = cmd.args(["--", &spec.target.remote, &refspec]);

    let command = cmd.describe();
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code == 0 {
        return Ok(());
    }
    Err(refusal(command, &out, &sent))
}

/// What one branch's line of [`push_track`] / [`push_tracks`] holds, in the
/// order [`track_of`] reads it.
const TRACK_FIELDS: &str = "%(push)%00%(push:remotename)%00%(push:remoteref)%00%(push:track)";

/// How `branch` stands against the tracking ref of where a mark sends
/// its push ([`super::PushRoute::goes_elsewhere`]): one `for-each-ref`, git naming
/// the remote (`%(push:remotename)`), the ref through that remote's fetch
/// refspecs (`%(push)`) and counting against it (`%(push:track)`).
///
/// Asked as `push.default=current`, the branch under its own name — the
/// refspec [`push_spec`] sends there. The default `simple` names
/// no destination that is not the upstream (`@{push}`: `cannot resolve
/// 'simple' push to a single destination`).
///
/// The pattern `refs/heads/<branch>` matches whole segments:
/// `refs/heads/ma` does not answer for `main`.
pub async fn push_track(
    executor: &GitExecutor,
    workdir: &Path,
    branch: &str,
    cancel: &CancellationToken,
) -> Result<Option<PushTrack>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["-c", "push.default=current", "for-each-ref"])
        .arg(format!("--format={TRACK_FIELDS}"))
        .arg(format!("refs/heads/{branch}"));
    let out = executor.run(cmd, cancel).await?;
    Ok(parse_push_track(branch, &out.stdout))
}

/// [`push_track`] for every branch here, in one `for-each-ref` — the counts
/// the menu of a branch the worktree is not on reads
/// (`session::RefsSnapshot::branch_push`). Only the ones with something to
/// count against, in branch name order; the caller keeps the branches a
/// mark sends elsewhere (patterns would put every name on the command
/// line).
///
/// The session tests mock this (`mock_push_tracks`); mry copies what a mock
/// matches on, so the borrowed arguments are skipped.
#[mry::mry(skip_args(GitExecutor, Path, CancellationToken))]
pub async fn push_tracks(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Vec<(String, PushTrack)>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["-c", "push.default=current", "for-each-ref"])
        .arg(format!("--format=%(refname:lstrip=2)%00{TRACK_FIELDS}"))
        .arg("refs/heads");
    let out = executor.run(cmd, cancel).await?;
    Ok(parse_push_tracks(&out.stdout))
}

/// [`push_tracks`]'s lines: `<branch>\0` ahead of a [`push_track`] line.
fn parse_push_tracks(bytes: &[u8]) -> Vec<(String, PushTrack)> {
    let mut tracks: Vec<(String, PushTrack)> = bytes
        .split(|b| *b == b'\n')
        .filter_map(|line| {
            let cut = line.iter().position(|b| *b == 0)?;
            let branch = std::str::from_utf8(&line[..cut]).ok()?;
            let track = track_of(branch, &line[cut + 1..])?;
            Some((branch.to_string(), track))
        })
        .collect();
    tracks.sort_by(|a, b| a.0.cmp(&b.0));
    tracks
}

/// One [`push_track`] answer, its first line.
fn parse_push_track(branch: &str, bytes: &[u8]) -> Option<PushTrack> {
    track_of(
        branch,
        bytes.split(|b| *b == b'\n').next().unwrap_or_default(),
    )
}

/// One line: `<ref>\0<remote>\0<remote ref>\0<track>`. Every way of
/// having nothing to count against answers none.
fn track_of(branch: &str, line: &[u8]) -> Option<PushTrack> {
    let mut fields = line.split(|b| *b == 0);
    let (tracking, remote, remote_ref, track) = (
        fields.next()?,
        fields.next()?,
        fields.next()?,
        fields.next()?,
    );
    // Set only by a `remote.<name>.push` refspec, which moves `%(push)`
    // where the send's own refspec does not go.
    if !remote_ref.is_empty() && remote_ref != format!("refs/heads/{branch}").as_bytes() {
        return None;
    }
    // Only a remote branch is on screen for a lease to pin to; `[gone]`
    // names a ref nothing has fetched.
    let tracking = std::str::from_utf8(tracking)
        .ok()?
        .strip_prefix("refs/remotes/")?;
    if track == b"[gone]" {
        return None;
    }
    Some(PushTrack {
        remote: std::str::from_utf8(remote).ok()?.to_string(),
        tracking: tracking.to_string(),
        counts: crate::refs::parse_track(track),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::marks::{PushDefault, PushMarks};

    const REMOTES: [&str; 2] = ["fork", "origin"];

    /// A [`PushTrack`] read for the fork.
    fn fork(tracking: &str, ahead: u32, behind: u32) -> PushTrack {
        PushTrack {
            remote: "fork".to_string(),
            tracking: tracking.to_string(),
            counts: crate::AheadBehind { ahead, behind },
        }
    }

    fn far(remote: &str, branch: &str) -> RemoteBranch {
        RemoteBranch {
            remote: remote.to_string(),
            branch: branch.to_string(),
        }
    }

    /// Empty stands for a key that is not set.
    fn decide(
        branch: &str,
        tracks: &str,
        merge: &str,
        push_remote: &str,
        push_default: &str,
    ) -> PushSpec {
        plan(branch, tracks, merge, push_remote, push_default, "origin").expect("a plan")
    }

    fn plan(
        branch: &str,
        tracks: &str,
        merge: &str,
        push_remote: &str,
        push_default: &str,
        fallback: &str,
    ) -> Option<PushSpec> {
        push_spec(
            branch,
            marks(tracks, merge, push_remote, push_default)
                .status_push()
                .send_keys(),
            fallback,
            PushForce::None,
        )
    }

    /// The keys [`crate::remote::push_marks`] reads, empty standing for one that is not
    /// set; every remote fetches its branches under its own name.
    fn marks(tracks: &str, merge: &str, push_remote: &str, push_default: &str) -> PushMarks {
        let some = |value: &str| (!value.is_empty()).then(|| value.to_string());
        PushMarks {
            push_remote: some(push_remote),
            push_default: some(push_default).map(|remote| PushDefault {
                remote,
                local: true,
            }),
            tracks: some(tracks),
            merge: some(merge),
            fetch: REMOTES
                .iter()
                .map(|remote| {
                    (
                        (*remote).to_string(),
                        format!("+refs/heads/*:refs/remotes/{remote}/*"),
                    )
                })
                .collect(),
        }
    }

    #[test]
    fn a_push_goes_where_git_would_send_it() {
        assert_eq!(
            decide("main", "origin", "refs/heads/main", "", "")
                .target
                .remote,
            "origin"
        );
        assert_eq!(
            decide("main", "origin", "refs/heads/main", "", "fork")
                .target
                .remote,
            "fork",
            "the repository's mark beats what the branch tracks"
        );
        assert_eq!(
            decide("main", "origin", "refs/heads/main", "fork", "")
                .target
                .remote,
            "fork",
            "so does the branch's own"
        );
        assert_eq!(
            decide("main", "fork", "refs/heads/main", "origin", "fork")
                .target
                .remote,
            "origin",
            "and the branch's own beats the repository's"
        );
        assert_eq!(
            decide("topic", "", "", "", "").target.remote,
            "origin",
            "nothing set anywhere falls back to the caller's remote"
        );
    }

    #[test]
    fn a_branch_keeps_its_upstreams_name_only_on_its_upstreams_remote() {
        let tracked = decide("topic", "origin", "refs/heads/elsewhere", "", "");
        assert_eq!(tracked.target, far("origin", "elsewhere"));

        let marked = decide("topic", "origin", "refs/heads/elsewhere", "", "fork");
        assert_eq!(
            marked.target,
            far("fork", "topic"),
            "not the upstream's name"
        );
        // A merge ref that is not under refs/heads/ is taken as written.
        assert_eq!(
            decide("topic", "origin", "trunk", "", "").target.branch,
            "trunk"
        );
    }

    #[test]
    fn only_a_branch_that_tracks_nothing_records_where_it_went() {
        assert!(decide("topic", "", "", "", "fork").set_upstream);
        assert!(
            decide("topic", "origin", "", "", "").set_upstream,
            "half a mark is no mark: the next push would have nothing to compare against"
        );
        assert!(!decide("main", "origin", "refs/heads/main", "", "").set_upstream);
        assert!(
            !decide("main", "origin", "refs/heads/main", "fork", "").set_upstream,
            "a branch that tracks origin must go on tracking it"
        );
    }

    /// Beside a tag of the same name the bare name matches both, and git
    /// refuses the send; the plan and the first push's answer both name
    /// the branch in full.
    #[test]
    fn a_branch_here_is_sent_by_its_full_name() {
        assert_eq!(
            decide("topic", "origin", "refs/heads/topic", "", "").local,
            "refs/heads/topic"
        );
        assert_eq!(
            publish_spec("topic", &far("origin", "elsewhere"), None).local,
            "refs/heads/topic"
        );
    }

    /// Every push is porcelain and follows no tags: a user's
    /// `push.followTags` would add every annotated tag on the pushed
    /// commits, and the far side turning one away fails a push whose
    /// branch landed. Git alone reads the flag, so the command line is
    /// where it is pinned; what git sends under `push.followTags` is
    /// `remote_integration::periodic`'s.
    #[test]
    fn every_push_is_porcelain_and_follows_no_tags() {
        let described = porcelain_push(Path::new("repo"), Duration::from_secs(1)).describe();
        assert!(
            described.contains("push --porcelain --no-follow-tags"),
            "{described}"
        );
    }

    /// Nothing rather than a refspec against an empty name.
    #[test]
    fn a_repository_with_no_remote_has_nowhere_to_send() {
        assert_eq!(plan("main", "", "", "", "", ""), None, "nowhere to push");
        assert!(
            plan("main", "", "", "", "", "origin").is_some(),
            "a fallback is a destination"
        );
    }

    /// git 2.55's `push_track` lines, one per arrangement.
    #[test]
    fn a_push_track_counts_only_against_a_remote_branch_the_send_reaches() {
        let track = |line: &[u8]| parse_push_track("main", line);
        assert_eq!(
            track(b"refs/remotes/fork/main\0fork\0\0[ahead 1, behind 1]\n"),
            Some(fork("fork/main", 1, 1))
        );
        assert_eq!(
            track(b"refs/remotes/fork/main\0fork\0\0\n"),
            Some(fork("fork/main", 0, 0)),
            "level with it is a count too"
        );
        assert_eq!(
            track(b"refs/remotes/copy/main\0fork\0\0[ahead 1, behind 1]\n"),
            Some(fork("copy/main", 1, 1)),
            "a fetch refspec that takes the branch in under another name"
        );
        assert_eq!(
            track(b"refs/remotes/fork/main\0fork\0refs/heads/main\0[ahead 1]\n"),
            Some(fork("fork/main", 1, 0)),
            "a push refspec that sends the branch under its own name"
        );
        for (line, why) in [
            (
                &b"refs/remotes/fork/main\0fork\0\0[gone]\n"[..],
                "never fetched",
            ),
            (b"\0fork\0\0\n", "no fetch refspec takes the branch in"),
            (
                b"refs/remotes/fork/wip\0fork\0refs/heads/wip\0\n",
                "a push refspec that renames the branch: the send goes elsewhere",
            ),
            (
                b"refs/mirror/fork/main\0fork\0\0[ahead 1]\n",
                "not a remote branch: nothing on screen to lease against",
            ),
            (b"", "no such branch"),
        ] {
            assert_eq!(track(line), None, "{why}");
        }
    }

    /// git 2.55's `push_tracks` lines: each branch's name ahead of its
    /// `push_track` fields.
    #[test]
    fn push_tracks_keep_the_branches_that_have_something_to_count_against() {
        let bytes = b"feature/x\0refs/remotes/fork/feature/x\0fork\0\0[behind 2]\n\
              lone\0refs/remotes/fork/lone\0fork\0\0[gone]\n\
              main\0refs/remotes/fork/main\0fork\0\0[ahead 1, behind 1]\n\
              wip\0\0fork\0\0\n";
        let tracks = parse_push_tracks(bytes);
        assert_eq!(
            tracks,
            [
                ("feature/x".to_string(), fork("fork/feature/x", 0, 2)),
                ("main".to_string(), fork("fork/main", 1, 1)),
            ],
            "`lone` was never fetched, and no fetch refspec takes `wip` in"
        );
    }

    /// Measured against a branch here (`remote = .`), only a mark sends the
    /// branch anywhere — under its own name, the upstream kept. Marked to
    /// none, there is no send: git's `.` would move the branch here.
    #[test]
    fn a_branch_measured_against_one_here_goes_where_a_mark_says_or_nowhere() {
        assert_eq!(
            plan("topic", ".", "refs/heads/origin/base", "", "", "origin"),
            None,
            "no remote is named"
        );
        // `.` named outright, by either key: git's push would move the
        // branch here all the same — or, tracking a remote, onto itself.
        for (tracks, merge, push_remote, push_default) in [
            (".", "refs/heads/origin/base", ".", ""),
            (".", "refs/heads/origin/base", "", "."),
            ("origin", "refs/heads/topic", ".", ""),
        ] {
            assert_eq!(
                plan("topic", tracks, merge, push_remote, push_default, "origin"),
                None,
                "this repository is no remote: {tracks} {push_remote:?} {push_default:?}"
            );
        }

        for (push_remote, push_default) in [("fork", ""), ("", "fork"), ("fork", "origin")] {
            let spec = decide(
                "topic",
                ".",
                "refs/heads/origin/base",
                push_remote,
                push_default,
            );
            assert_eq!(
                (spec.target, spec.set_upstream),
                (far("fork", "topic"), false),
                "pushRemote={push_remote:?} pushDefault={push_default:?}"
            );
        }
    }

    /// The label ([`PushRoute::target`]) and the send ([`push_spec`])
    /// spell one order twice — the label off the upstream's name, the send
    /// off the keys — so this walks every arrangement of the three keys
    /// through both, from the same [`PushMarks`] as the status tick reads
    /// and carries them: the upstream named from the keys
    /// ([`PushMarks::upstream_name`]), the route and the send taken off
    /// what the status carries ([`PushMarks::status_push`]). The branch
    /// tracks one of another name, so a send that takes the wrong name goes
    /// red. Where the send has nowhere to go, the label names nothing; where
    /// it goes, it lands where the label names.
    #[test]
    fn the_label_names_where_the_send_goes_and_lands() {
        // (branch.main.pushRemote, remote.pushDefault, what the branch tracks)
        for (push_remote, push_default, tracks) in [
            ("", "", "origin"),
            ("", "fork", "origin"),
            ("fork", "", "origin"),
            ("fork", "origin", "origin"),
            ("origin", "fork", "origin"),
            ("origin", "", "origin"),
            ("", "", ""),
            ("", "fork", ""),
            ("fork", "", ""),
            ("", "", "."),
            ("", "fork", "."),
            ("origin", "", "."),
            ("origin", "fork", "."),
            (".", "", "origin"),
            ("", ".", "."),
            ("fork", ".", "."),
        ] {
            let merge = if tracks.is_empty() {
                ""
            } else {
                "refs/heads/trunk"
            };
            let keys = marks(tracks, merge, push_remote, push_default);
            let upstream = keys.upstream_name().unwrap_or_default();
            let carried = keys.status_push();
            let sent = push_spec(
                "main",
                carried.send_keys().listed_as(Some(&upstream)),
                "origin",
                PushForce::None,
            );
            let label = carried
                .route(&upstream, &crate::remote::Owners::defaults(REMOTES))
                .target("main", "origin");
            let what = format!(
                "pushRemote={push_remote:?} pushDefault={push_default:?} tracks={tracks:?}"
            );
            assert_eq!(
                label.clone().unwrap_or_default(),
                sent.as_ref()
                    .map(|spec| spec.target.to_string())
                    .unwrap_or_default(),
                "{what}: the label and the send disagree"
            );
            if let (Some(label), Some(sent)) = (label, sent) {
                assert_eq!(
                    sent.lands,
                    super::super::TrackingRef::listed(&label),
                    "{what}: the send lands elsewhere than the label names"
                );
            }
        }
    }

    /// Under a fetch refspec that files the upstream under another name,
    /// the send goes to the branch over there and lands — what its door
    /// and its footprint name — where the label says: the name git lists
    /// the upstream under, never the default refspec's.
    #[test]
    fn a_push_to_the_upstream_lands_where_the_refspec_files_it() {
        for (merge, refspec, listed, there) in [
            (
                "refs/heads/trunk",
                "+refs/heads/*:refs/remotes/copy/*",
                "copy/trunk",
                "trunk",
            ),
            (
                "refs/pull/12/head",
                "+refs/pull/*/head:refs/remotes/origin/pr/*",
                "origin/pr/12",
                "refs/pull/12/head",
            ),
        ] {
            let mut keys = marks("origin", merge, "", "");
            keys.fetch = vec![("origin".to_string(), refspec.to_string())];
            let upstream = keys.upstream_name().expect("the refspec takes it in");
            assert_eq!(upstream, listed);
            let carried = keys.status_push();
            let sent = push_spec(
                "main",
                carried.send_keys().listed_as(Some(&upstream)),
                "origin",
                PushForce::None,
            )
            .expect("a send");
            assert_eq!(sent.target, far("origin", there), "{refspec}");
            assert_eq!(
                sent.lands,
                super::super::TrackingRef::listed(listed),
                "{refspec}"
            );
            assert_eq!(
                carried
                    .route(&upstream, &crate::remote::Owners::defaults(REMOTES))
                    .target("main", "origin")
                    .as_deref(),
                Some(listed),
                "{refspec}: the label"
            );
        }
    }
}
