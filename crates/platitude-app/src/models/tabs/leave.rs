//! Leaving the tab in front while git is still at the writes asked there
//! (user decision — ask before changing): the road off it — another tab
//! pressed, the tab closed, a repository opened or shown, another tab stood
//! in a worktree and brought forward — is held until those writes are
//! answered. All landed, the road is taken; one failed, it is dropped, and
//! the page that asked stays in front to say why; given up on, the writes
//! are discarded and the road is taken at once. The window shows the wait
//! (`WindowLeaveGate`). Moving the front tab to another worktree is no
//! road off it: the page stays, and says what the writes left there answer
//! — and a road off the tab asked after the move waits on those writes with
//! the rest (`Hub::tab_writes`).

use super::*;

/// A road off the tab in front, held for its writes. Tabs are named by id:
/// a row can move under a wait.
#[derive(Debug, Clone)]
pub(super) enum Leave {
    /// Another tab brought to the front.
    Show(i32),
    /// The tab in front closed.
    Close(i32),
    /// A repository opened in a tab of its own.
    Open { worktree: Folder, repo: Folder },
    /// Another tab stood in a worktree and brought to the front.
    Stand {
        tab_id: i32,
        worktree: Folder,
        carried: bool,
    },
}

/// A road held, from the tab it leaves, and that tab's failures when the
/// wait began.
pub(super) struct Held {
    leave: Leave,
    from: i32,
    failed: u64,
}

/// Where a held road stands (`TabsModel::poll_leave`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Waited {
    /// No road is held.
    None,
    /// git is still at the writes.
    Waiting,
    /// They all landed, and the road was taken.
    Went,
    /// One failed: the road was dropped.
    Stayed,
}

impl Waited {
    pub(super) fn word(self) -> &'static str {
        match self {
            Waited::None => "",
            Waited::Waiting => "waiting",
            Waited::Went => "went",
            Waited::Stayed => "stayed",
        }
    }
}

impl TabsModel {
    /// Holds `leave` where the tab in front has asked writes git is still
    /// at, and says so (`leave_held`); answers whether it did. A road asked
    /// while another is held takes its place: the later ask is the one
    /// still wanted.
    pub(super) fn holds(&mut self, leave: Leave) -> bool {
        if self.leaving_now {
            return false;
        }
        let Some(from) = self.current_tab else {
            return false;
        };
        let Some(writes) = Hub::with(|hub| hub.tab_writes(from)).flatten() else {
            return false;
        };
        if writes.pending == 0 {
            return false;
        }
        let closing = matches!(leave, Leave::Close(tab_id) if tab_id == from);
        self.held = Some(Held {
            leave,
            from,
            failed: writes.failed,
        });
        self.leave_held(closing);
        true
    }

    /// Where the held road stands, taking it once its writes have all
    /// landed and dropping it at a failure.
    pub(super) fn poll_held(&mut self) -> Waited {
        let Some(held) = &self.held else {
            return Waited::None;
        };
        // A session gone from the tab answers nothing more here: what it had
        // asked was let go with it.
        let writes = Hub::with(|hub| hub.tab_writes(held.from)).flatten();
        let (pending, failed) = writes.map_or((0, held.failed), |w| (w.pending, w.failed));
        if failed > held.failed {
            self.held = None;
            return Waited::Stayed;
        }
        if pending > 0 {
            return Waited::Waiting;
        }
        self.take_held();
        Waited::Went
    }

    /// Discards the asked writes of the tab the held road leaves and takes
    /// the road (`Hub::abandon_tab_writes`).
    pub(super) fn force_held(&mut self) {
        let Some(held) = &self.held else {
            return;
        };
        let from = held.from;
        Hub::with(|hub| hub.abandon_tab_writes(from));
        self.take_held();
    }

    /// Drops the held road where the person walked away from the wait: the
    /// tab in front stays, and its writes run on.
    pub(super) fn drop_held(&mut self) {
        self.held = None;
    }

    fn take_held(&mut self) {
        let Some(held) = self.held.take() else {
            return;
        };
        self.leaving_now = true;
        match held.leave {
            Leave::Show(tab_id) => {
                if let Some(at) = self.items.iter().position(|t| t.tab_id == tab_id) {
                    self.set_current_index(at as i32);
                }
            }
            Leave::Close(tab_id) => self.close(tab_id),
            Leave::Open { worktree, repo } => self.open_new(worktree, repo),
            Leave::Stand {
                tab_id,
                worktree,
                carried,
            } => {
                if let Some(at) = self.items.iter().position(|t| t.tab_id == tab_id) {
                    self.stand_at(at, worktree, carried);
                }
            }
        }
        self.leaving_now = false;
    }
}
