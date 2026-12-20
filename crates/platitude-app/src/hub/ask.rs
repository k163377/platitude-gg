//! The one door a write leaves the application by ([`ask`]), what holds a
//! press back at it ([`Gate`]), and the writes it has out per tab
//! ([`outs_of`], `ops::Outs`).
//!
//! **A write is out from inside the call that has the session accept it**:
//! the session accepts, and the tab's list takes it under the footprint it
//! was accepted with, before anything else on this thread can ask what is
//! out — a menu opened in the same turn, by whichever model, holds back
//! for it. The tab is told after (`TabMsg::OutsMoved`) and reads again
//! what it keeps off the list — the Commit button's wait
//! (`RepoTab::outs_heard`).
//!
//! **Every press names its gate.** A door's and the Commit button's are one
//! rule on both sides ([`gate_held`]): the button reads it
//! (`RepoTab.doorWaits`, `RepoTab.commitWaits`) and [`ask`] turns the press
//! away on it before the session hears of it — a QML `enabled` that lags a
//! turn shows the wait, and cannot let the write through. A menu row's
//! press passes here ([`Gate::Open`]): its line is what waits, standing
//! again a turn after the writes out move (`MenuLines`), and what keeps a
//! press made in that turn from acting on what moved is the write's own
//! check as it runs — the HEAD its press saw (`session::HeadSeen`) for a
//! row's write that acts on HEAD's branch (a merge, a pull, a replay, a
//! reset), that no operation stands for one git would lay into it or put it
//! down with (`report::StopPress`), the commit for a delete on a remote, the
//! entry for a stash's; a branch or a tag deleted here goes on the discard
//! record with the commit it was at. The Commit button, the details pane's
//! save and a rebase plan's run, whose doors wait until what moved the tree or
//! HEAD is the page's, have their write check the HEAD they saw too, and, as
//! every press on a stopped operation, the stop — or that there was none
//! (`integrate::StopSeen`): a door knows nothing of a terminal.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use platitude_core::doors::Door;
use platitude_core::footprint::Footprint;
use platitude_core::session::{Accepted, Write};

use super::{Hub, TabMsg};

/// What holds a press back at [`ask`], before its write goes to the
/// session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate<'a> {
    /// One of the doors (`platitude_core::doors`): held while a write out
    /// meets what it relies on, from its ask to its settle — the reads
    /// behind it tell what the press was made on — HEAD where the tab's
    /// worktree drew it (`hub::drawn_tree`).
    Door(Door<'a>),
    /// The Commit button (`Door::Commit`): held while a write out meets what
    /// it relies on until git's answer is the page's (`Outs::unanswered` —
    /// for a session's that went, at the read made for it), and while a
    /// press has the index's writes held back (`StageAhead::index_unseen`) —
    /// what it commits is the index, read again by then. Amending, until
    /// such a write settles: its `already pushed` tag is read again only
    /// with the rest.
    Commit { amend: bool },
    /// No door holds the press here. Why a press passes no door comes to
    /// one of these, which nothing reads — they pass alike:
    ///
    /// - a menu row's: its line waits in the menu on what the row relies on
    ///   (`menu::decide`, `MenuLines`), and the write checks what it acts on
    ///   as it runs (the module's doc). A row whose press is a door's too
    ///   names that door, which relies on no more than the row does;
    /// - a stage, unstage or discard of rows, the diff's marks among them:
    ///   the rows a press out holds wait as marked (`StageAhead`,
    ///   `diffPressable`), and the index's writes queue behind each other;
    /// - a form's or a name box's: a name, a URL, a place or a tool typed in
    ///   and sent on its button (the rename boxes, the remote's form, the
    ///   worktree's, `Create tag here…`, the merge tool's setting);
    /// - the answer to a question an earlier press raised (where the remote
    ///   branch goes after a rename): the question stands on what it was
    ///   raised on;
    /// - the band's fetch pressed while the fetches have stopped: the press
    ///   resumes them, and the fetch it asks at once queues as the
    ///   interval's would — never a write the press reads anything for.
    ///
    /// Not the `-D` a refused plain delete turned its row into: that goes
    /// through the delete's door, which the refusal no longer holds — git
    /// refuses `-d` before it deletes anything (`Outs::turned_down_untouched`).
    ///
    /// One gate, not one per reason: a slot serving two of them — a row and
    /// a question's answer — could name only one.
    Open,
}

