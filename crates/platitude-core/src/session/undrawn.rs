//! The commits only a hidden branch reaches (`crate::hiding`): read, and
//! not drawn.
//!
//! The walk leaves them out (`session::hidden`), but the left menu still
//! lists the branch on top of them, and its menu asks of the graph's rows
//! what a drawn one's does — which remotes have a commit, what a rebase
//! onto it rewrites, whether it is merged (`crate::publish`). Off the drawn
//! rows alone a hidden branch answers as one older than the window, and git
//! asked as the menu opens answers after the card is up (デザイン規約
//! §行が読む答えはどこから来るか).
//!
//! So they are read beside the walk — `rev-list --parents` from the hidden
//! branches, cut at where the walk starts — and kept as lean as those
//! questions are: an id, its parents, whether a remote has it. **Where rows
//! are read in order they stand ahead of the walk's**: no drawn commit has
//! one of them for a parent, so every child still comes before its parents,
//! and a hidden branch answers as a drawn one does. The published marks come
//! down through them too, to the rows only a hidden remote branch tells as
//! published ([`PublishMarks::below`]).
//!
//! Not from the hidden tags: there are as many as the repository has, each a
//! start of its own. A commit only they reach answers as one past the window.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use super::*;
use crate::hiding::{BRANCHES, REMOTES, WORKTREES};
use crate::publish::WalkedRow;

/// The commits (see the module), newest first, no parent above its child.
#[derive(Debug, Default)]
pub struct Undrawn {
    rows: Vec<Row>,
    /// Every row's parents in one run, as the walk's record keeps them
    /// (`relay::Walked`).
    parents: Vec<Oid>,
    /// The commits under them a remote has by way of one of them: where the
    /// walk's own rows take the mark up.
    seeds: Vec<Oid>,
    /// What git was asked, and where the refs stood
    /// ([`RepoSession::stands_for`]); `None` where that is not known.
    read_for: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
struct Row {
    oid: Oid,
    published: bool,
    /// One past this row's last parent in [`Undrawn::parents`].
    parents_end: u32,
}

impl Undrawn {
    /// The commits as the questions of `crate::publish` read rows.
    pub fn rows(&self) -> impl Iterator<Item = WalkedRow<'_>> {
        let mut start = 0usize;
        self.rows.iter().map(move |row| {
            let end = row.parents_end as usize;
            let parents = self.parents.get(start..end).unwrap_or_default();
            start = end;
            WalkedRow {
                oid: row.oid,
                parents,
                published: row.published,
            }
        })
    }

    /// The one that is `oid`.
    pub fn row_of(&self, oid: &Oid) -> Option<WalkedRow<'_>> {
        self.rows().find(|row| row.oid == *oid)
    }

    /// Takes the next one down, its children all taken already.
    pub fn push(&mut self, row: &WalkedRow<'_>) {
        self.parents.extend_from_slice(row.parents);
        self.rows.push(Row {
            oid: row.oid,
            published: row.published,
            parents_end: self.parents.len() as u32,
        });
    }

    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub(super) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(super) fn seeds(&self) -> &[Oid] {
        &self.seeds
    }
}

impl crate::mem::Footprint for Undrawn {
    fn heap_bytes(&self) -> usize {
        self.rows.capacity() * size_of::<Row>()
            + (self.parents.capacity() + self.seeds.capacity()) * size_of::<Oid>()
    }
}

/// What git is to be asked for them ([`RepoSession::read_undrawn`]): all the
/// answer is made of, but for where the refs `lines` name stand.
#[derive(Hash)]
struct Ask {
    /// The hidden branches, and what the walk starts from to cut them at.
    lines: String,
    /// Where HEAD stands, which `lines` have by name.
    head: Option<Oid>,
    /// What the marks go by: the pass's own, so that they are the ones its
    /// rows are marked by.
    tips: RemoteTips,
    /// How many are kept, the newest first: the graph's window, past which a
    /// drawn commit has no row either. The marks go on through the rest.
    room: usize,
}

/// `rev-list --parents` as it comes: a line a commit, its id and then its
/// parents'.
struct Reader {
    /// What has come of the line not ended yet.
    rest: Vec<u8>,
    marks: PublishMarks,
    room: usize,
    read: Undrawn,
}

