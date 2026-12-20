//! What the page's presses wait on, and the names a rename carries over
//! there (`ops::Answers`), as QML reads them. The answers themselves are
//! the tab's (`repo_tab::answer`).

use qtbridge::qtbridge_type_lib::QVariantMap;

use crate::ops::{PressesOut, Renamed, TagPair, Waits};

use super::wire::{Fields, Record, field};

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

/// `tag` / `from` / `to`: what `RepoPage.absorbUnreadCarries` reads the
/// listing behind the rename by.
impl Record for Renamed {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("tag", &self.tag)
            .put("from", self.from.as_str())
            .put("to", self.to.as_str())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            tag: field(map, "tag")?,
            from: field(map, "from")?,
            to: field(map, "to")?,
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
    fn a_tags_pair_round_trips() {
        let pair = TagPair {
            remote: "origin".into(),
            from: "v1".into(),
            to: "v2".into(),
            oid: "abc".into(),
        };
        assert_eq!(TagPair::from_map(&pair.to_map()), Some(pair));
    }
}
