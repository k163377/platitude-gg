//! The rows the window is showing as gone while git is being asked to
//! delete them (デザイン規約 §消す操作は先に画面から消す).

use platitude_core::session::Removed;

/// Which list a stood-in row was taken out of. One delete touches at most
/// one row of each (`Delete both` touches two lists under one write);
/// several deletes out at once each take their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    Branch,
    Remote,
    Tag,
    Stash,
    /// A worktree, by its path as git lists it.
    Worktree,
    /// What the graph draws of a worktree going on no branch: the chip with
    /// its folder's name. Rides on [`Row::Worktree`] — taken and put back
    /// with it; no list draws it alone.
    WorktreeChip,
    /// The branch a worktree going has out, which the graph's chip and the
    /// branches list mark as another worktree's (the chip's green frame and
    /// lock, the BRANCHES row's tree mark); the branch itself stays. A
    /// worktree's marks go with it (user decision — ask before changing).
    /// Rides on [`Row::Worktree`].
    WorktreeBranch,
}

impl Row {
    /// Which of them the sidebar section called `section` draws
    /// (`NavSectionModel::attach_section_feed` names the same words);
    /// `None` for a section that stands nothing in.
    #[must_use]
    pub fn drawn_by(section: &str) -> Option<Self> {
        match section {
            "branches" => Some(Self::Branch),
            "remotes" => Some(Self::Remote),
            "tags" => Some(Self::Tag),
            "stashes" => Some(Self::Stash),
            "worktrees" => Some(Self::Worktree),
            _ => None,
        }
    }

    /// The marks that ride on this row, taken and put back with it.
    fn riders(self) -> &'static [Row] {
        match self {
            Self::Worktree => &[Self::WorktreeChip, Self::WorktreeBranch],
            _ => &[],
        }
    }

    /// It rides on another row and answers for nothing on its own.
    fn rides(self) -> bool {
        matches!(self, Self::WorktreeChip | Self::WorktreeBranch)
    }
}

/// What is being shown as gone, per list — what the lists and the graph's
/// chips are drawn from: every delete out's names together, in the order
/// they were pressed; empty is nothing stood in for.
///
/// Named as the rows stay named while writes move them (a stash entry by
/// its commit, a ref by its short name), so a refusal puts back exactly
/// what the press took away, and a drop ahead renumbering the stash list
/// hides no other entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows {
    pub branch: Vec<String>,
    pub remote: Vec<String>,
    pub tag: Vec<String>,
    pub stash: Vec<String>,
    pub worktree: Vec<String>,
    /// [`Row::WorktreeChip`]: the folder's name of a worktree going on no
    /// branch.
    pub worktree_chip: Vec<String>,
    /// [`Row::WorktreeBranch`]: the branch a worktree going has out.
    pub worktree_branch: Vec<String>,
}

impl Rows {
    fn add(&mut self, row: Row, name: &str) {
        let seat = match row {
            Row::Branch => &mut self.branch,
            Row::Remote => &mut self.remote,
            Row::Tag => &mut self.tag,
            Row::Stash => &mut self.stash,
            Row::Worktree => &mut self.worktree,
            Row::WorktreeChip => &mut self.worktree_chip,
            Row::WorktreeBranch => &mut self.worktree_branch,
        };
        if !seat.iter().any(|held| held == name) {
            seat.push(name.to_string());
        }
    }
}

/// When the list that draws each kind of row last applied a reading — one
/// number per list: the three refs sections apply the same snapshot on
/// three separate turns, and a single newest-applied would let the branches
/// section answer for a tag row the tags section still shows old, bringing
/// the deleted row back until that section caught up.
#[derive(Debug, Default)]
struct Applied {
    branch: u64,
    remote: u64,
    tag: u64,
    stash: u64,
    worktree: u64,
}

impl Applied {
    /// A worktree's marks are drawn off the refs — the chip by the graph, the
    /// branch's mark by the branches list — so its row waits for the refs as
    /// well as its own listing: let go before them, a mark the refs still
    /// carry would stand again until they arrive.
    fn at(&self, row: Row) -> u64 {
        match row {
            Row::Branch => self.branch,
            Row::Remote => self.remote,
            Row::Tag => self.tag,
            Row::Stash => self.stash,
            Row::Worktree | Row::WorktreeChip | Row::WorktreeBranch => {
                self.worktree.min(self.branch)
            }
        }
    }

    /// Writes down a reading that list has drawn; the newest stands. The
    /// marks have no list of their own (`Row::drawn_by`).
    fn note(&mut self, row: Row, at: u64) {
        let seat = match row {
            Row::Branch => &mut self.branch,
            Row::Remote => &mut self.remote,
            Row::Tag => &mut self.tag,
            Row::Stash => &mut self.stash,
            Row::Worktree => &mut self.worktree,
            Row::WorktreeChip | Row::WorktreeBranch => return,
        };
        *seat = (*seat).max(at);
    }
}

