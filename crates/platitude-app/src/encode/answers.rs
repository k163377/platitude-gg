//! What the page's presses wait on and the name boxes' answers
//! (`ops::Answers`), as QML reads them.

use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::ops::{Carry, NameBox, PressesOut, Renamed, TagPair, Waits};

use super::wire::{Fields, Record, field, has_field, optional_record};

/// `planRun` / `worktreeMove` / `diff` / `recover` — each a press out until
/// its own answer ([`Waits`]) — and `doorsHeld` (`RepoTab.pressesOut`).
impl Record for PressesOut {
    fn to_map(&self) -> QVariantMap {
        let waits = &self.waits;
        Fields::new()
            .put("planRun", &waits.plan_run)
            .put("worktreeMove", &waits.worktree_move)
            .put("diff", &waits.diff)
            .put("recover", &waits.recover)
            .put("doorsHeld", &self.doors_held)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            waits: Waits {
                plan_run: field(map, "planRun")?,
                worktree_move: field(map, "worktreeMove")?,
                diff: field(map, "diff")?,
                recover: field(map, "recover")?,
            },
            doors_held: field(map, "doorsHeld")?,
        })
    }
}

/// `remote` / `from` / `to` / `oid`, as `RepoPage.renameTagRemote` builds
/// it for `renameTag` and its landing hands it back.
impl Record for TagPair {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("remote", self.remote.as_str())
            .put("from", self.from.as_str())
            .put("to", self.to.as_str())
            .put("oid", self.oid.as_str())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            remote: field(map, "remote")?,
            from: field(map, "from")?,
            to: field(map, "to")?,
            oid: field(map, "oid")?,
        })
    }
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
    fn the_presses_out_round_trip() {
        let out = PressesOut {
            waits: Waits {
                plan_run: true,
                worktree_move: false,
                diff: true,
                recover: false,
            },
            doors_held: true,
        };
        assert_eq!(PressesOut::from_map(&out.to_map()), Some(out));
    }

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
