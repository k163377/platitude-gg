//! What a ref's or a graph row's menu is asked with beside its row's lead
//! and card (`GitFacts.menuOn`), each answered whole by the model that
//! knows it and handed on by QML as it was read: the commit the menu stands
//! on, by the graph (`GraphModel.commitStand`), and what a commit made here
//! would be, by the tab (`RepoTab.commitsHere`).

use platitude_core::Oid;
use platitude_core::identity::Recordable;
use platitude_core::menu::{History, Shallow};
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::wire::{Fields, Record, field, oid_arg, oid_text, optional_field};

/// The commit a menu stands on, off the commits read for the graph
/// (`GraphModel::stand_of`). The default is a row with no commit, of which
/// nothing is known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommitStand {
    /// `None` on a row with none, as on a branch with no commits yet.
    pub oid: Option<Oid>,
    /// How many parents it has, and how many its first parent has — what a
    /// squash of it folds into; each `None` where that commit has no row.
    pub parents: Option<u32>,
    pub parent_parents: Option<u32>,
    /// Where a shallow clone's history stops against it.
    pub shallow: Shallow,
    /// How the branch HEAD is on has it; `None` where those commits cannot
    /// say, which git answers at the press.
    pub history: Option<History>,
    /// A merge or a rebase onto it only moves HEAD's branch forward; `None`
    /// where they cannot say, and where it is not asked
    /// (`GraphModel.commitStand`).
    pub fast_forward: Option<bool>,
}

impl Record for CommitStand {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("oid", &oid_text(self.oid))
            .put_some("parents", self.parents.as_ref())
            .put_some("parentParents", self.parent_parents.as_ref())
            .put("shallow", self.shallow.word())
            .put("history", self.history.map_or("", History::word))
            .put_some("fastForward", self.fast_forward.as_ref())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            oid: oid_arg(&field::<String>(map, "oid")?),
            parents: optional_field(map, "parents")?,
            parent_parents: optional_field(map, "parentParents")?,
            shallow: Shallow::from_word(&field::<String>(map, "shallow")?),
            history: History::from_word(&field::<String>(map, "history")?),
            fast_forward: optional_field(map, "fastForward")?,
        })
    }
}

/// What a commit made in this tree would be, as the tab's last read of the
/// identity found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitsHere {
    /// Which of a commit's two people git has a name and an email for —
    /// [`Recordable::UNKNOWN`] before that read lands and after it failed.
    pub people: Recordable,
    /// A merge into the branch asked about makes a merge commit where it
    /// could fast-forward (`identity::MergeFf::never_onto`).
    pub merge_commits: bool,
}

impl Default for CommitsHere {
    fn default() -> Self {
        Self {
            people: Recordable::UNKNOWN,
            merge_commits: false,
        }
    }
}

impl Record for CommitsHere {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("author", &self.people.author)
            .put("committer", &self.people.committer)
            .put("mergeCommits", &self.merge_commits)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            people: Recordable {
                author: field(map, "author")?,
                committer: field(map, "committer")?,
            },
            merge_commits: field(map, "mergeCommits")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing known crosses as nothing known — no count of 0, no word that
    /// reads as an answer.
    #[test]
    fn a_commits_stand_round_trips_with_and_without_its_answers() {
        let known = CommitStand {
            oid: oid_arg(&"ab".repeat(20)),
            parents: Some(2),
            parent_parents: Some(0),
            shallow: Shallow::OnEdge,
            history: Some(History::PastMerge),
            fast_forward: Some(false),
        };
        for stand in [known, CommitStand::default()] {
            assert_eq!(CommitStand::from_map(&stand.to_map()), Some(stand));
        }
    }

    /// The row's commit is read as every object name is: a malformed one is
    /// a row with none.
    #[test]
    fn a_stand_on_no_object_name_is_on_no_commit() {
        let map = Fields::new()
            .put("oid", "not-an-object")
            .put("shallow", "")
            .put("history", "")
            .done();
        assert_eq!(CommitStand::from_map(&map), Some(CommitStand::default()));
    }

    /// A record that does not read is answered with the default
    /// (`wire::One`), which greys nothing for want of a person.
    #[test]
    fn what_commits_here_record_round_trips_and_is_unknown_by_default() {
        let here = CommitsHere {
            people: Recordable {
                author: false,
                committer: true,
            },
            merge_commits: true,
        };
        assert_eq!(CommitsHere::from_map(&here.to_map()), Some(here));
        assert_eq!(CommitsHere::default().people, Recordable::UNKNOWN);
    }
}