/// Whether `gate` holds its press back on tab `tab_id` now ([`Gate`]), as
/// the writes out stand — the caller prunes what went first
/// ([`prune_closed`]). A tab this hub does not have holds nothing — nothing
/// can be asked there.
fn holds(tab_id: i32, gate: Gate<'_>) -> bool {
    if gate == Gate::Open {
        return false;
    }
    let Some((outs, index_unseen)) = Hub::with(|hub| {
        hub.tabs
            .get(&tab_id)
            .map(|tab| (Rc::clone(&tab.outs), tab.stage_ahead.index_unseen()))
    })
    .flatten() else {
        return false;
    };
    let tree = super::drawn_tree(tab_id);
    let outs = outs.borrow();
    gate_held(
        gate,
        &outs.all(),
        &outs.unanswered(),
        index_unseen,
        tree.head(),
    )
}

/// [`holds`] over what is out (`out`), what of it has no answer the page
/// has yet (`unanswered`, `Outs::unanswered`) and whether a press holds the
/// index's writes back.
pub(crate) fn gate_held(
    gate: Gate<'_>,
    out: &Footprint,
    unanswered: &Footprint,
    index_unseen: bool,
    head: platitude_core::doors::Head<'_>,
) -> bool {
    match gate {
        Gate::Door(door) => out.meets(&door.relies(head)),
        Gate::Commit { amend: false } => {
            index_unseen || unanswered.meets(&Door::Commit { amend: false }.relies(head))
        }
        Gate::Commit { amend: true } => {
            index_unseen || out.meets(&Door::Commit { amend: true }.relies(head))
        }
        Gate::Open => false,
    }
}

/// Asks tab `tab_id`'s session for `write` through `gate`, and puts it on
/// the tab's writes out. `None` in a stand ([`super::stands_down`]) or where
/// the gate holds it ([`holds`]) — the session never hears of it — with no
/// session, or a closed one: nothing is out then.
pub fn ask(tab_id: i32, gate: Gate<'_>, write: impl Into<Write>) -> Option<Accepted> {
    prune_closed(tab_id);
    // In a stand every press waits, whichever model's — the one place a
    // stand turns a press away (`hub::Stand`).
    if super::stands_down(tab_id) {
        tracing::debug!(
            ?gate,
            "turned away: the tab stands in a worktree that has not answered"
        );
        return None;
    }
    if holds(tab_id, gate) {
        tracing::debug!(?gate, "turned away at its gate: a write out meets it");
        return None;
    }
    let (session, outs, feeds) = Hub::with(|hub| {
        let tab = hub.tabs.get(&tab_id)?;
        Some((
            tab.session.clone()?,
            Rc::clone(&tab.outs),
            Arc::clone(&tab.feeds),
        ))
    })??;
    // Out of the hub's borrow: the session plans the write as it accepts
    // it, and a plan may read what the screen drew (`session::leaving`).
    let accepted = session.submit(write)?;
    outs.borrow_mut()
        .out(accepted.id.as_u64(), Some(accepted.footprint.clone()));
    feeds.tab.push(TabMsg::OutsMoved);
    Some(accepted)
}

/// [`ask`] for a press of a model other than the tab's own, which the tab
/// waits on until its answer as `asked` (`TabMsg::Pressed`).
pub fn ask_pressed(
    tab_id: i32,
    gate: Gate<'_>,
    write: impl Into<Write>,
    asked: crate::ops::Asked,
) -> Option<Accepted> {
    let accepted = ask(tab_id, gate, write)?;
    let id = accepted.id.as_u64();
    if let Some(feeds) =
        Hub::with(|hub| hub.tabs.get(&tab_id).map(|tab| Arc::clone(&tab.feeds))).flatten()
    {
        feeds.tab.push(TabMsg::Pressed { id, asked });
    }
    Some(accepted)
}

/// The writes of tab `tab_id`'s sessions that went, as git answers them
/// (`ops::Outs::prune_closed`): the session standing reads again for each,
/// and each leaves the writes out at that read's word
/// (`RepoSession::read_for`); with none standing, at the answer.
pub fn prune_closed(tab_id: i32) {
    let Some((session, reads)) = Hub::with(|hub| {
        let tab = hub.tabs.get_mut(&tab_id)?;
        let reads = tab.prune_closed();
        Some((tab.session.clone(), reads))
    })
    .flatten() else {
        return;
    };
    // Out of the hub's borrow, as every call into a session is.
    if let Some(session) = session {
        for id in reads {
            session.read_for(id);
        }
    }
}

/// Tab `tab_id`'s writes out, for its model to read and settle
/// (`RepoTab::attach_feed`). `None` for a tab this hub does not have.
pub fn outs_of(tab_id: i32) -> Option<Rc<RefCell<crate::ops::Outs>>> {
    Hub::with(|hub| hub.tabs.get(&tab_id).map(|tab| Rc::clone(&tab.outs))).flatten()
}

