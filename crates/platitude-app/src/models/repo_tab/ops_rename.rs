//! The name boxes' renames of a branch and a tag, each waited on by the box
//! it came from, with what its landing asks about over there (デザイン規約
//! §手元の改名の後のリモート). A stash entry's is the stash's (`ops_stash`),
//! a worktree's folder the worktree's (`state`).

use platitude_core::footprint::Reliance;
use platitude_core::menu::{UpstreamName, UpstreamRead};

use super::*;

use crate::ops::{Asked, Carry, NameBox, Over, Renamed, TagPair};

impl RepoTab {
    /// Behind `renameBranch`: `remote` is the remote branch `from` spoke for,
    /// read before the rename (empty for none), which is asked about once
    /// this one lands — or left unread, with a write out that may change it
    /// ([`Self::carried`]).
    pub(super) fn branch_rename(
        &mut self,
        from: String,
        to: String,
        at: NameBox,
        remote: String,
    ) -> bool {
        let renamed = Renamed {
            tag: false,
            from: from.clone(),
            to: to.clone(),
        };
        let (upstream, read) = if remote.is_empty() {
            (UpstreamRead::Nothing, Carry::Nothing)
        } else {
            (
                UpstreamRead::Named(UpstreamName::Remote(&remote)),
                Carry::Branch {
                    remote: remote.clone(),
                    to: to.clone(),
                },
            )
        };
        let carry = self.carried(renamed, &upstream.measured_by(&from), read);
        let asked = self.ask_session(
            Gate::Open,
            NameWrite::RenameBranch {
                from,
                to,
                force: false,
            },
        );
        self.renamed_from(at, asked, carry)
    }

    /// What the rename `renamed` carries: what the press `read`, unless a
    /// write out may change what it was read off (`reading`) — then the
    /// press could not say. A write the session standing took ahead of the
    /// rename is through before it starts (`session::write`), so the
    /// listing the rename leaves has what that write left. One of a session
    /// the tab left may be running beside it still (`ops::Outs`): a push or
    /// a fetch, which takes no place in the worktree's order
    /// (`OperationKind::writes_here`), or a write asked in another worktree.
    /// The listing then says what stood as the rename landed, and nothing is
    /// asked for what comes after.
    fn carried(&self, renamed: Renamed, reading: &Reliance, read: Carry) -> Carry {
        if self.held_footprint(Over::All).meets(reading) {
            Carry::Unread(renamed)
        } else {
            read
        }
    }

    /// Behind `renameTag`: `tag`, the pair over there the rename carries
    /// (`RepoPage.renameTagRemote`), or none — or left unread, as
    /// [`Self::branch_rename`]'s is.
    pub(super) fn tag_rename(
        &mut self,
        from: String,
        to: String,
        at: NameBox,
        tag: Option<TagPair>,
    ) -> bool {
        let renamed = Renamed {
            tag: true,
            from: from.clone(),
            to: to.clone(),
        };
        let read = tag.map_or(Carry::Nothing, Carry::Tag);
        let carry = self.carried(renamed, &Reliance::tag_over_there(&from), read);
        let asked = self.ask_session(Gate::Open, NameWrite::RenameTag { from, to });
        self.renamed_from(at, asked, carry)
    }

    /// The box `at` waits on the rename the queue took under `asked`, and
    /// `carry` on its landing (`renameAnswers`). Answers whether it was
    /// taken.
    pub(super) fn renamed_from(&mut self, at: NameBox, asked: Option<u64>, carry: Carry) -> bool {
        self.answers.asked(asked, Asked::Rename { at, carry });
        asked.is_some()
    }
}
