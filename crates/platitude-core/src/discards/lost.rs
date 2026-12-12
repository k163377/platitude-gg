//! What the reflogs name that no ref reaches: one walk of every value the
//! moves name, and the two questions asked of it without git — which
//! commits only a tip reaches, and whether a tip is an ancestor of another.
//!
//! The ancestor question needs no git of its own: a move's old tip that a
//! ref reaches took nothing (and is not listed), so the old tip is in the
//! walk; if the new one is not, a ref reaches the new tip, and the old one,
//! which no ref reaches, cannot be its ancestor; if it is, every commit
//! between them is in the walk too (an ancestor of the new tip, so no ref
//! reaches it), and the walk answers.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// `ids` as a git reads revisions off its stdin (`--stdin`), one a line.
/// However many there are, they go this way and to one git: a command line
/// ends (Windows' at 32 767 characters), git weighs every id named on one
/// against the ref names it could be mistaken for (not those on stdin —
/// `read_revisions_from_stdin`), and each git more is a process more (the
/// record: code-costs, `discards::read_repo`).
pub(super) fn listed(ids: impl IntoIterator<Item = Oid>) -> Vec<u8> {
    let mut lines = Vec::new();
    for id in ids {
        lines.extend_from_slice(id.to_hex().as_bytes());
        lines.push(b'\n');
    }
    lines
}

/// The commits `starts` reach that HEAD, the branches, the remote-tracking
/// branches, the tags, the stash and `held` (the other worktrees' detached
/// HEADs, the stash's entries) do not, each with its parents. A start gc
/// has taken is passed over (`--ignore-missing`).
///
/// One walk for every start: a `rev-list` walks what the refs reach before
/// it knows where to stop, the same again in every process the starts are
/// shared out among. `held` goes on stdin with them, each behind the `^`
/// that takes what it reaches out; a `--not` there binds stdin's lines
/// alone, and the one on the command line the names after it.
///
/// Its cost grows with the number of tags: `rev-list` reads every tag's
/// object before it walks, seconds at tens of thousands of tags against
/// well under one without `--tags`. A background read, so nothing stops,
/// but the list's entries come that much later. `--tags` keeps an old tip
/// only a tag reaches from being called lost: do not drop it without
/// another way to tell (such as indexing the tags' peeled values and
/// looking the walk's commits up in it).
pub(super) async fn unreached(
    executor: &GitExecutor,
    cwd: &Path,
    starts: &[Oid],
    held: &[Oid],
    cancel: &CancellationToken,
) -> Result<Walked, GitError> {
    let mut walked = Walked::default();
    if starts.is_empty() {
        return Ok(walked);
    }
    let mut tips = listed(starts.iter().copied());
    for kept in held {
        tips.push(b'^');
        tips.extend(listed([*kept]));
    }
    let cmd = GitCommand::new()
        .cwd(cwd)
        .args([
            "rev-list",
            "--ignore-missing",
            "--parents",
            "--stdin",
            "--not",
            "HEAD",
            "--branches",
            "--remotes",
            "--tags",
            "--glob=refs/stash*",
            "--",
        ])
        .input(tips);
    let found = executor.run(cmd, cancel).await?;
    for line in found.stdout_utf8().lines() {
        let mut oids = line
            .split(' ')
            .filter_map(|hex| Oid::from_hex_str(hex).ok());
        if let Some(commit) = oids.next() {
            walked.add(commit, oids.collect());
        }
    }
    Ok(walked)
}

/// The walk: each of its commits with its parents. Both questions are
/// asked once a move, so each costs by what the tip reaches, never by the
/// whole walk.
#[derive(Debug, Default)]
pub(super) struct Walked {
    commits: HashMap<Oid, Vec<Oid>>,
}

impl Walked {
    pub(super) fn add(&mut self, commit: Oid, parents: Vec<Oid>) {
        self.commits.entry(commit).or_insert(parents);
    }

    pub(super) fn holds(&self, oid: &Oid) -> bool {
        self.commits.contains_key(oid)
    }

    /// The commits of the walk `tip` reaches: the tip first, then each
    /// commit's first parent's line before its other parents'. By the
    /// commits alone, not by where the walk met them — a walk's order turns
    /// on what else it started from, and two reads of one entry list it the
    /// same (`read_since` beside `read_repo`).
    pub(super) fn only_from(&self, tip: &Oid) -> Vec<Oid> {
        let mut reached = Vec::new();
        self.reach(tip, |oid| {
            reached.push(oid);
            false
        });
        reached
    }

    /// Whether `from` reaches `to` inside the walk.
    pub(super) fn reaches(&self, from: &Oid, to: &Oid) -> bool {
        self.reach(from, |oid| oid == *to)
    }

    /// Hands `met` each commit of the walk `tip` reaches, once — a commit,
    /// then its first parent's line, then its other parents' — until it
    /// says the one it looked for is found; whether it was.
    fn reach(&self, tip: &Oid, mut met: impl FnMut(Oid) -> bool) -> bool {
        let mut seen = HashSet::new();
        let mut stack = vec![*tip];
        while let Some(oid) = stack.pop() {
            let Some(parents) = self.commits.get(&oid) else {
                continue;
            };
            if !seen.insert(oid) {
                continue;
            }
            if met(oid) {
                return true;
            }
            stack.extend(parents.iter().rev().copied());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(byte: u8) -> Oid {
        Oid::from_hex_str(&format!("{byte:02x}").repeat(20)).expect("test oid")
    }

    /// 3 → 2 → 1, and 5 → 4 on its own.
    fn walked() -> Walked {
        let mut walked = Walked::default();
        walked.add(oid(3), vec![oid(2)]);
        walked.add(oid(5), vec![oid(4)]);
        walked.add(oid(2), vec![oid(1)]);
        walked.add(oid(4), vec![oid(9)]);
        walked.add(oid(1), vec![]);
        walked
    }

    #[test]
    fn only_what_the_tip_reaches_is_its_own_from_the_tip_down() {
        assert_eq!(walked().only_from(&oid(2)), vec![oid(2), oid(1)]);
        assert_eq!(walked().only_from(&oid(5)), vec![oid(5), oid(4)]);
        assert!(walked().only_from(&oid(9)).is_empty(), "outside the walk");
    }

    /// A merge 8 of 6 and 7, both on 1, met by the walk in another order
    /// each time: listed the same, the first parent's line first.
    #[test]
    fn a_merge_is_listed_its_first_parents_line_first_whatever_the_walks_order() {
        let commits = [
            (8, vec![oid(6), oid(7)]),
            (7, vec![oid(1)]),
            (6, vec![oid(1)]),
            (1, vec![]),
        ];
        for turned in [false, true] {
            let mut walked = Walked::default();
            let mut met = commits.to_vec();
            if turned {
                met.reverse();
            }
            for (commit, parents) in met {
                walked.add(oid(commit), parents);
            }
            assert_eq!(
                walked.only_from(&oid(8)),
                vec![oid(8), oid(6), oid(1), oid(7)],
                "turned: {turned}"
            );
        }
    }

    #[test]
    fn reaching_stays_inside_the_walk() {
        assert!(walked().reaches(&oid(3), &oid(1)));
        assert!(!walked().reaches(&oid(1), &oid(3)));
        assert!(
            !walked().reaches(&oid(5), &oid(9)),
            "a parent outside the walk is not reached"
        );
    }
}