/// The fence any reading of the session standing meets: every stamp is
/// positive, and a listing not drawn yet stands at zero ([`Applied`]).
const ANY_READING: u64 = 1;

/// One delete out: the rows it took off the screen, the write they are
/// waiting on, and how far that write has got.
#[derive(Debug)]
struct Delete {
    /// The write, as the bridge carries an `OperationId`.
    id: u64,
    rows: Vec<(Row, String)>,
    /// Whether that write has answered and git did it; a reading answers
    /// for the rows only after it has.
    landed: bool,
    /// The smallest stamp a listing that saw what this write left can
    /// carry (`WriteFinished::reads_from`), as the session standing numbers
    /// its reads: [`ANY_READING`] for a write of a session that went.
    reads_from: u64,
}

/// What the screen knows of a delete's rows beyond the names its write takes
/// away (`session::Removed`, [`rows_taken`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct Shown<'a> {
    /// A remote tag's row leaves with it: the remote alone had the name. One
    /// held here too keeps its row and loses the badge (`RefTagMenu`).
    pub far_tag_row: bool,
    /// A worktree's folder name and the branch it has out (empty for none):
    /// the chip with its folder's name goes where it is on no branch, the
    /// branch's mark as another worktree's where it has one out — the branch
    /// keeps its row.
    pub worktree: (&'a str, &'a str),
}

/// The rows the names a write takes away stand for on this screen: each
/// name's own row, a remote tag's only where the remote alone had it, and a
/// worktree's with its chip and its branch's mark ([`Shown`]).
#[must_use]
pub fn rows_taken(removes: &[Removed], shown: Shown<'_>) -> Vec<(Row, String)> {
    let mut rows = Vec::new();
    for removed in removes {
        match removed {
            Removed::Branch(name) => rows.push((Row::Branch, name.clone())),
            Removed::RemoteBranch(name) => rows.push((Row::Remote, name.clone())),
            Removed::Tag(name) => rows.push((Row::Tag, name.clone())),
            Removed::FarTag(name) => {
                if shown.far_tag_row {
                    rows.push((Row::Tag, name.clone()));
                }
            }
            Removed::Stash(oid) => rows.push((Row::Stash, oid.to_hex())),
            Removed::Worktree(path) => {
                let (name, branch) = shown.worktree;
                rows.push((Row::Worktree, path.clone()));
                if branch.is_empty() {
                    rows.push((Row::WorktreeChip, name.to_string()));
                }
                rows.push((Row::WorktreeBranch, branch.to_string()));
            }
        }
    }
    rows.retain(|(_, name)| !name.is_empty());
    rows
}

/// Every delete out, each from its press to the reading that proves it.
///
/// 1. [`Self::asked`] — the press. The rows go and the accepted id is
///    written down with them. Where none was accepted (the session is
///    closed) the rows stay put: only an answer puts them back.
/// 2. [`Self::answered`] — git's answer to that id alone (every stash
///    operation answers under the same word, and a fetch behind a press
///    answers in the middle of it). Refused, and that delete's rows come
///    straight back, so the refusal is about a row on screen; landed, and
///    they stay away.
/// 3. [`Self::look_again`] — a list has drawn a reading. Each row answers
///    off the list that draws it ([`Applied`]; a composite delete's two
///    rows go as their two lists reach them): the stash listing is a read
///    of its own, landing apart from the refs (`session::write`), so
///    measured against the refs' a dropped entry would be back until it lands.
///
/// Several deletes are out at once — the screen holds back only the presses
/// a write out may change (`RepoTab::door_waits_for`, core's
/// `menu::decide`), so a second remote branch's delete goes in while the
/// first is still on the network. Each is its own record: one's answer
/// moves only its rows, and a name two of them took stays gone while either
/// stands.
///
/// Only a listing that saw the write answers: the answer and the listings
/// arrive in no fixed order, and a read in flight when the write ended
/// would put the row back under the hand that had just taken it. Each
/// listing is stamped before git is spawned ([`Self::listing_applied`]),
/// and the answer names the smallest stamp that speaks for what it left
/// (`reads_from`, `session::Standing::fence`). The list writes the stamp
/// down when it puts the rows on screen — core having published a reading
/// says nothing about what the window shows.
///
/// A delete outlives the session it was asked of ([`Self::session_gone`]):
/// its write runs on, and git's answer and the read made for it come by
/// that write's id all the same ([`Self::read_for`]).
///
/// Known gap: a branch's `Delete both` deletes locally and then pushes,
/// and a failed remote half (a refused lease among them) answers with the
/// same one error as a refused local half — so a landed local delete is
/// put back too, until the refs read takes it away again. Telling them
/// apart needs a result per half from core, not taken for a rare road
/// (why local first: `RemoteWrite::DeleteBranchEverywhere`). A
/// tag's pair runs the remote half first, so there the put-back is right.
#[derive(Debug, Default)]
pub struct StandIn {
    deletes: Vec<Delete>,
    /// What each list has drawn. Kept across deletes ending, so a listing
    /// applied before an answer is still proof when the answer lands;
    /// thrown away only with the session ([`Self::session_gone`]).
    applied: Applied,
    /// Every delete's rows together, as the lists draw them ([`Self::rows`]).
    shown: Rows,
}

