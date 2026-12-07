//! One write's answer as the tab keeps it for the notify that carried it
//! (`RepoTab::write_answers`), and a name box's answer as QML reads it
//! (`RepoTab.renameAnswers`).

use platitude_core::OperationKind;
use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::encode::{Fields, Record, field, has_field, optional_record};
use crate::ops::{Carry, NameBox, Renamed, TagPair};

use super::Reported;

/// One write's answer as it arrived, for the readers that wait on a
/// particular one (`RepoTab::write_answers`), its meanings named on this
/// side of the bridge as `settle_write` names them for the group — a
/// press's own found by its id on the tab (`ops::Answers`), a run's by the
/// id its watch holds (`write_watch`). `head_seq` is the first report of
/// HEAD after the write (`TabMsg::WriteState::head_seq`), which a tip
/// landing arms on.
pub(super) struct WriteAnswer {
    /// The id the queue took the write under — what a run's watch holds,
    /// and what the command log's rows of it carry
    /// (`CommandsModel.noteReported`).
    pub(super) id: u64,
    /// Which write — the type itself; the word QML reads is made at the
    /// slot (`writeAnswerOp`).
    pub(super) kind: OperationKind,
    pub(super) stopped: bool,
    pub(super) failed: bool,
    /// git's own words where it was refused, empty where it landed — per
    /// answer, unlike `last_write_error`.
    pub(super) error: String,
    pub(super) at_tip: bool,
    pub(super) head_seq: u64,
    /// Who refused it — the far side, a hook, this end — per answer, since
    /// a drain can bring several. None where git's plain refusal is the
    /// command log's news (デザイン規約 §答えの要らない報せ).
    pub(super) report: Option<Reported>,
}

/// A renamed local branch's remote branch, `remote` / `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BranchPair {
    remote: String,
    to: String,
}

impl Record for BranchPair {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("remote", self.remote.as_str())
            .put("to", self.to.as_str())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            remote: field(map, "remote")?,
            to: field(map, "to")?,
        })
    }
}

/// One name box's answer (`RepoTab.renameAnswers`): `at`, where it stands
/// among this notify's answers; `graph`, it was asked from the graph's chip
/// (the left menu's row otherwise); `told`, that box still waits on it — no
/// later press was typed into it (`ops::Renamed::told`); `worktree`, a
/// worktree's folder renamed;
/// `follow`, the folder this tab stands in next, where it stood in that
/// worktree; `branch` (`{ remote, to }`) or `tag` (`{ remote, from, to,
/// oid }`), what a landed rename asks about over there. A field with
/// nothing to say is left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameAnswer {
    at: i32,
    graph: bool,
    told: bool,
    worktree: bool,
    follow: Option<String>,
    carry: Carry,
}

impl RenameAnswer {
    #[must_use]
    pub fn of(renamed: &Renamed<'_>) -> Self {
        Self {
            at: i32::try_from(renamed.at).unwrap_or(i32::MAX),
            graph: renamed.from == NameBox::Graph,
            told: renamed.told,
            worktree: renamed.worktree,
            follow: renamed.follow.map(str::to_string),
            carry: renamed.carry.clone(),
        }
    }
}

impl Record for RenameAnswer {
    fn to_map(&self) -> QVariantMap {
        let fields = Fields::new()
            .put("at", &self.at)
            .put("graph", &self.graph)
            .put("told", &self.told)
            .put("worktree", &self.worktree);
        let fields = match &self.follow {
            Some(follow) => fields.put("follow", follow.as_str()),
            None => fields,
        };
        match &self.carry {
            Carry::Nothing => fields,
            Carry::Branch { remote, to } => fields.put_record(
                "branch",
                Some(&BranchPair {
                    remote: remote.clone(),
                    to: to.clone(),
                }),
            ),
            Carry::Tag(pair) => fields.put_record("tag", Some(pair)),
        }
        .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        let follow = if has_field(map, "follow") {
            Some(field(map, "follow")?)
        } else {
            None
        };
        let branch = optional_record::<BranchPair>(map, "branch")?;
        let tag = optional_record::<TagPair>(map, "tag")?;
        let carry = match (branch, tag) {
            (None, None) => Carry::Nothing,
            (Some(BranchPair { remote, to }), None) => Carry::Branch { remote, to },
            (None, Some(pair)) => Carry::Tag(pair),
            (Some(_), Some(_)) => return None,
        };
        Some(Self {
            at: field(map, "at")?,
            graph: field(map, "graph")?,
            told: field(map, "told")?,
            worktree: field(map, "worktree")?,
            follow,
            carry,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_boxs_answer_round_trips_with_what_it_carries() {
        let answers = [
            RenameAnswer {
                at: 0,
                graph: false,
                told: true,
                worktree: false,
                follow: None,
                carry: Carry::Branch {
                    remote: "origin".into(),
                    to: "trunk".into(),
                },
            },
            RenameAnswer {
                at: 1,
                graph: true,
                told: false,
                worktree: false,
                follow: None,
                carry: Carry::Tag(TagPair {
                    remote: "origin".into(),
                    from: "v1".into(),
                    to: "v2".into(),
                    oid: "abc".into(),
                }),
            },
            RenameAnswer {
                at: 2,
                graph: true,
                told: true,
                worktree: true,
                follow: Some("C:/work/renamed".into()),
                carry: Carry::Nothing,
            },
        ];
        for answer in answers {
            assert_eq!(
                RenameAnswer::from_map(&answer.to_map()),
                Some(answer.clone())
            );
        }
        let bare = answers_without_follow();
        assert!(!has_field(&bare.to_map(), "follow"), "left out, not empty");
    }

    fn answers_without_follow() -> RenameAnswer {
        RenameAnswer {
            at: 3,
            graph: false,
            told: true,
            worktree: true,
            follow: None,
            carry: Carry::Nothing,
        }
    }
}