impl Reader {
    fn new(tips: RemoteTips, room: usize) -> Self {
        Self {
            rest: Vec::new(),
            marks: PublishMarks::new(tips),
            room,
            read: Undrawn::default(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.rest.extend_from_slice(bytes);
        let Some(end) = self.rest.iter().rposition(|byte| *byte == b'\n') else {
            return;
        };
        let whole: Vec<u8> = self.rest.drain(..=end).collect();
        for line in String::from_utf8_lossy(&whole).lines() {
            self.take(line);
        }
    }

    fn take(&mut self, line: &str) {
        let mut ids = line
            .split(' ')
            .filter_map(|hex| Oid::from_hex_str(hex).ok());
        let Some(oid) = ids.next() else {
            return;
        };
        let parents: Vec<Oid> = ids.collect();
        let published = self.marks.mark(&oid, &parents);
        if self.read.len() < self.room {
            self.read.push(&WalkedRow {
                oid,
                parents: &parents,
                published,
            });
        }
    }

    fn end(self, read_for: Option<u64>) -> Undrawn {
        Undrawn {
            seeds: self.marks.waiting(),
            read_for,
            ..self.read
        }
    }
}

impl RepoSession {
    /// What to ask git for what only the hidden branches reach beside a walk
    /// from `inputs` that marks its rows by `tips`; `None` where no branch is
    /// hidden, and nothing is to be told.
    fn undrawn_ask(
        &self,
        inputs: &WalkInputs,
        options: LogOptions,
        tips: &RemoteTips,
    ) -> Option<Ask> {
        let showing = inputs.showing();
        let hides = |section| showing.hiding.hides_in(section);
        if inputs.head_tip().is_none() || ![BRANCHES, REMOTES, WORKTREES].into_iter().any(hides) {
            return None;
        }
        let refs = self.published_snapshot();
        let standing = self.worktree_holders();
        let mut lines = String::new();
        for section in [BRANCHES, REMOTES] {
            let Some(refs) = &refs else {
                // Ahead of the first refs read, and where they fail, by the
                // rules' own names.
                let globs = showing.hiding.globs(section);
                lines.extend(globs.map(|glob| glob + "\n"));
                continue;
            };
            let held = refs.held_in(section);
            let hidden = held.filter(|(full, _)| !showing.draws(full));
            lines.extend(hidden.map(|(_, oid)| oid.to_hex() + "\n"));
        }
        let trees = standing.detached.iter();
        let trees = trees.filter(|worktree| !showing.draws_worktree(&worktree.path));
        lines.extend(trees.map(|worktree| worktree.oid.to_hex() + "\n"));
        if lines.is_empty() {
            return None;
        }
        lines.push_str("--not\n");
        let incoming = self.pending_commit().unwrap_or_default();
        lines.push_str(&inputs.starts(&incoming, &standing, true, refs).lines());
        Some(Ask {
            lines,
            head: inputs.head_tip(),
            tips: tips.clone(),
            room: options.limit.map_or(usize::MAX, |rows| rows as usize),
        })
    }

    /// What an answer to `ask` stands for: asked the same with the refs where
    /// they are now, git says the same. `None` before any refs read has said
    /// where that is.
    fn stands_for(&self, ask: &Ask) -> Option<u64> {
        (*relock(&self.refs_key)).map(|refs| {
            let mut key = DefaultHasher::new();
            (ask, refs).hash(&mut key);
            key.finish()
        })
    }

    /// The read on record, where `ask` is what it was asked.
    fn undrawn_on_record(&self, ask: &Ask) -> Option<Arc<Undrawn>> {
        let key = self.stands_for(ask)?;
        let held = Arc::clone(&self.lock_shared().undrawn);
        (held.read_for == Some(key)).then_some(held)
    }

    /// What only the hidden branches reach, for a pass that asks no git for
    /// it and walks the tags as `tags` says; `None` where every mark is not
    /// in without: git is to be asked, or the tags are left to the pass
    /// behind — the hidden history is cut at theirs, and the marks come down
    /// through it.
    pub(super) fn undrawn_held(
        &self,
        inputs: &WalkInputs,
        options: LogOptions,
        tips: &RemoteTips,
        tags: bool,
    ) -> Option<Arc<Undrawn>> {
        match self.undrawn_ask(inputs, options, tips) {
            None => Some(Arc::default()),
            Some(ask) if tags => self.undrawn_on_record(&ask),
            Some(_) => None,
        }
    }

    /// What only the hidden branches reach beside a walk from `inputs`, the
    /// marks carried down from `tips`; `None` where it could not be told —
    /// what was read before stands then, and the next pass asks again.
    pub(super) async fn read_undrawn(
        &self,
        inputs: &WalkInputs,
        options: LogOptions,
        tips: &RemoteTips,
        workdir: &Path,
        cancel: &CancellationToken,
    ) -> Option<Arc<Undrawn>> {
        let Some(ask) = self.undrawn_ask(inputs, options, tips) else {
            return Some(Arc::default());
        };
        if let Some(held) = self.undrawn_on_record(&ask) {
            return Some(held);
        }
        // Ahead of git's look: a ref moved since is the next listing's news.
        let read_for = self.stands_for(&ask);
        let cmd = GitCommand::new()
            .cwd(workdir)
            .args(["rev-list", "--date-order", "--parents"])
            .args(["--ignore-missing", "--stdin", "--"])
            .input(ask.lines);
        let mut reader = Reader::new(ask.tips, ask.room);
        let read = self
            .executor
            .run_streaming(cmd, cancel, &mut |bytes| reader.feed(bytes))
            .await;
        match read {
            Ok(_) => Some(Arc::new(reader.end(read_for))),
            Err(error) => {
                if !error.is_cancelled() {
                    tracing::warn!(%error, "could not read what the hidden branches reach");
                }
                None
            }
        }
    }

    /// Puts `undrawn` on record, and tells the consumer where that moved it:
    /// apart from the rows, which draw the same where only a hidden branch
    /// moved.
    pub(super) fn settle_undrawn(&self, shared: &mut Shared, undrawn: &Arc<Undrawn>) {
        let held = std::mem::replace(&mut shared.undrawn, Arc::clone(undrawn));
        let same = Arc::ptr_eq(&held, undrawn) || (held.is_empty() && undrawn.is_empty());
        if !same {
            let undrawn = Arc::clone(undrawn);
            self.sink.event(SessionEvent::UndrawnRead { undrawn });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> Oid {
        Oid::from_hex_str(&format!("{n:02x}").repeat(20)).expect("an id")
    }

    /// What `lines` read as, a remote standing on `tips`: git prints the
    /// parents that are not among them too.
    fn read(lines: &[&[u8]], tips: &[u8], room: usize) -> Undrawn {
        let tips = RemoteTips::new(tips.iter().map(|n| oid(*n)).collect());
        let mut reader = Reader::new(tips, room);
        let said: String = lines
            .iter()
            .map(|ids| {
                let ids: Vec<String> = ids.iter().map(|n| oid(*n).to_hex()).collect();
                ids.join(" ") + "\n"
            })
            .collect();
        // In pieces that end anywhere, as a pipe hands them over.
        for piece in said.as_bytes().chunks(7) {
            reader.feed(piece);
        }
        reader.end(None)
    }

    fn rows(undrawn: &Undrawn) -> Vec<(Oid, Vec<Oid>, bool)> {
        let rows = undrawn.rows();
        rows.map(|row| (row.oid, row.parents.to_vec(), row.published))
            .collect()
    }

    /// `9` and `8` on a hidden `origin/main`, a branch of one commit merged
    /// into it, and `5` on a hidden branch no remote has.
    const HIDDEN: [&[u8]; 4] = [&[9, 8, 7], &[8, 2], &[7, 1], &[5, 2]];

    #[test]
    fn each_commit_keeps_its_parents_and_whether_a_remote_has_it() {
        let read = read(&HIDDEN, &[9], usize::MAX);
        assert_eq!(
            rows(&read),
            [
                (oid(9), vec![oid(8), oid(7)], true),
                (oid(8), vec![oid(2)], true),
                (oid(7), vec![oid(1)], true),
                (oid(5), vec![oid(2)], false),
            ]
        );
        assert_eq!(read.row_of(&oid(5)).map(|row| row.published), Some(false));
        assert!(read.row_of(&oid(2)).is_none(), "the walk's own");
    }

    /// Where the hidden history meets the walk's, a remote's goes on.
    #[test]
    fn the_marks_go_on_where_the_hidden_history_meets_the_walk() {
        let mut seeds = read(&HIDDEN, &[9], usize::MAX).seeds().to_vec();
        seeds.sort();
        assert_eq!(seeds, [oid(1), oid(2)]);
        assert!(read(&HIDDEN, &[], usize::MAX).seeds().is_empty());
    }

    /// No more are kept than the graph's window draws, and what is past them
    /// still marks what is under it.
    #[test]
    fn a_window_of_them_is_kept_and_the_marks_come_through_the_rest() {
        let read = read(&HIDDEN, &[9], 1);
        assert_eq!(rows(&read).len(), 1);
        assert_eq!(read.seeds().len(), 2);
    }
}
