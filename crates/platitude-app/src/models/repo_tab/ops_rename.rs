//! The name boxes' renames of a branch and a tag, each waited on by the box
//! it came from, with what its landing asks about over there (デザイン規約
//! §手元の改名の後のリモート). A stash entry's is the stash's (`ops_stash`),
//! a worktree's folder the worktree's (`state`).

use super::*;

use crate::ops::{Asked, Carry, NameBox, TagPair};

impl RepoTab {
    /// Behind `renameBranch`: `remote` is the remote the branch spoke for,
    /// read before the rename (empty for none) — its branch there is asked
    /// about once this one lands.
    pub(super) fn branch_rename(
        &mut self,
        from: String,
        to: String,
        at: NameBox,
        remote: String,
    ) -> bool {
        let carry = if remote.is_empty() {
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
