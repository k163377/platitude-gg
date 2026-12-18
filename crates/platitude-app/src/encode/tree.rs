//! Where the worktree stands, as one value QML hands on and never builds
//! (`WorktreeModel.reading`).

use platitude_core::offers::TreeStanding;
use platitude_core::worktrees::{Keeper, KeptBranch};
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::wire::{Fields, One, Record, field};

/// What the menus and the message boxes read of the worktree: what core's
/// rules stand on, and what the rows draw beside them. One record, so a
/// menu raised under a command keeps the whole of it as it stood
/// (`RepoPage.treeAtAsk`).
///
/// Its fields are flat, under `WorktreeModel`'s own property names: QML
/// reads `tree.branch` off a kept one as off the model, and a slot taking
/// [`TreeStanding`] reads its part of the same map, leaving the rest. The
/// branch a stopped operation keeps goes as two of its own (`keptBranch`,
/// `keptBy`), which only core's rules read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeReading {
    pub standing: TreeStanding,
    /// The stopped operation in git's spelling, which the reason of a row
    /// greyed for it is said from (`WorktreeModel.opName`); empty while
    /// nothing stands.
    pub op_name: String,
    /// Unmerged paths here, which the carried work's apply row greys on
    /// (`CommitMenuState.standCarried`); core's rules read the move's gate
    /// instead ([`TreeStanding::moves_blocked`]).
    pub conflict_count: i32,
    pub unborn: bool,
    pub hard_reset_takes: i32,
    pub hard_reset_not_copied: bool,
    pub head_reached_elsewhere: bool,
    pub stash_standing: String,
    pub not_copied: Vec<String>,
    /// The file rows, by key (`<bucket>:<path>`), whose discard git fails
    /// on for want of Git LFS (`WorktreeModel::discard_stuck`).
    pub discard_stuck: Vec<String>,
    /// The paths whose stash git fails on for want of Git LFS
    /// (`WorktreeModel::stash_stuck`).
    pub stash_stuck: Vec<String>,
}

pub type Reading = One<TreeReading>;

/// A standing with nothing else read beside it.
impl From<TreeStanding> for TreeReading {
    fn from(standing: TreeStanding) -> Self {
        Self {
            standing,
            ..Self::default()
        }
    }
}

/// The standing alone (`WorktreeModel.standing`).
pub type Standing = One<TreeStanding>;

/// [`TreeStanding`]'s fields — written once, for both records.
fn put_standing(fields: Fields, standing: &TreeStanding) -> Fields {
    fields
        .put("branch", &standing.branch)
        .put("detached", &standing.detached)
        .put("headOid", &standing.head_oid)
        .put("opText", &standing.op_text)
        .put("opEditing", &standing.op_editing)
        .put("movesBlocked", &standing.moves_blocked)
        .put("upstream", &standing.upstream)
        .put("upstreamCounted", &standing.upstream_counted)
        .put("upstreamHere", &standing.upstream_here)
        .put("pullBlocked", &standing.diverged)
        .put(
            "keptBranch",
            standing
                .kept
                .as_ref()
                .map_or("", |kept| kept.branch.as_str()),
        )
        .put(
            "keptBy",
            standing.kept.as_ref().map_or("", |kept| kept.by.as_str()),
        )
}

fn read_standing(map: &QVariantMap) -> Option<TreeStanding> {
    Some(TreeStanding {
        branch: field(map, "branch")?,
        detached: field(map, "detached")?,
        head_oid: field(map, "headOid")?,
        op_text: field(map, "opText")?,
        op_editing: field(map, "opEditing")?,
        moves_blocked: field(map, "movesBlocked")?,
        upstream: field(map, "upstream")?,
        upstream_counted: field(map, "upstreamCounted")?,
        upstream_here: field(map, "upstreamHere")?,
        diverged: field(map, "pullBlocked")?,
        kept: read_kept(map)?,
    })
}

/// The kept branch back: none where its name is empty, the whole record
/// refused where the operation's word is none core knows.
fn read_kept(map: &QVariantMap) -> Option<Option<KeptBranch>> {
    let branch: String = field(map, "keptBranch")?;
    if branch.is_empty() {
        return Some(None);
    }
    let by = Keeper::from_word(&field::<String>(map, "keptBy")?)?;
    Some(Some(KeptBranch { branch, by }))
}

/// What a `GitFacts` slot takes: the part of a [`TreeReading`] the rules
/// read.
impl Record for TreeStanding {
    fn to_map(&self) -> QVariantMap {
        put_standing(Fields::new(), self).done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        read_standing(map)
    }
}

impl Record for TreeReading {
    fn to_map(&self) -> QVariantMap {
        put_standing(Fields::new(), &self.standing)
            .put("opName", &self.op_name)
            .put("conflictCount", &self.conflict_count)
            .put("unborn", &self.unborn)
            .put("hardResetTakes", &self.hard_reset_takes)
            .put("hardResetNotCopied", &self.hard_reset_not_copied)
            .put("headReachedElsewhere", &self.head_reached_elsewhere)
            .put("stashStanding", &self.stash_standing)
            .put("notCopied", &self.not_copied)
            .put("discardStuck", &self.discard_stuck)
            .put("stashStuck", &self.stash_stuck)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            standing: read_standing(map)?,
            op_name: field(map, "opName")?,
            conflict_count: field(map, "conflictCount")?,
            unborn: field(map, "unborn")?,
            hard_reset_takes: field(map, "hardResetTakes")?,
            hard_reset_not_copied: field(map, "hardResetNotCopied")?,
            head_reached_elsewhere: field(map, "headReachedElsewhere")?,
            stash_standing: field(map, "stashStanding")?,
            not_copied: field(map, "notCopied")?,
            discard_stuck: field(map, "discardStuck")?,
            stash_stuck: field(map, "stashStuck")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qtbridge::QVariantConvertible;

    fn reading() -> TreeReading {
        TreeReading {
            standing: TreeStanding {
                branch: "feature/日本語".into(),
                detached: false,
                head_oid: "abc123".into(),
                op_text: "MERGING".into(),
                op_editing: true,
                moves_blocked: true,
                upstream: "origin/feature/日本語".into(),
                upstream_counted: true,
                upstream_here: false,
                diverged: true,
                kept: Some(KeptBranch {
                    branch: "release/日本語".into(),
                    by: Keeper::Bisect,
                }),
            },
            op_name: "merge".into(),
            conflict_count: 2,
            unborn: true,
            hard_reset_takes: 3,
            hard_reset_not_copied: true,
            head_reached_elsewhere: true,
            stash_standing: "conflicts".into(),
            not_copied: vec!["big.bin".into()],
            discard_stuck: vec!["staged:big.bin".into()],
            stash_stuck: vec!["big.bin".into()],
        }
    }

    #[test]
    fn a_reading_round_trips() {
        let held = Reading::new(reading());
        let back = <Reading as QVariantConvertible>::try_from_qvariant(&held.to_qvariant());
        assert_eq!(back.map(|b| (*b).clone()), Some(reading()));
    }

    /// What a slot taking the standing alone receives of a whole reading.
    #[test]
    fn the_standing_reads_out_of_a_whole_reading() {
        let held = Reading::new(reading());
        let standing =
            <One<TreeStanding> as QVariantConvertible>::try_from_qvariant(&held.to_qvariant());
        assert_eq!(standing.map(|s| (*s).clone()), Some(reading().standing));
    }
}
