//! What a landed replay made of each commit it laid again — the old ids
//! beside the new ones, for a page that goes on reading the commit it
//! stands on (デザイン規約 §履歴を合流させる「書き換える操作は同じコミットに留
//! める」).
//!
//! git writes such a list for its `post-rewrite` hook and deletes it as the
//! rebase ends, so what the replay took and what HEAD ends on are read
//! back, both in one walk, and paired: by the todo where it was ours
//! ([`by_todo`]), by what a rebase carries over of a commit where git wrote
//! it ([`by_authorship`]).
//!
//! **Only a commit that came through as itself has a pair** — not one
//! dropped, folded into the one below or left out as already upstream —,
//! and only where it moved: one left in its place keeps its id.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};
use crate::sequencer::{RebaseStep, TodoAction};

/// The commits a plan lays, oldest first: every step but a drop, and but a
/// fold, which goes into the one below it.
pub(crate) struct Laid(Vec<Oid>);

impl Laid {
    /// None where a step names no commit.
    pub(crate) fn of(steps: &[RebaseStep]) -> Self {
        let laid: Result<_, _> = steps
            .iter()
            .filter(|step| match step.action {
                TodoAction::Pick | TodoAction::Reword | TodoAction::Edit => true,
                TodoAction::Squash | TodoAction::Fixup | TodoAction::Drop => false,
            })
            .map(|step| Oid::from_hex_str(&step.oid))
            .collect();
        Self(laid.unwrap_or_default())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// How many: a plan holds as many commits as the history it was composed
/// over, and a log line wants none of their ids.
impl std::fmt::Debug for Laid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Laid({} commits)", self.0.len())
    }
}

/// What a plan onto `onto` (empty = down to the first commit) made of the
/// commits it `laid` off the tip `tip`: the line HEAD ends on holds them in
/// that order, whatever was committed on top since. Nothing where it does
/// not — HEAD moved elsewhere before the read.
pub(crate) async fn by_todo(
    executor: &GitExecutor,
    workdir: &Path,
    onto: &str,
    tip: &Oid,
    laid: &Laid,
    cancel: &CancellationToken,
) -> Result<Vec<(Oid, Oid)>, GitError> {
    Ok(Lines::read(executor, workdir, onto, tip, cancel)
        .await?
        .pair_laid(&laid.0))
}

/// What `git rebase <onto>` made of the commits it took off the tip `tip`:
/// each beside the one commit new under HEAD by the same author, of the
/// same date and subject, which a rebase carries over. Commits that share
/// all of it are told apart by nothing, and have no pair. Over everything
/// under the two tips, not the first-parent line: with
/// `rebase.rebaseMerges` set the branches merged in are laid again too.
pub(crate) async fn by_authorship(
    executor: &GitExecutor,
    workdir: &Path,
    onto: &str,
    tip: &Oid,
    cancel: &CancellationToken,
) -> Result<Vec<(Oid, Oid)>, GitError> {
    Ok(Lines::read(executor, workdir, onto, tip, cancel)
        .await?
        .pair_authored())
}

/// What a replay carries over of a commit: its author's name, email and
/// date whatever the todo does to the message, the subject where it leaves
/// the message be.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Carried {
    author: Vec<u8>,
    subject: Vec<u8>,
}

#[derive(Debug)]
struct Listed {
    parents: Vec<Oid>,
    carried: Carried,
}

/// What a replay took and what it left, down to their base.
#[derive(Debug)]
struct Lines {
    /// Every commit of the two.
    commits: HashMap<Oid, Listed>,
    /// The tip the replay took.
    tip: Oid,
    /// The commit HEAD is on; none where it rests on what was there before
    /// or on the base.
    head: Option<Oid>,
}

impl Lines {
    async fn read(
        executor: &GitExecutor,
        workdir: &Path,
        onto: &str,
        tip: &Oid,
        cancel: &CancellationToken,
    ) -> Result<Self, GitError> {
        let mut cmd = GitCommand::new()
            .cwd(workdir)
            .args(["log", "-z", "--format=%H%x00%P%x00%an%n%ae%n%at%x00%s"])
            .arg(tip.to_hex())
            .arg("HEAD");
        if !onto.is_empty() {
            cmd = cmd.arg(format!("^{onto}"));
        }
        let out = executor.run(cmd.arg("--"), cancel).await?;
        Ok(Self::parse(&out.stdout, tip))
    }

    fn parse(stdout: &[u8], tip: &Oid) -> Self {
        let mut commits = HashMap::new();
        let fields: Vec<&[u8]> = stdout.split(|b| *b == 0).collect();
        for record in fields.chunks(4) {
            let [oid, parents, author, subject] = record else {
                continue;
            };
            let Ok(oid) = Oid::from_hex(oid) else {
                continue;
            };
            let parents = parents
                .split(|b| *b == b' ')
                .filter_map(|parent| Oid::from_hex(parent).ok())
                .collect();
            let (author, subject) = (author.to_vec(), subject.to_vec());
            let carried = Carried { author, subject };
            commits.insert(oid, Listed { parents, carried });
        }
        // Everything listed is under `tip` or under HEAD, so the one other
        // commit nobody is above is HEAD.
        let below_any: HashSet<&Oid> = commits.values().flat_map(|one| &one.parents).collect();
        let head = commits
            .keys()
            .find(|oid| *oid != tip && !below_any.contains(*oid))
            .copied();
        Self {
            commits,
            tip: *tip,
            head,
        }
    }

