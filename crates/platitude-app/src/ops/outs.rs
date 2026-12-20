//! The writes out of one tab, each by its own footprint
//! (`platitude_core::footprint`): the menus and the doors hold back only
//! what one of them meets, and leave the rest pressable — the press queues
//! behind (`session::write` serves one write at a time).
//!
//! **One list per tab, held by the hub beside the tab's stand-in**
//! (`hub::Tab`) and shared with the tab's model, which takes it as it
//! attaches (`hub::outs_of`). Every press of the tab's models puts its
//! write on through the one door (`hub::ask`), inside the call that has the
//! session accept it: a menu opened in the same turn — whichever model
//! asked — holds back for it before the tab has drained a thing. A write
//! that started without going on there comes on as it starts, under the
//! footprint the session accepted it with (`TabMsg::WriteFootprint`); one
//! whose footprint never came is everything, as is the tab standing down
//! (`RepoTab::held_footprint`) — the safe side.
//! A fetch nobody asked for — the interval's, the opening's, the one
//! behind a refused push — reaches the ring alone (`TabMsg::AutoFetch`)
//! and is never out here: out, it would hold the push and every row
//! reading a remote branch on each interval, for as long as the network
//! takes. What such a press acts on is weighed again as it runs — a remote
//! branch's delete is leased to the commit the row showed
//! (`RemoteWrite::DeleteRemoteBranch`), and a plain push the fetch has put
//! behind is git's to turn down. An overwrite leased to git's own tracking
//! ref (`PushForce::WithTrackingLease`) is not: the fetch moves what it
//! leases to.
//!
//! A write is out from its ask to its settle, in the order it was asked
//! in: a menu holds back every write out ([`Outs::all`]) — those out as it
//! opened and the ones asked while it is up —, and stands again as each
//! settles (`ops::MenuStands`).
//! Whether git has answered it is [`Finished`]'s word, the one record of
//! it: the sink notes the answer on the session's thread, ahead of the
//! answer reaching the page. The Commit button waits only until the answer
//! is the page's (`hub::Gate::Commit`, [`Outs::unanswered`]).
//!
//! **A write whose session went stays out until git answers it, and —
//! where a session stands on the tab — until that session has read the
//! repository again for it** ([`Outs::close_all`]): an asked write runs to
//! its end after the close (`session::write`), and what it changes is
//! changing still — a page back on the tab holds for it as the one that
//! left did. Its settle never comes
//! (the sink is retired); git's answer does, noted by the sink whatever
//! became of the page ([`Finished`]). That answer is not on screen: the
//! session that went reads nothing behind it, and a push or a fetch tells no
//! other session. So where a session stands on the tab, the write stays out
//! while that session reads the repository again for it
//! (`RepoSession::read_for`), and leaves the list at that read's word
//! ([`Outs::settled`]); with none, it leaves at the answer — the next
//! session's opening reads it, and the page built on that session draws
//! nothing from before ([`Outs::prune_closed`]). A page that stays,
//! standing in another worktree of the repository, holds for it as that
//! worktree sees it ([`Outs::close_all_elsewhere`]): the old worktree's files
//! and HEAD are not its own, the branches, the tags, the remotes and the
//! stash are — and holds for one git had answered already too, whose reads
//! went with the session while its lists stay on the page. Back in the
//! worktree it was asked in, the page holds for it whole again
//! ([`AskedIn`]).
//!
//! **One list for every waiter of the tab**: the doors and the menus by
//! footprint, the Commit button and the diff's marks on the writes whose
//! answer is not the page's yet ([`Outs::unanswered`],
//! [`Outs::unanswered_ids`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use platitude_core::footprint::{Footprint, HeadThere, Reliance};

/// Whose word one write out settles at. One value, so no write can be read
/// for by a session that went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Asked by the session standing: its settle comes from that session.
    Here,
    /// Its session went: no settle of its own comes. Once git has answered
    /// it ([`Finished`]) — before the session went, or since — the session
    /// standing reads for it ([`Stage::Reading`]); with none standing, it
    /// is taken off ([`Outs::prune_closed`]).
    Closed,
    /// Its session went and git has answered it: the session standing
    /// reads again for it, and it settles at that read's word
    /// (`RepoSession::read_for`). A session that goes in turn takes that
    /// read with it, as it takes the reads behind an answer — for a page
    /// that stays, the next one makes it again
    /// ([`Outs::close_all_elsewhere`]).
    Reading,
}

