//! Bringing work in — a merge, a rebase, a pull — and a merge, rebase or
//! cherry-pick that stopped on conflicts.

use super::*;

impl RepoTab {
    /// Behind `merge`: the row pressed (`pressed_row`), the slot's flags as
    /// core's options; a message of blanks is none.
    pub(super) fn merge_into_head(
        &mut self,
        row: (&str, &str, &str),
        no_ff: bool,
        ff_only: bool,
        message: String,
    ) {
        let options = platitude_core::integrate::MergeOptions {
            no_ff,
            ff_only,
            squash: false,
            message: (!message.trim().is_empty()).then_some(message),
        };
        let (kind, name, oid) = row;
        let named = pressed_name(kind, name);
        self.ask_on_head(Gate::Open, "merge", oid, |oid, head| HistoryWrite::Merge {
            on: platitude_core::integrate::Pressed { oid, name: named },
            options,
            head,
        });
    }

    /// Behind `rebase`: onto the row pressed (`pressed_row`), and onto
    /// `onto` where one is given.
    pub(super) fn rebase_head(&mut self, row: (&str, &str, &str), onto: String) {
        let options = platitude_core::integrate::RebaseOptions {
            onto: crate::encode::optional_text(onto),
            ..Default::default()
        };
        let (kind, name, oid) = row;
        let named = pressed_name(kind, name);
        self.ask_on_head(Gate::Open, "rebase", oid, |oid, head| {
            HistoryWrite::Rebase {
                onto: platitude_core::integrate::Pressed { oid, name: named },
                options,
                head,
            }
        });
    }

    /// Behind `pull`: the worktree's own branch where `branch` is empty, a
    /// fast-forward of the branch named otherwise.
    pub(super) fn pull_or_fast_forward(&mut self, branch: String) {
        if let Some(branch) = crate::encode::optional_text(branch) {
            self.ask_session(Gate::Open, RemoteWrite::FastForward { branch });
        } else {
            let head = self.head_seen();
            self.ask_session(Gate::Open, RemoteWrite::Pull { head });
        }
    }

    /// `--continue` commits the index git holds: **not while a stage or
    /// unstage press holds it back** ([`Self::staging_turns_away`]). The
    /// ways out that take no index stay open.
    pub(super) fn settle_operation(&mut self, how: String) {
        use platitude_core::integrate::Continuation;
        let continuation = match how.as_str() {
            "continue" if self.staging_turns_away("continue") => return,
            "continue" => Continuation::Continue,
            "abort" => Continuation::Abort,
            "skip" => Continuation::Skip,
            "quit" => Continuation::Quit,
            other => {
                crate::encode::unread_word("a way out of the stopped operation", other);
                return;
            }
        };
        let write = self.way_out(continuation);
        self.ask_session(Gate::Door(Door::Tree), write);
    }

    /// A way out of the stopped operation as the session is asked for it:
    /// git's `--skip` and `--abort` name no stop, so it carries the one the
    /// exit card showed ([`Self::stop_seen`]).
    pub(super) fn way_out(
        &self,
        continuation: platitude_core::integrate::Continuation,
    ) -> HistoryWrite {
        HistoryWrite::Resolve {
            continuation,
            seen: self.stop_seen(),
        }
    }

    pub(super) fn take_side(&mut self, side: String) {
        use platitude_core::conflict::Side;
        let side = match side.as_str() {
            "ours" => Side::Ours,
            "theirs" => Side::Theirs,
            other => {
                crate::encode::unread_word("a side of a conflict", other);
                return;
            }
        };
        let paths = std::mem::take(&mut self.pending_paths);
        if paths.is_empty() {
            return;
        }
        self.ask_session(Gate::Open, HistoryWrite::TakeSide { paths, side });
    }

    pub(super) fn run_merge_tool(&mut self) {
        let paths = std::mem::take(&mut self.pending_paths);
        if paths.is_empty() {
            return;
        }
        self.ask_session(Gate::Open, HistoryWrite::Mergetool { paths });
    }

    pub(super) fn list_merge_tools(&mut self) {
        if self.merge_tools_loading {
            return;
        }
        // Marked only once the ask is out: with no session no answer
        // comes, and an uncleared mark would refuse every later ask.
        if crate::hub::from_session(self.tab_id, |s| s.ask_merge_tools()).is_some() {
            self.merge_tools_loading = true;
            self.changed();
        }
    }
}

/// The ref a merge or a rebase was pressed on, in full, from the row's
/// `kind` and the name it drew (`integrate::Pressed`): a branch, a remote
/// branch or a tag. None for any other row — a worktree's, whose name is a
/// path, a stash's, a commit's with no name drawn — whose merge is titled by
/// the commit.
fn pressed_name(kind: &str, name: &str) -> Option<String> {
    let space = match kind {
        "branch" => "refs/heads/",
        "remote" => "refs/remotes/",
        "tag" => "refs/tags/",
        _ => return None,
    };
    crate::encode::optional_text(name).map(|name| format!("{space}{name}"))
}

#[cfg(test)]
mod tests {
    use super::pressed_name;

    #[test]
    fn a_row_names_its_ref_in_full_or_goes_by_its_commit() {
        assert_eq!(
            pressed_name("branch", "main").as_deref(),
            Some("refs/heads/main")
        );
        assert_eq!(
            pressed_name("remote", "origin/main").as_deref(),
            Some("refs/remotes/origin/main")
        );
        assert_eq!(
            pressed_name("tag", "v1.0").as_deref(),
            Some("refs/tags/v1.0")
        );
        for (kind, name) in [
            ("worktree", "C:/w/topic"),
            ("stash", "abc"),
            ("", ""),
            ("branch", ""),
        ] {
            assert_eq!(pressed_name(kind, name), None, "{kind} {name}");
        }
    }
}