    /// The first-parent line HEAD is on, oldest first.
    fn line(&self) -> Vec<Oid> {
        let below = |oid: &Oid| self.commits.get(oid)?.parents.first().copied();
        let mut line: Vec<Oid> = std::iter::successors(self.head, below)
            .take_while(|oid| self.commits.contains_key(oid))
            .collect();
        line.reverse();
        line
    }

    /// `tip` and every commit listed under it, down all its parents.
    fn under(&self, tip: Option<Oid>) -> HashSet<Oid> {
        let mut found = HashSet::new();
        let mut next: Vec<Oid> = tip.into_iter().collect();
        while let Some(oid) = next.pop() {
            if let Some(commit) = self.commits.get(&oid)
                && found.insert(oid)
            {
                next.extend(&commit.parents);
            }
        }
        found
    }

    fn pair_laid(&self, laid: &[Oid]) -> Vec<(Oid, Oid)> {
        let author = |oid| self.commits.get(oid).map(|one| &one.carried.author);
        let line = self.line();
        let holds_them = line.len() >= laid.len()
            && laid
                .iter()
                .zip(&line)
                .all(|(old, new)| author(old).is_some() && author(old) == author(new));
        if !holds_them {
            return Vec::new();
        }
        laid.iter()
            .copied()
            .zip(line)
            .filter(|(old, new)| old != new)
            .collect()
    }

    fn pair_authored(&self) -> Vec<(Oid, Oid)> {
        let (before, after) = (self.under(Some(self.tip)), self.under(self.head));
        let then = self.by_carried(before.difference(&after));
        let now = self.by_carried(after.difference(&before));
        now.iter()
            .filter_map(
                |(commit, new)| match (then.get(commit)?.as_slice(), new.as_slice()) {
                    ([old], [new]) => Some((*old, *new)),
                    _ => None,
                },
            )
            .collect()
    }

    /// `oids` by what a rebase carries over of each.
    fn by_carried<'a>(&self, oids: impl Iterator<Item = &'a Oid>) -> HashMap<&Carried, Vec<Oid>> {
        let mut found: HashMap<&Carried, Vec<Oid>> = HashMap::new();
        for oid in oids {
            if let Some(commit) = self.commits.get(oid) {
                found.entry(&commit.carried).or_default().push(*oid);
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(digit: char) -> Oid {
        Oid::from_hex_str(&digit.to_string().repeat(40)).expect("an id")
    }

    /// `git log`'s records of commits given as (id, parent, author, subject).
    fn lines(tip: char, commits: &[(char, char, &str, &str)]) -> Lines {
        let mut out = Vec::new();
        for (oid, parent, author, subject) in commits {
            for field in [&id(*oid).to_hex(), &id(*parent).to_hex(), *author, *subject] {
                out.extend_from_slice(field.as_bytes());
                out.push(0);
            }
        }
        Lines::parse(&out, &id(tip))
    }

    /// Two commits by one author in one second under one subject (a script's)
    /// could be either of the two on the new line, and the reader of one
    /// would be handed the other; what is told apart still is.
    #[test]
    fn commits_nothing_tells_apart_have_no_pair() {
        let read = lines(
            '3',
            &[
                ('3', '2', "ann 5", "wip"),
                ('2', '1', "ann 5", "wip"),
                ('1', '0', "ann 4", "wip"),
                ('c', 'b', "ann 5", "wip"),
                ('b', 'a', "ann 5", "wip"),
                ('a', '0', "ann 4", "wip"),
            ],
        );
        assert_eq!(read.pair_authored(), [(id('1'), id('a'))]);
        assert_eq!(
            read.pair_laid(&[id('1'), id('2'), id('3')]),
            [(id('1'), id('a')), (id('2'), id('b')), (id('3'), id('c'))],
            "the todo tells them by their place"
        );
    }

    /// HEAD taken to another branch in the stretch before the read: as many
    /// commits stand over the base, and none of them is a plan's.
    #[test]
    fn another_branchs_line_is_not_taken_for_the_plans() {
        let read = lines(
            '2',
            &[
                ('2', '1', "ann 5", "two"),
                ('1', '0', "ann 4", "one"),
                ('b', 'a', "bob 7", "theirs"),
                ('a', '0', "ann 4", "one"),
            ],
        );
        assert_eq!(read.pair_laid(&[id('1'), id('2')]), []);
    }

    /// A commit made on top between the landing and the read.
    #[test]
    fn a_commit_on_top_of_the_plans_leaves_its_pairs_as_they_are() {
        let read = lines(
            '2',
            &[
                ('2', '1', "ann 5", "two"),
                ('1', '0', "ann 4", "one"),
                ('b', 'a', "bob 7", "since"),
                ('a', '0', "ann 5", "two"),
            ],
        );
        assert_eq!(read.pair_laid(&[id('2')]), [(id('2'), id('a'))]);
    }

    /// The newest commits dropped leave HEAD on a commit of the old line.
    #[test]
    fn a_line_cut_short_has_nothing_to_tell() {
        let read = lines(
            '2',
            &[('2', '1', "ann 5", "two"), ('1', '0', "ann 4", "one")],
        );
        assert_eq!(read.pair_laid(&[id('1')]), []);
        assert_eq!(read.pair_authored(), []);
    }
}