/// One write out.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutWrite {
    id: u64,
    /// What it may change as the worktree the tab stands in sees it.
    footprint: Footprint,
    stage: Stage,
    /// Where it was asked, from the first time the tab stood elsewhere.
    asked_in: Option<AskedIn>,
    /// The tab stands in another worktree than the one it was asked in.
    away: bool,
}

/// The worktree a write out was asked in and its footprint read from there
/// and from elsewhere, taken as the tab first stands in another worktree
/// ([`Outs::close_all_elsewhere`]): wherever the tab stands next, the write
/// is read one way or the other, never from a reading of a reading.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AskedIn {
    tree: PathBuf,
    whole: Footprint,
    elsewhere: Footprint,
}

impl OutWrite {
    /// git has answered it, as `finished` noted.
    fn git_answered(&self, finished: &Finished) -> bool {
        self.stage == Stage::Reading || finished.has(self.id)
    }

    /// git's answer of it is the page's: one of the session standing,
    /// answered — the reads behind the answer are that session's, and what
    /// a press waits on them for is its own watch (`StageAhead`). One of a
    /// session that went is the page's only at the read made for it
    /// ([`Stage::Reading`]): the screen shows what it left only then.
    fn answered_here(&self, finished: &Finished) -> bool {
        self.stage == Stage::Here && finished.has(self.id)
    }
}

/// The writes out of one tab ([module docs](self)).
#[derive(Debug, Default)]
pub struct Outs {
    out: Vec<OutWrite>,
    /// git's answers, as the tab's sinks note them ([`Self::finished`]).
    finished: Arc<Finished>,
    /// Moves each time the list does.
    revision: u64,
}

impl Outs {
    /// `id` is out: under the footprint the session accepted it with where
    /// that is known (`footprint`), else everything until it is. A write
    /// already out takes the footprint it is told: one seen starting before
    /// its footprint was heard narrows to it.
    pub fn out(&mut self, id: u64, footprint: Option<Footprint>) {
        if let Some(out) = self.out.iter_mut().find(|out| out.id == id) {
            if let Some(footprint) = footprint
                && out.footprint != footprint
            {
                out.footprint = footprint;
                self.moved();
            }
            return;
        }
        self.out.push(OutWrite {
            id,
            footprint: footprint.unwrap_or_else(Footprint::everything),
            stage: Stage::Here,
            asked_in: None,
            away: false,
        });
        self.moved();
    }

    /// git turned `id` down before it changed anything — a plain
    /// `git branch --delete` of a branch not merged (`Answers::answered`):
    /// it holds nothing back from here to its settle, so the `-D` the
    /// refusal turns its row into goes under the menu still standing on it.
    pub fn turned_down_untouched(&mut self, id: u64) {
        if let Some(out) = self.out.iter_mut().find(|out| out.id == id)
            && !out.footprint.is_none()
        {
            out.footprint = Footprint::none();
            self.moved();
        }
    }

    /// `id` settled. Answers whether it may have moved the tree or HEAD.
    pub fn settled(&mut self, id: u64) -> bool {
        let tree = Reliance::tree_and_head();
        let moved_tree = self
            .out
            .iter()
            .any(|out| out.id == id && out.footprint.meets(&tree));
        let before = self.out.len();
        self.out.retain(|out| out.id != id);
        if self.out.len() != before {
            self.moved();
        }
        moved_tree
    }

    /// Where the tab's sinks note git's answers (`BridgeSink::noting`): every
    /// session's, so a write of one that went is known answered — it leaves
    /// at the read the session standing makes for it, or with none standing
    /// at its answer ([`Self::prune_closed`]).
    #[must_use]
    pub fn finished(&self) -> Arc<Finished> {
        Arc::clone(&self.finished)
    }

