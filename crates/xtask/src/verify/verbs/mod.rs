//! The line each verb has to be caught saying, for the verbs whose
//! failure the camera cannot see (`Outcome::must_say`). A verb that fails
//! invisibly is one row here.
//!
//! The rows are data so `judgment::tests` can walk them:
//! `no_verb_is_claimed_twice` is what lets the tables be split by subject
//! (a chain of `match`es would answer a doubled verb silently), and
//! `every_verb_is_one_the_drivers_dispatch` catches a verb renamed on the
//! QML side. Which file a verb sits in carries no meaning — grep the verb.

mod claims;
mod diff;
mod fetch;
mod find;
mod github;
mod graph;
mod graph_walk;
mod identity;
mod judgment;
mod nav;
mod panes;
mod recover;
mod remote;
mod row;
mod sequencer;
mod stash;
mod switch;
mod window;

pub(super) use claims::claims_for;
pub(crate) use claims::verbs_with_claims;
pub(super) use judgment::must_say;
pub(crate) use judgment::{judgment_of, unreached_rows};
pub(crate) use row::Typed;
use row::{Arg, Verb};
