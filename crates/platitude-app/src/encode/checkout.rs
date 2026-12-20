//! Where a move puts HEAD (`branch::CheckoutTarget`), as the page holds the
//! move it is about to send (`GitFacts.switchMove` / `moveOnto`) and hands it to
//! `RepoTab.checkout` as it was read.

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
/// as the listing names it), `force` moves `local` to the commit `start`
/// first — and `local`, the branch every move lands on, beside the
/// variant's own parts.
impl Record for CheckoutTarget {
    fn to_map(&self) -> QVariantMap {
        match self {
            Self::Branch { name } => Fields::new().put("kind", "branch").put("local", name),
            Self::Create { local, at, reading } => Fields::new()
                .put("kind", "remote")
                .put("local", local)
                .put("at", &at.to_hex())
                .put("reading", reading.short()),
            Self::ForceCreate { local, start } => Fields::new()
                .put("kind", "force")
                .put("local", local)
                .put("start", &start.to_hex()),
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
            "force" => {
                let start: String = field(map, "start")?;
                Self::ForceCreate {
                    local,
                    start: super::wire::oid_arg(&start)?,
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

    #[test]
    fn every_move_round_trips() {
        let moves = [
            CheckoutTarget::Branch {
                name: "main".into(),
            },
            made(),
            CheckoutTarget::ForceCreate {
                local: "feat".into(),
                start: platitude_core::Oid::from_hex_str(&"a".repeat(40)).expect("an object name"),
            },
        ];
        for asked in moves {
            let held = Optional::some(asked.clone());
            let back = <Optional<CheckoutTarget> as QVariantConvertible>::try_from_qvariant(
                &held.to_qvariant(),
            );
            assert_eq!(back.and_then(|b| b.as_ref().cloned()), Some(asked));
        }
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