    /// The session standing went and its page with it
    /// (`Hub::let_go_of_session`): none of its writes settles now. One git
    /// answered already goes — its reads stop with the close, and so does a
    /// read it asked for a write of a session before it ([`Stage::Reading`]);
    /// the page that comes back is built over the next session's own reads —
    /// and each other stays until git answers it ([`Self::prune_closed`]).
    pub fn close_all(&mut self) {
        let before = self.out.len();
        self.out.retain(|out| !out.git_answered(&self.finished));
        let mut moved = self.out.len() != before;
        for out in &mut self.out {
            moved |= out.stage != Stage::Closed;
            out.stage = Stage::Closed;
        }
        if moved {
            self.moved();
        }
    }

    /// [`Self::close_all`] for a tab standing in another worktree of the
    /// repository, `to`, as it leaves `from` (`Hub::restand_tab`): each
    /// write out is read as `to` sees it — whole where it was asked
    /// there, else as another worktree sees it (`Footprint::elsewhere`),
    /// HEAD where the worktree it was asked in drew it as the tab first left
    /// it (`there`) ([`AskedIn`]). HEAD is not known there for a write asked
    /// after one still out that may move it, nor for any write once one
    /// that may move it is answered and not drawn yet — itself and those
    /// asked before it too: writes on the local and remote lanes may answer
    /// out of the order they were asked in.
    ///
    /// **One git answered stays out too**: the reads behind its answer went
    /// with the session, and a page that stays goes on showing the lists as
    /// they were before it. The session standing next reads for it as for
    /// one answered since ([`Self::prune_closed`]) — the rule a write of the
    /// session standing leaves by, at the read behind its answer —, and
    /// makes again the read the one that went was making for an older write
    /// ([`Stage::Reading`]).
    pub fn close_all_elsewhere(&mut self, there: HeadThere<'_>, from: &Path, to: &Path) {
        let mut there = if self
            .out
            .iter()
            .any(|out| out.git_answered(&self.finished) && out.footprint.may_move_head())
        {
            HeadThere::Unknown
        } else {
            there
        };
        for out in &mut self.out {
            out.stage = Stage::Closed;
            let moves_head = out.footprint.may_move_head();
            let asked_in = out.asked_in.get_or_insert_with(|| AskedIn {
                tree: from.to_path_buf(),
                whole: out.footprint.clone(),
                elsewhere: out.footprint.elsewhere(there),
            });
            out.away = !same_folder(&asked_in.tree, to);
            out.footprint = if out.away {
                asked_in.elsewhere.clone()
            } else {
                asked_in.whole.clone()
            };
            if moves_head {
                there = HeadThere::Unknown;
            }
        }
        if !self.out.is_empty() {
            self.moved();
        }
    }

    /// The writes of a session that went which git has answered
    /// ([`Finished`]) — since, or before it went from under a page that
    /// stayed ([`Self::close_all_elsewhere`]): taken off where no session
    /// stands to read what they left (`read_here` false), else kept out
    /// while it reads for them —
    /// answered, each once, for the caller to ask that read
    /// (`RepoSession::read_for`).
    pub fn prune_closed(&mut self, read_here: bool) -> Vec<u64> {
        // Read once: the sink notes answers on its own thread meanwhile.
        let heard: Vec<u64> = self
            .out
            .iter()
            .filter(|out| out.stage == Stage::Closed && self.finished.has(out.id))
            .map(|out| out.id)
            .collect();
        if !read_here {
            let before = self.out.len();
            self.out.retain(|out| !heard.contains(&out.id));
            if self.out.len() != before {
                self.moved();
            }
            return Vec::new();
        }
        for out in &mut self.out {
            if heard.contains(&out.id) {
                out.stage = Stage::Reading;
            }
        }
        heard
    }