#[cfg(test)]
mod tests {
    use platitude_core::footprint::Scope;
    use platitude_core::offers::TreeStanding;
    use platitude_core::remote::TrackingRef;

    use super::*;

    /// A stash entry's door (`Door::StashEntry`): what a write on the stash
    /// list holds wherever it was asked.
    fn an_entry() -> Door<'static> {
        Door::StashEntry {
            entry: platitude_core::Oid::from_hex_str(&"1".repeat(40)).expect("an oid"),
        }
    }

    fn on(branch: &str) -> TreeStanding {
        TreeStanding {
            branch: branch.to_string(),
            ..TreeStanding::default()
        }
    }

    /// A door holds its press from the ask to the settle of a write meeting
    /// it, answered or not, and never for a write that does not.
    #[test]
    fn a_door_holds_through_the_settle_of_a_write_meeting_it() {
        let tree = on("main");
        let push = Footprint::of([
            Scope::Tracking(TrackingRef::listed("origin/main")),
            Scope::Published,
        ]);
        let reword = Gate::Door(Door::Reword);
        assert!(gate_held(reword, &push, &push, false, tree.head()));
        assert!(gate_held(
            reword,
            &push,
            &Footprint::none(),
            false,
            tree.head()
        ));
        assert!(!gate_held(
            Gate::Door(Door::Stash),
            &push,
            &push,
            false,
            tree.head()
        ));
    }

    /// A plain commit waits for a write moving the tree until git answers
    /// it and the index is read again; an amend waits for a push until it
    /// settles, and a plain commit never for one.
    #[test]
    fn a_commit_waits_until_the_answer_and_an_amend_until_the_settle() {
        let tree = on("main");
        let stage = Footprint::of([Scope::Tree]);
        let plain = Gate::Commit { amend: false };
        assert!(gate_held(plain, &stage, &stage, false, tree.head()));
        assert!(!gate_held(
            plain,
            &stage,
            &Footprint::none(),
            false,
            tree.head()
        ));
        assert!(gate_held(
            plain,
            &stage,
            &Footprint::none(),
            true,
            tree.head()
        ));
        let push = Footprint::of([
            Scope::Tracking(TrackingRef::listed("origin/main")),
            Scope::Published,
        ]);
        let amend = Gate::Commit { amend: true };
        assert!(gate_held(
            amend,
            &push,
            &Footprint::none(),
            false,
            tree.head()
        ));
        assert!(!gate_held(plain, &push, &push, false, tree.head()));
    }

    /// The gate reads the tab's own list: a write on it holds the doors it
    /// meets, and a press there is turned away before any session is asked
    /// for — the press the button would have shown waiting.
    #[test]
    fn the_gate_reads_the_tabs_writes_out() {
        let tab = crate::hub::testkit::installed_tab();
        let outs = outs_of(tab).expect("the installed tab");
        outs.borrow_mut().out(1, Some(Footprint::of([Scope::Tree])));
        assert!(holds(tab, Gate::Door(Door::Stash)));
        assert!(!holds(tab, Gate::Door(Door::Fetch)));
        assert!(!holds(tab, Gate::Open));
        assert!(!holds(-1, Gate::Door(Door::Stash)), "a tab the hub has not");
        outs.borrow_mut().settled(1);
        assert!(!holds(tab, Gate::Door(Door::Stash)));
    }

    /// A write out as its tab leaves the front stays out — its session
    /// let go, it runs on to git's answer — holding the doors it meets for
    /// the page that comes back, which does not count it as its own; it
    /// leaves the list at that answer.
    #[test]
    fn a_write_out_as_the_tab_is_released_stays_out_until_answered() {
        use platitude_core::session::StashWrite;
        let tab = crate::hub::testkit::installed_tab();
        crate::hub::testkit::open_installed_tab(tab);
        let push = StashWrite::Push {
            message: String::new(),
            options: platitude_core::stash::PushOptions::default(),
            paths: Vec::new(),
            stop: platitude_core::integrate::StopSeen::default(),
        };
        let asked = ask(tab, Gate::Open, push).expect("accepted").id.as_u64();
        Hub::with(|hub| hub.release_tab(tab));
        let outs = outs_of(tab).expect("the tab stays");
        assert_eq!(outs.borrow().ids(), [asked]);
        assert!(outs.borrow().open_ids().is_empty());
        assert!(holds(tab, Gate::Door(Door::Stash)));
        let finished = outs.borrow().finished();
        finished.note(asked);
        prune_closed(tab);
        assert!(
            !holds(tab, Gate::Door(Door::Stash)),
            "no session stands to read for it"
        );
    }

    /// A tab off the front holds no session: a write of the one it held runs
    /// on, closed, and the tab pointed at another worktree reads it as that
    /// worktree sees it, HEAD where it last drew it — as a page standing
    /// there does.
    #[test]
    fn a_write_out_of_a_tab_off_the_front_is_read_as_seen_from_where_it_is_pointed() {
        use platitude_core::session::StashWrite;
        let tab = crate::hub::testkit::installed_tab();
        crate::hub::testkit::open_installed_tab(tab);
        crate::hub::tree_drawn(tab, on("main"), platitude_core::remote::HeadPush::default());
        let push = StashWrite::Push {
            message: String::new(),
            options: platitude_core::stash::PushOptions::default(),
            paths: Vec::new(),
            stop: platitude_core::integrate::StopSeen::default(),
        };
        let asked = ask(tab, Gate::Open, push).expect("accepted").id.as_u64();
        Hub::with(|hub| hub.release_tab(tab));
        assert!(
            holds(tab, Gate::Door(Door::Tree)),
            "off the front, as the worktree it ran in sees it"
        );
        Hub::with(|hub| hub.restand_tab(tab, std::path::PathBuf::from("elsewhere")));
        let outs = outs_of(tab).expect("the tab stays");
        assert_eq!(outs.borrow().ids(), [asked]);
        assert!(holds(tab, Gate::Door(an_entry())), "the repository's");
        assert!(!holds(tab, Gate::Door(Door::Tree)), "not this worktree's");
    }

    /// A write out as its tab stands in another worktree stays out too, read
    /// as that worktree sees it: a stash push there holds the doors of the
    /// stash entries — the stash list is the repository's —, not its tree's.
    /// In the product's order: the page forgets the worktree it leaves, and
    /// draws nothing, before the hub lets its session go.
    #[test]
    fn a_write_out_as_the_tab_stands_elsewhere_stays_out_as_seen_from_there() {
        use platitude_core::session::StashWrite;
        let tab = crate::hub::testkit::installed_tab();
        crate::hub::testkit::open_installed_tab(tab);
        let push = StashWrite::Push {
            message: String::new(),
            options: platitude_core::stash::PushOptions::default(),
            paths: Vec::new(),
            stop: platitude_core::integrate::StopSeen::default(),
        };
        crate::hub::tree_drawn(tab, on("main"), platitude_core::remote::HeadPush::default());
        let asked = ask(tab, Gate::Open, push).expect("accepted").id.as_u64();
        assert!(
            holds(tab, Gate::Door(Door::Tree)),
            "its own worktree's tree"
        );
        crate::hub::tree_forgotten(
            tab,
            TreeStanding::default(),
            platitude_core::remote::HeadPush::default(),
        );
        Hub::with(|hub| hub.restand_tab(tab, std::path::PathBuf::from("elsewhere")));
        // The worktree stood in draws where its HEAD is.
        crate::hub::tree_drawn(tab, on("side"), platitude_core::remote::HeadPush::default());
        let outs = outs_of(tab).expect("the tab stays");
        assert_eq!(outs.borrow().ids(), [asked]);
        assert!(holds(tab, Gate::Door(an_entry())));
        assert!(!holds(tab, Gate::Door(Door::Tree)), "not this worktree's");
        // git answers it: the session standing reads again for it, and the
        // door waits for that read's word.
        let finished = outs.borrow().finished();
        finished.note(asked);
        assert!(
            holds(tab, Gate::Door(an_entry())),
            "the screen has not read what it left"
        );
        assert_eq!(outs.borrow().ids(), [asked]);
        outs.borrow_mut().settled(asked);
        assert!(!holds(tab, Gate::Door(an_entry())));
    }

    /// One git had answered as the tab stands elsewhere stays out all the
    /// same: its reads went with the session, and the page shows the lists
    /// from before it. The session standing there reads for it — asked as
    /// the page hears its writes out moved — and the door waits for that
    /// read's word.
    #[test]
    fn a_write_answered_before_the_tab_stands_elsewhere_waits_for_the_read_made_there() {
        use platitude_core::session::StashWrite;
        let tab = crate::hub::testkit::installed_tab();
        crate::hub::testkit::open_installed_tab(tab);
        let push = StashWrite::Push {
            message: String::new(),
            options: platitude_core::stash::PushOptions::default(),
            paths: Vec::new(),
            stop: platitude_core::integrate::StopSeen::default(),
        };
        crate::hub::tree_drawn(tab, on("main"), platitude_core::remote::HeadPush::default());
        let asked = ask(tab, Gate::Open, push).expect("accepted").id.as_u64();
        let outs = outs_of(tab).expect("the tab");
        let finished = outs.borrow().finished();
        finished.note(asked);
        crate::hub::tree_forgotten(
            tab,
            TreeStanding::default(),
            platitude_core::remote::HeadPush::default(),
        );
        Hub::with(|hub| hub.restand_tab(tab, std::path::PathBuf::from("elsewhere")));
        crate::hub::tree_drawn(tab, on("side"), platitude_core::remote::HeadPush::default());
        assert_eq!(outs.borrow().ids(), [asked]);
        assert!(
            holds(tab, Gate::Door(an_entry())),
            "what it left is not on the page"
        );
        prune_closed(tab);
        assert!(
            outs.borrow_mut().prune_closed(true).is_empty(),
            "the session standing was asked the read, once"
        );
        assert!(holds(tab, Gate::Door(an_entry())), "until its word");
        outs.borrow_mut().settled(asked);
        assert!(!holds(tab, Gate::Door(an_entry())));
    }

    /// Off the front — no page, no session — the same write goes as the tab
    /// is pointed elsewhere: the page built for the tab draws the next
    /// session's own reads.
    #[test]
    fn a_write_answered_off_the_front_goes_as_the_tab_is_pointed_elsewhere() {
        use platitude_core::session::StashWrite;
        let tab = crate::hub::testkit::installed_tab();
        crate::hub::testkit::open_installed_tab(tab);
        let push = StashWrite::Push {
            message: String::new(),
            options: platitude_core::stash::PushOptions::default(),
            paths: Vec::new(),
            stop: platitude_core::integrate::StopSeen::default(),
        };
        let asked = ask(tab, Gate::Open, push).expect("accepted").id.as_u64();
        Hub::with(|hub| hub.release_tab(tab));
        let outs = outs_of(tab).expect("the tab stays");
        assert_eq!(outs.borrow().ids(), [asked]);
        let finished = outs.borrow().finished();
        finished.note(asked);
        Hub::with(|hub| hub.restand_tab(tab, std::path::PathBuf::from("elsewhere")));
        assert!(outs.borrow().ids().is_empty());
    }

    /// The toolbar's push sends where what the worktree drew of HEAD's
    /// branch decides — by that branch's name, to where it tracks, landing
    /// on the upstream under the name the status gave it (a renaming fetch
    /// refspec's `copy/work`) — and nothing while no status about it is
    /// drawn, or HEAD is on no branch; a branch row's nothing for a branch
    /// the drawn listing does not hold.
    #[test]
    fn a_push_sends_where_the_screen_drew_it_going() {
        use platitude_core::remote::{
            HeadBranch, HeadPush, PushForce, RemoteBranch, StatusPush, TrackingRef, UpstreamKeys,
        };
        let tab = crate::hub::testkit::installed_tab();
        let read = HeadPush::Read(HeadBranch {
            name: "topic".into(),
            upstream: Some("copy/work".into()),
            status: StatusPush {
                upstream_keys: UpstreamKeys {
                    remote: Some("origin".into()),
                    merge: Some("refs/heads/work".into()),
                },
                ..StatusPush::default()
            },
            ..HeadBranch::default()
        });
        crate::hub::tree_drawn(tab, on("topic"), read);
        let spec =
            crate::hub::head_push_spec(tab, "origin", PushForce::None).expect("a destination");
        assert_eq!(
            (spec.local.as_str(), &spec.target, spec.set_upstream),
            (
                "refs/heads/topic",
                &RemoteBranch {
                    remote: "origin".into(),
                    branch: "work".into(),
                },
                false
            )
        );
        assert_eq!(spec.lands, TrackingRef::listed("copy/work"));
        crate::hub::tree_drawn(tab, on("topic"), HeadPush::Moving);
        assert_eq!(
            crate::hub::head_push_spec(tab, "origin", PushForce::None),
            None,
            "no status about it drawn yet"
        );
        let detached = TreeStanding {
            detached: true,
            ..TreeStanding::default()
        };
        crate::hub::tree_drawn(tab, detached, HeadPush::default());
        assert_eq!(
            crate::hub::head_push_spec(tab, "origin", PushForce::None),
            None
        );
        assert_eq!(
            crate::hub::branch_push_spec(tab, "gone", "origin", PushForce::None),
            None
        );
    }

    /// A press no door holds passes whatever is out.
    #[test]
    fn an_open_press_passes_everything() {
        let tree = on("main");
        let all = Footprint::everything();
        assert!(!gate_held(Gate::Open, &all, &all, true, tree.head()));
    }
}