impl StandIn {
    /// Takes this press's rows off the screen, under the id the queue
    /// accepted its write with.
    pub fn asked(&mut self, rows: &[(Row, &str)], accepted: Option<u64>) {
        let Some(id) = accepted.filter(|id| *id != 0) else {
            tracing::debug!("delete the queue took nothing for leaves its rows where they are");
            return;
        };
        let rows: Vec<(Row, String)> = rows
            .iter()
            .filter(|(_, name)| !name.is_empty())
            .map(|(row, name)| (*row, (*name).to_string()))
            .collect();
        if rows.is_empty() {
            return;
        }
        self.deletes.push(Delete {
            id,
            rows,
            landed: false,
            reads_from: 0,
        });
        self.reshow();
    }

    /// git answered a write; only that write's own delete moves.
    ///
    /// A landing settles at once where a listing at or above `reads_from`
    /// was already applied — whichever of the two arrives second completes
    /// the pair.
    pub fn answered(&mut self, id: u64, failed: bool, reads_from: u64) {
        let Some(at) = self.deletes.iter().position(|delete| delete.id == id) else {
            return;
        };
        if failed {
            self.deletes.remove(at);
            self.reshow();
            return;
        }
        let delete = &mut self.deletes[at];
        delete.landed = true;
        delete.reads_from = reads_from;
        self.look_again();
    }

    /// The list that draws `row` applied a reading that looked at `at`.
    /// Only written down; [`Self::look_again`] decides what it answers for.
    pub fn listing_applied(&mut self, row: Row, at: u64) {
        self.applied.note(row, at);
    }

    /// A list has drawn what it was handed: ask every delete's rows whether
    /// the list that draws *each* has caught up.
    ///
    /// One door for all five, taking no list: a caller naming the list it
    /// came from could name it wrongly, and a stash edge sent to a refs
    /// door would leave the stash row standing for good.
    pub fn look_again(&mut self) {
        let applied = &self.applied;
        for delete in &mut self.deletes {
            if !delete.landed {
                continue;
            }
            let reads_from = delete.reads_from;
            let gone: Vec<Row> = delete
                .rows
                .iter()
                .map(|(row, _)| *row)
                .filter(|row| !row.rides() && applied.at(*row) >= reads_from)
                .collect();
            for row in gone {
                delete
                    .rows
                    .retain(|(held, _)| *held != row && !row.riders().contains(held));
            }
        }
        // A delete whose last own row went is over: its riders go with it,
        // and a late answer under its spent id moves nothing.
        self.deletes
            .retain(|delete| delete.rows.iter().any(|(row, _)| !row.rides()));
        self.reshow();
    }

    /// The session behind this tab is gone (`Hub::release_tab` /
    /// `Hub::restand_tab`), and with it every list that was drawing these
    /// rows and every number they were measured by: what the lists have
    /// drawn ([`Applied`]) answers for none of them.
    ///
    /// The rows stay gone — a page that stays (a tab stood in another
    /// worktree) would draw them back from the listing it holds — until the
    /// next session can say what their write left. `out` is the writes
    /// still out on the tab (`ops::Outs::ids`):
    ///
    /// - A delete among them git may still be at, or nothing has read what
    ///   it left: the next session's listings have its names until it lands,
    ///   which over the network, or over a worktree's folder, can be long.
    ///   Its rows wait for git's answer, which a refusal still gives
    ///   ([`Self::answered`]), and for the read made for it
    ///   ([`Self::read_for`]).
    /// - Any other was answered, and nobody reads for it: any reading of
    ///   the next session has what it left.
    ///
    /// Asked again with no session standing since, as a write leaves the
    /// writes out at its answer (`hub::Tab::prune_closed`).
    pub fn session_gone(&mut self, out: &[u64]) {
        self.applied = Applied::default();
        for delete in &mut self.deletes {
            delete.landed = !out.contains(&delete.id);
            delete.reads_from = ANY_READING;
        }
    }

    /// The session standing read the repository again for the write `id` of
    /// a session that went (`RepoSession::read_for`), and the lists have
    /// drawn what it read: a delete it was has nothing more to wait for. A
    /// refused one is not here any more — its answer comes first.
    pub fn read_for(&mut self, id: u64) {
        self.answered(id, false, ANY_READING);
    }

    /// The rows to draw as gone.
    pub fn rows(&self) -> &Rows {
        &self.shown
    }

    fn reshow(&mut self) {
        let mut shown = Rows::default();
        for delete in &self.deletes {
            for (row, name) in &delete.rows {
                shown.add(*row, name);
            }
        }
        self.shown = shown;
    }
}