    fn moved(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// What the writes of `ids` still out may change together.
    #[must_use]
    pub fn of(&self, ids: &[u64]) -> Footprint {
        self.out
            .iter()
            .filter(|out| ids.contains(&out.id))
            .fold(Footprint::none(), |all, out| all.union(&out.footprint))
    }

    /// What every write out may change together.
    #[must_use]
    pub fn all(&self) -> Footprint {
        self.out
            .iter()
            .fold(Footprint::none(), |all, out| all.union(&out.footprint))
    }

    /// Whether a write that has an operation standing as it runs, or takes
    /// one away (`Footprint::names_operation`), is out in the worktree the tab
    /// stands in: what stops there is read only once it has settled. One
    /// running in another worktree says nothing of this one's, though a
    /// replay holds this one's writes too (`Footprint::elsewhere`).
    #[must_use]
    pub fn operation_runs(&self) -> bool {
        self.out
            .iter()
            .any(|out| !out.away && out.footprint.names_operation())
    }

    /// What the writes whose answer is not the page's yet may change
    /// together: git's answer to come, or come for a session that went and
    /// not read again for ([`Stage::Reading`]).
    #[must_use]
    pub fn unanswered(&self) -> Footprint {
        self.out
            .iter()
            .filter(|out| !out.answered_here(&self.finished))
            .fold(Footprint::none(), |all, out| all.union(&out.footprint))
    }

    /// Whether the write `id` may move the tree or HEAD. One not on the list
    /// (seen starting where this tab did not ask) may.
    #[must_use]
    pub fn moves_tree(&self, id: u64) -> bool {
        self.meets(id, &Reliance::tree_and_head())
    }

    /// Whether the write `id` may change what `reliance` reads. One not on
    /// the list may.
    #[must_use]
    pub fn meets(&self, id: u64, reliance: &Reliance) -> bool {
        self.out
            .iter()
            .find(|out| out.id == id)
            .is_none_or(|out| out.footprint.meets(reliance))
    }

    /// Whether a write of the session standing is out: what a page settles
    /// for (`RepoTab.settling`) — one of a session that went settles never
    /// ([`Self::close_all`]).
    #[must_use]
    pub fn any_open(&self) -> bool {
        self.out.iter().any(|out| out.stage == Stage::Here)
    }

    /// Whether any write out may move the tree or HEAD.
    #[must_use]
    pub fn any_moves_tree(&self) -> bool {
        let tree = Reliance::tree_and_head();
        self.out.iter().any(|out| out.footprint.meets(&tree))
    }

    /// The writes whose answer is not the page's yet ([`Self::unanswered`]),
    /// by id: what the diff's marks wait on (`RepoTab::read_writes_out`).
    #[must_use]
    pub fn unanswered_ids(&self) -> Vec<u64> {
        self.out
            .iter()
            .filter(|out| !out.answered_here(&self.finished))
            .map(|out| out.id)
            .collect()
    }

    /// The writes out, by id, in the order they were asked.
    #[must_use]
    pub fn ids(&self) -> Vec<u64> {
        self.out.iter().map(|out| out.id).collect()
    }

    /// The writes out of the session standing, by id ([`Self::any_open`]).
    #[cfg(test)]
    #[must_use]
    pub fn open_ids(&self) -> Vec<u64> {
        self.out
            .iter()
            .filter(|out| out.stage == Stage::Here)
            .map(|out| out.id)
            .collect()
    }

    /// Moves each time the list does.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }
}

/// How many answered writes [`Finished`] keeps: far more than a tab answers
/// between one write's answer and its leaving the writes out — its settle,
/// or a session's that went the read for it. One let go earlier reads as
/// unanswered again: waited on to its settle, the safe side.
const FINISHED_KEPT: usize = 256;

/// The writes of a tab git has answered, as its session's sink hears them —
/// noted on the session's thread, the page's or none, retired or not: the
/// one record of git's answer to a write out ([`Outs`]), and the one word a
/// session that went still gives about the writes it was asked for
/// ([`Outs::close_all`]). The last [`FINISHED_KEPT`] of them.
#[derive(Debug, Default)]
pub struct Finished(std::sync::Mutex<std::collections::VecDeque<u64>>);

impl Finished {
    /// git answered `id`.
    pub fn note(&self, id: u64) {
        let mut ids = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        ids.push_back(id);
        while ids.len() > FINISHED_KEPT {
            ids.pop_front();
        }
    }

    /// Whether git answered `id` lately.
    #[must_use]
    pub fn has(&self, id: u64) -> bool {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&id)
    }
}

/// Whether two spellings name one folder: the tab's own and a worktree row's
/// differ in separator and case on Windows and macOS (`same_path_key`).
fn same_folder(a: &Path, b: &Path) -> bool {
    platitude_core::session::same_path_key(&a.to_string_lossy())
        == platitude_core::session::same_path_key(&b.to_string_lossy())
}
