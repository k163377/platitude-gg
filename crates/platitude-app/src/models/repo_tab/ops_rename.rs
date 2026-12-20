//! The name boxes' renames of a branch and a tag, each waited on by the box
//! it came from, with what its landing asks about over there (デザイン規約
//! §手元の改名の後のリモート). A stash entry's is the stash's (`ops_stash`),
//! a worktree's folder the worktree's (`state`).

use platitude_core::menu::{UpstreamName, UpstreamRead};

use super::*;

use crate::ops::{Asked, Carry, NameBox, Over, TagPair};

impl RepoTab {
    /// Behind `renameBranch`: `remote` is the remote branch `from` spoke for,
    /// read before the rename (empty for none), which is asked about once
    /// this one lands — or left unread, with a write out that may change it
    /// ([`Carry::Unread`]).
    pub(super) fn branch_rename(
        &mut self,
        from: String,
        to: String,
        at: NameBox,
        remote: String,
    ) -> bool {
        let carry = if self.upstream_may_move(&from, &remote) {
            Carry::Unread { to: to.clone() }
        } else if remote.is_empty() {
            Carry::Nothing
        } else {
            Carry::Branch {
                remote,
                to: to.clone(),
            }
        };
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

    /// Whether a write out may change what the branch `name` is measured
    /// against — by the listing the remote branch `reading`, empty for none
    /// (`UpstreamRead::measured_by`). The writes ahead of a rename are
    /// through before it starts (`session::write`), so the listing behind it
    /// has what they left.
    fn upstream_may_move(&self, name: &str, reading: &str) -> bool {
        let upstream = if reading.is_empty() {
            UpstreamRead::Nothing
        } else {
            UpstreamRead::Named(UpstreamName::Remote(reading))
        };
        self.held_footprint(Over::All)
            .meets(&upstream.measured_by(name))
    }

    /// Behind `renameTag`: `tag`, the pair over there the rename carries
    /// (`RepoPage.renameTagRemote`), or none.
    pub(super) fn tag_rename(
        &mut self,
        from: String,
        to: String,
        at: NameBox,
        tag: Option<TagPair>,
    ) -> bool {
        let asked = self.ask_session(Gate::Open, NameWrite::RenameTag { from, to });
        self.renamed_from(at, asked, tag.map_or(Carry::Nothing, Carry::Tag))
    }

    /// The box `at` waits on the rename the queue took under `asked`, and
    /// `carry` on its landing (`renameAnswers`). Answers whether it was
    /// taken.
    pub(super) fn renamed_from(&mut self, at: NameBox, asked: Option<u64>, carry: Carry) -> bool {
        self.answers.asked(asked, Asked::Rename { at, carry });
        asked.is_some()
    }
}
