//! Where a move puts HEAD (`branch::CheckoutTarget`), as the page holds the
//! move it is about to send (`GitFacts.switchMove`) and hands it to `RepoTab.checkout`
//! as it was read.

use platitude_core::branch::CheckoutTarget;
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::wire::{Fields, Record, field, optional_record};

/// What a press on a ref adds up to (`offers::switch_action`), as the page
/// branches on it: the action's word (`holder` / `switch` / `materialize`
/// / `move`, `""` for none) and, where the move is a plain checkout, the
/// checkout it sends (`SwitchAction::checkout`) — left out for the others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwitchMove {
    pub action: String,
    pub checkout: Option<CheckoutTarget>,
}

impl Record for SwitchMove {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("action", &self.action)
            .put_record("checkout", self.checkout.as_ref())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            action: field(map, "action")?,
            checkout: optional_record(map, "checkout")?,
        })
    }
}

/// A branch a press made off a remote branch and git set to track nothing
/// (`SessionEvent::NotTracking`), as the page says it: the branch, the
/// remote branch as its row lists it, the menu's word for why
/// (`menu::Why::branch_there` of whose the reading is), empty for none, and
/// the remotes that fetch into it, by name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NotTracked {
    pub local: String,
    pub reading: String,
    pub why: String,
    pub fetchers: Vec<String>,
}

impl Record for NotTracked {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("local", &self.local)
            .put("reading", &self.reading)
            .put("why", &self.why)
            .put("fetchers", &self.fetchers)
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            local: field(map, "local")?,
            reading: field(map, "reading")?,
            why: field(map, "why")?,
            fetchers: field(map, "fetchers")?,
        })
    }
}

/// `kind` — `branch` lands on a local branch, `remote` makes `local` at
/// the commit `at` and sets it to track `reading` (the remote-tracking ref
/// as the listing names it) — and `local`, the branch every move lands on,
/// beside the variant's own parts. A branch moved to a commit first is
/// core's own step (`TreeWrite::CheckoutMovingBranch`): no press hands one
/// over, and its `force` does not read back.
impl Record for CheckoutTarget {
    fn to_map(&self) -> QVariantMap {
        match self {
            Self::Branch { name } => Fields::new().put("kind", "branch").put("local", name),
            Self::Create { local, at, reading } => Fields::new()
                .put("kind", "remote")
                .put("local", local)
                .put("at", &at.to_hex())
                .put("reading", reading.short()),
            Self::ForceCreate { local, .. } => {
                Fields::new().put("kind", "force").put("local", local)
            }
        }
        .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        let kind: String = field(map, "kind")?;
        let local: String = field(map, "local")?;
        Some(match kind.as_str() {
            "branch" => Self::Branch { name: local },
            "remote" => {
                let at: String = field(map, "at")?;
                let reading: String = field(map, "reading")?;
                Self::Create {
                    local,
                    at: super::wire::oid_arg(&at)?,
                    reading: platitude_core::remote::TrackingRef::listed(&reading),
                }
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::Optional;
    use qtbridge::QVariantConvertible;

    fn made() -> CheckoutTarget {
        CheckoutTarget::Create {
            local: "feat".into(),
            at: platitude_core::Oid::from_hex_str(&"b".repeat(40)).expect("an object name"),
            reading: platitude_core::remote::TrackingRef::listed("origin/feat"),
        }
    }

    fn back(asked: &CheckoutTarget) -> Option<CheckoutTarget> {
        let held = Optional::some(asked.clone());
        <Optional<CheckoutTarget> as QVariantConvertible>::try_from_qvariant(&held.to_qvariant())
            .and_then(|read| read.as_ref().cloned())
    }

    #[test]
    fn every_move_a_press_sends_round_trips() {
        let branch = CheckoutTarget::Branch {
            name: "main".into(),
        };
        for asked in [branch, made()] {
            assert_eq!(back(&asked), Some(asked));
        }
    }

    /// The one move that takes commits off a branch asks first, so none
    /// reads back off the page as a plain checkout.
    #[test]
    fn a_branch_moved_first_is_no_checkout_of_the_pages() {
        let moved = CheckoutTarget::ForceCreate {
            local: "feat".into(),
            start: platitude_core::Oid::from_hex_str(&"a".repeat(40)).expect("an object name"),
        };
        assert_eq!(back(&moved), None);
    }

    #[test]
    fn a_branch_left_tracking_nothing_round_trips() {
        let told = NotTracked {
            local: "main".into(),
            reading: "gone/main".into(),
            why: "shared".into(),
            fetchers: vec!["mirror".into(), "origin".into()],
        };
        assert_eq!(NotTracked::from_map(&told.to_map()), Some(told));
    }

    /// The checkout rides the action where there is one, and a move that
    /// sends none reads back with none.
    #[test]
    fn a_switch_move_round_trips_with_and_without_its_checkout() {
        for asked in [
            SwitchMove {
                action: "materialize".into(),
                checkout: Some(made()),
            },
            SwitchMove {
                action: "holder".into(),
                checkout: None,
            },
        ] {
            assert_eq!(SwitchMove::from_map(&asked.to_map()), Some(asked));
        }
    }
}
