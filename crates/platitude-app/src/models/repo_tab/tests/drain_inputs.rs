//! What the drain tests hand a tab: feed messages as the bridge carries
//! them, and a write's answer settled straight in.

use super::super::*;
use platitude_core::OperationKind as K;

/// The worktree standing on `branch` (empty detached), as it draws HEAD for
/// the doors (`hub::drawn_tree`).
pub(super) fn standing_on(branch: &str) -> platitude_core::offers::TreeStanding {
    platitude_core::offers::TreeStanding {
        branch: branch.to_string(),
        ..platitude_core::offers::TreeStanding::default()
    }
}

/// The id the queue gave the press under test, and one it gave somebody else.
pub(super) const OURS: u64 = 7;
pub(super) const SOMEBODY_ELSE: u64 = 8;

/// The editor's commit, pressed with a summary alone.
pub(super) fn commit_press() -> crate::ops::Asked {
    crate::ops::Asked::Commit {
        subject: "feat: the press".into(),
        body: String::new(),
        amending: false,
    }
}

/// One answer as the bridge carries it.
pub(super) fn reported(
    id: u64,
    kind: K,
    error: &str,
    report: Option<platitude_core::WriteReport>,
) -> TabMsg {
    TabMsg::WriteState {
        own_words: String::new(),
        id,
        kind,
        running: false,
        error: error.into(),
        report,
        head_seq: 0,
        reads_from: 0,
    }
}

pub(super) fn answered(id: u64, kind: K, error: &str) -> TabMsg {
    reported(id, kind, error, None)
}

/// The write starting — none of its three boundaries (`session::write`).
pub(super) fn started(id: u64, kind: K) -> TabMsg {
    TabMsg::WriteState {
        own_words: String::new(),
        id,
        kind,
        running: true,
        error: String::new(),
        report: None,
        head_seq: 0,
        reads_from: 0,
    }
}

/// A message that is no write's answer, for a drain that carries none.
pub(super) fn no_answer() -> TabMsg {
    TabMsg::MergeTools {
        names: Vec::new(),
        settled: true,
    }
}

/// Write 1's answer, settled into `tab` without the feed, with no HEAD
/// report or listing stamp behind it — noted first, as the sink notes it.
pub(super) fn settle(
    tab: &mut RepoTab,
    kind: K,
    error: impl Into<String>,
    report: Option<platitude_core::WriteReport>,
) {
    tab.outs.borrow().finished().note(1);
    tab.settle_write(1, kind, (error.into(), String::new()), report, 0, 0);
}

impl RepoTab {
    /// `batch` as the bridge carries it: the sink notes each answer to a
    /// write asked for before the page drains it (`BridgeSink::note_answer`
    /// — the record the writes out read, `ops::Finished`), and the page
    /// absorbs the lot.
    pub(super) fn hear(&mut self, batch: Vec<TabMsg>) {
        for msg in &batch {
            if let TabMsg::WriteState {
                id,
                kind,
                running: false,
                ..
            } = msg
                && kind.asked_for()
            {
                self.outs.borrow().finished().note(*id);
            }
        }
        self.absorb(batch);
    }
}
