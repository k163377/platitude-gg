//! The tab registry: opening, reserving, closing, and what the
//! sessions behind them are asked for.
//!
//! Only the tab in front holds a session, restored and switched to alike;
//! the three doors are `Hub::reserve_tab`, `Hub::ensure_open` and
//! `Hub::release_tab`. Headless: `tab-carry`, whose
//! `Harness.openSessionCount` is the one way to say "two tabs, one
//! repository" — a picture cannot.

use std::path::Path;

use super::sink::BridgeSink;
use super::*;

/// The asked writes of a tab — its standing session's and those of the
/// sessions its page stood away from ([`Hub::tab_writes`]): how many git is
/// still at, and how many it has answered with a failure since each session
/// opened — compared across a wait, never read alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabWrites {
    pub pending: usize,
    pub failed: u64,
}

/// What becomes of the page reading a tab's feeds when the session
/// behind it is let go ([`Hub::let_go_of_session`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageAfter<'a> {
    /// It goes with the session: the tab left the front, and its models
    /// are destroyed (`RepoPageStack`).
    TakenDown,
    /// It stays and reads the next session on this tab — the tab
    /// standing in the worktree at this path (`Hub::restand_tab`).
    Standing(&'a Path),
}

/// A page stood in another worktree of its repository that has not answered
/// for where it is (`RepoTab::restand`): from the page forgetting the
/// worktree it leaves ([`tree_forgotten`]) until the session of the one
/// stood in has opened ([`stand_opened`]) and its worktree drawn where HEAD
/// is ([`tree_drawn`]), in either order — or the stand is let go of without
/// the drawing ([`stand_let_go`]).
///
/// **The one record of a stand.** While it lasts a press of any model is
/// turned away ([`ask`]): asked in the gap, a write would reach a session
/// with no repository open, or act on a HEAD nothing has drawn. The page
/// shows every door waiting off this record too — its `standing` is a copy,
/// raised as it forgets the worktree and read again here at each word that
/// can end the stand (`RepoTab::read_stand`) — so no door shows a press this
/// turns away.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Stand {
    opened: bool,
    drawn: bool,
}

/// What lets a stand go without the drawing it waits for ([`stand_let_go`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetGo {
    /// The worktree stood in would not open, with nowhere to fall back to:
    /// an answer all the same, with nothing to draw.
    Refused,
    /// A read of the worktree stood in failed. Once its session has opened,
    /// its HEAD may never be drawn, and the stand is let go of rather than
    /// held on a drawing that is not coming; before that, the opening has
    /// its own word still to say.
    ReadFailed,
}

/// The asked writes of the sessions a tab's page stood away from — a
/// worktree moved to mid-write, where the page stays and no road is held
/// (`Hub::restand_tab`). The person asked for them on this tab, so a road
/// off it waits on them beside the standing session's, and a quit stays for
/// one of them failing ([`Hub::tab_writes`], [`Hub::writes_failed`]): the
/// page that stayed is the one that says why (`TabMsg::LeftAnswered`).
///
/// The page's alone: a tab that leaves the front has had its roads held for
/// them, and lets go of them here (`Hub::release_tab`) — what still runs is
/// the quit's to wait for (`Hub::park_writes_of`).
#[derive(Default)]
pub(super) struct LeftWrites {
    /// Those git is still at a write of, or has answered one of with a
    /// failure: a closed session takes no write more, so one with neither
    /// says nothing again.
    sessions: Vec<Arc<RepoSession>>,
}

impl LeftWrites {
    /// Takes `session`, closed as the page stood away from it, letting go
    /// of each that has nothing more to say.
    fn take(&mut self, session: &Arc<RepoSession>) {
        self.sessions.push(Arc::clone(session));
        self.sessions.retain(|session| {
            session.asked_writes_pending() > 0 || session.asked_writes_failed() > 0
        });
    }

    /// How many of their writes git is still at.
    fn pending(&self) -> usize {
        self.sessions
            .iter()
            .map(|session| session.asked_writes_pending())
            .sum()
    }

    /// How many of their writes git has answered with a failure.
    fn failed(&self) -> u64 {
        self.sessions
            .iter()
            .map(|session| session.asked_writes_failed())
            .sum()
    }
}

impl Tab {
    /// Where the tab's session opens: the worktree it stands in, held to the
    /// repository it is named after where that is another of its worktrees
    /// (`OpenAt::home`) — a folder that is another repository's by now would
    /// be shown under this one's name.
    pub(super) fn opens_at(&self) -> OpenAt {
        OpenAt {
            path: self.path.clone(),
            home: (self.home != self.path).then(|| self.home.clone()),
        }
    }

    /// Moves the stand along by `f`, and ends it where the worktree stood in
    /// is open and drawn ([`Stand`]). Nothing with no stand on.
    fn move_stand(&mut self, f: impl FnOnce(&mut Stand)) {
        if let Some(stand) = &mut self.stand {
            f(stand);
            if stand.opened && stand.drawn {
                self.stand = None;
            }
        }
    }

    /// What the tab keeps of its session's writes, past the page — the
    /// rows a delete took off, the file rows a stage moved, the writes out —
    /// lets go of the session that went ([`Hub::let_go_of_session`]). The
    /// one place each is told; the page lets go of its own copies as it
    /// leaves (`RepoTab::forget_the_worktree`).
    fn session_gone(&mut self, page: PageAfter<'_>) {
        // The file rows a stage moved go: no answer of this session's is
        // coming, and the next one's status is the truth
        // (`ops::StageAhead::session_gone`).
        self.stage_ahead.session_gone();
        // The writes it was asked for run on to their end
        // (`session::write`), and none settles now: each stays out until
        // git answers it, which the retired sink still notes
        // (`ops::Outs::close_all`) — for a page standing in another
        // worktree, as that worktree sees it ([`Self::writes_elsewhere`]).
        match page {
            PageAfter::TakenDown => {
                let mut outs = self.outs.borrow_mut();
                outs.close_all();
                // No session stands to read for them: the next one's
                // opening reads what they left.
                outs.prune_closed(false);
                // A stand is the page's, and goes with it: the next page is
                // built on a session of its own, in no stand. So do the
                // writes it stood away from (`LeftWrites`).
                self.stand = None;
                self.left_writes = LeftWrites::default();
            }
            // Nothing is taken off here: the page goes on showing the lists
            // it holds, and the session opened for it reads for each write
            // git has answered, already or since (`hub::prune_closed`, as the
            // page hears its writes out moved — `Feeds::clear_queued_reads`).
            PageAfter::Standing(to) => self.writes_elsewhere(to),
        }
        // Behind the writes out: which of them stay out is what the rows a
        // delete took off wait by (`ops::StandIn::session_gone`).
        self.stand_in.session_gone(&self.outs.borrow().ids());
    }

    /// The writes of sessions that went which git has answered
    /// (`ops::Outs::prune_closed`): answers those the session standing is to
    /// read for, each once. With none standing they leave the writes out
    /// with no read made for them, and the rows a delete among them took off
    /// are the next session's lists to say (`ops::StandIn::session_gone`).
    pub(super) fn prune_closed(&mut self) -> Vec<u64> {
        let standing = self.session.is_some();
        let reads = self.outs.borrow_mut().prune_closed(standing);
        if !standing {
            self.stand_in.session_gone(&self.outs.borrow().ids());
        }
        reads
    }

    /// The writes out, read as the worktree at `to` — the one the tab
    /// stands in next — sees them, HEAD where the one left drew it
    /// (`ops::Outs::close_all_elsewhere`): the page's last word on it as it
    /// forgot it, else what it drew last, which a tab off the front keeps
    /// from when it was in front.
    fn writes_elsewhere(&mut self, to: &Path) {
        let left = self.left_tree.take();
        let there = left.as_ref().unwrap_or(&self.drawn_tree.standing).there();
        self.outs
            .borrow_mut()
            .close_all_elsewhere(there, &self.path, to);
    }
}

/// The word a tab takes for the worktree it was sent to, or stood in, and git
/// would not open (`OpenMsg::Refused`, `TabMsg::OpenFailed`). A folder in no
/// repository, one whose `.git` git will not take, one that went bare and one
/// another repository stands in are no worktree now
/// (`platitude_core::repo::open` and `OpenAt::home` tell them apart). What has
/// no word of its own there goes by the dialog's — a worktree that is whole,
/// which git ends in an error over for another reason (a fault in a
/// configuration file), among them.
pub(super) fn worktree_why(error: &platitude_core::GitError, kind: &'static str) -> &'static str {
    match error {
        platitude_core::GitError::NoSuchFolder { .. } => FOLDER_GONE,
        platitude_core::GitError::NotARepository { .. }
        | platitude_core::GitError::NotAWorktree { .. }
        | platitude_core::GitError::BrokenRepository { .. } => NOT_A_WORKTREE,
        platitude_core::GitError::TimedOut { .. } => "timed-out",
        _ => kind,
    }
}

impl Hub {
    /// Asks where `path` opens, without opening anything: the worktree
    /// the folder is in, and its repository
    /// ([`platitude_core::repo::place`]). Every road in asks this, and no
    /// tab is shown until it answers (`TabsModel::ask`, then
    /// `strip::landing_for`). Not a tab made first and dropped on a
    /// failure: it would flash for a frame or two. A picked folder that will
    /// not open never becomes a tab: its page would hold nothing to read, and
    /// only its path would be carried to the next start. No waiting look
    /// either: the answer comes a frame or two after the picker closes (a
    /// slow network share is an open item, P5-確認事項 §13).
    ///
    /// `false` with no runtime: nothing will ever answer.
    pub fn place_repo(&self, path: PathBuf, feed: Arc<Feed<OpenMsg>>) -> bool {
        let Some(handle) = self.runtime_handle() else {
            return false;
        };
        let executor = self.executor();
        handle.spawn(async move {
            let cancel = tokio_util::sync::CancellationToken::new();
            let msg = match platitude_core::repo::place(&executor, &path, &cancel).await {
                Ok(place) => OpenMsg::Placed { place },
                Err(e) => {
                    let (kind, message) = match &e {
                        platitude_core::GitError::NotARepository { bare: true, .. } => {
                            ("bare", String::new())
                        }
                        platitude_core::GitError::NoSuchFolder { .. }
                        | platitude_core::GitError::NotARepository { .. } => {
                            ("plain", String::new())
                        }
                        // git's words alone: they end in the line that
                        // allows the folder.
                        platitude_core::GitError::UntrustedOwner { stderr, .. } => {
                            ("untrusted", stderr.clone())
                        }
                        // git's words name the file to put right.
                        platitude_core::GitError::ConfigUnreadable { stderr, .. } => {
                            ("config", stderr.clone())
                        }
                        _ => ("other", e.to_string()),
                    };
                    OpenMsg::Refused {
                        near: crate::urlpath::picker_folder_url(&path),
                        path,
                        kind,
                        message,
                        worktree_why: worktree_why(&e, kind),
                    }
                }
            };
            feed.push(msg);
        });
        true
    }

    /// Clones `url` into `into`, which becomes a tab once it is there.
    /// Answers with the token that stops it, or `None` with no runtime.
    ///
    /// Outside every session, since there is no repository yet
    /// (`CloneDialog.qml`). The budget is the settings'
    /// network timeout, as for a fetch.
    pub fn clone_repo(
        &self,
        url: String,
        into: PathBuf,
        feed: Arc<Feed<CloneMsg>>,
    ) -> Option<tokio_util::sync::CancellationToken> {
        let handle = self.runtime_handle()?;
        let executor = self.executor();
        let timeout = std::time::Duration::from_secs(self.settings.defaults.network_timeout_secs);
        let cancel = tokio_util::sync::CancellationToken::new();
        let token = cancel.clone();
        handle.spawn(async move {
            let msg = match platitude_core::remote::clone(&executor, &url, &into, timeout, &cancel)
                .await
            {
                Ok(()) => CloneMsg::Done { path: into },
                // Stopped by the reader: the dialog went with the press.
                Err(e) if e.is_cancelled() => return,
                Err(e) => CloneMsg::Failed {
                    message: git_said(&e),
                },
            };
            feed.push(msg);
        });
        Some(token)
    }

    /// Opens a repository in a new tab; returns the tab id. `home` is
    /// the repository's own worktree — the same for every worktree of
    /// one repository, and equal to `path` for a tab standing in it.
    pub fn open_tab(&mut self, path: PathBuf, home: PathBuf) -> Option<i32> {
        let id = self.reserve_tab(path, home)?;
        self.ensure_open(id);
        Some(id)
    }

    /// Takes a tab id for a repository without opening it. The feeds exist
    /// from the start, so the page attaches to them as usual and simply
    /// stays on "loading" until [`Hub::ensure_open`] fills them.
    pub fn reserve_tab(&mut self, path: PathBuf, home: PathBuf) -> Option<i32> {
        self.runtime_handle()?;
        self.next_tab_id += 1;
        let id = self.next_tab_id;
        self.tabs.insert(
            id,
            Tab {
                session: None,
                runs: 0,
                drawn: None,
                path,
                home,
                listed_home: None,
                feeds: Arc::new(Feeds::default()),
                sink: None,
                drafts: HashMap::new(),
                stand_in: crate::ops::StandIn::default(),
                stage_ahead: crate::ops::StageAhead::default(),
                outs: std::rc::Rc::default(),
                drawn_tree: crate::encode::TreeReading::default(),
                drawn_stop: platitude_core::integrate::StopSeen::default(),
                left_tree: None,
                stand: None,
                left_writes: LeftWrites::default(),
                refusals: Refusals::default(),
                drawn_head_push: platitude_core::remote::HeadPush::default(),
                drawn_branches: Arc::default(),
            },
        );
        Some(id)
    }

    /// Where a tab whose worktree would not open is stood back: the
    /// repository's own worktree, `None` for a tab already in it
    /// (`TabsModel::stand_home`).
    ///
    /// Asked by the `RepoTab` drain before a refusal is shown, by tab id —
    /// the one thing a page knows about itself; and on every opening, for
    /// the picker's folder (`RepoTab::picker_folder_url`).
    pub fn home_worktree(&self, id: i32) -> Option<String> {
        let tab = self.tabs.get(&id)?;
        let home = tab.opens_at().home?;
        Some(home.to_string_lossy().into_owned())
    }

    /// The repository's own worktree as the tab's WORKTREES rows name it
    /// ([`worktrees_drawn`]): whose worktree a row is, also where the opening
    /// could not say (`Tab::home`). `None` before a listing has come.
    pub fn listed_home(&self, id: i32) -> Option<String> {
        self.tabs.get(&id)?.listed_home.clone()
    }

    /// Tells tab `id`, opened where git would not say whose its worktree
    /// was, the repository's own worktree (`TabsModel::learn_repository`).
    /// Ahead of the stand that opens its next session, and of nothing else:
    /// the one it has was opened on the rules of the worktree that stood for
    /// itself (`hub::hiding`).
    pub fn rehome_tab(&mut self, id: i32, home: PathBuf) {
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.home = home;
        }
    }

    /// Stands a tab in another worktree of the repository it shows:
    /// the same tab id, pointed at `path` and read again from there
    /// (`TabsModel::switch_worktree`). Answers whether the tab is this hub's.
    /// The worktree it stands in already will do for `path`: the tab is opened
    /// again where it is (`TabsModel::reopen`).
    ///
    /// Keeping the id keeps the page (`RepoPageStack`): the new session's
    /// first walk replaces the graph in one go ([`FirstPass::Swapped`]),
    /// and the page drops what the worktree owned itself (`RepoPage.leaveWorktree`).
    /// Drafts stay, filed per worktree (`Tab::drafts`); `Tab::home` stays, as
    /// the repository does not move. A tab off the front holds no session
    /// and is read when it comes to the front.
    ///
    /// The command log stays: it records what this window ran, and the
    /// window is the same; a command running at the move ends on its own
    /// row. A page that stays is in a stand until the new session has opened
    /// and its worktree drawn where HEAD is ([`Stand`]): every press is
    /// turned away, every door waits, and the band counts one command in
    /// flight (`RepoTab::read_unshown`) — given back as the stand ends
    /// (`RepoTab::end_stand`).
    pub fn restand_tab(&mut self, id: i32, path: PathBuf) -> bool {
        if !self.tabs.contains_key(&id) {
            return false;
        }
        let standing = self.let_go_of_session(id, PageAfter::Standing(&path));
        let Some(tab) = self.tabs.get_mut(&id) else {
            return false;
        };
        // A tab off the front holds no session; the writes out of the one
        // it held run on, closed as it left the front, and read as the
        // worktree it left sees them. Pointed elsewhere, it reads them as
        // a page standing does — but for one git has answered, which goes:
        // no session stands to read for it, and the page built for the tab
        // draws the next one's own reads ([`Tab::prune_closed`]).
        if !standing {
            tab.writes_elsewhere(&path);
            tab.prune_closed();
        }
        tab.path = path;
        if standing {
            self.open_session(id, FirstPass::Swapped);
        }
        tracing::info!(tab = id, standing, "repository tab stood again");
        true
    }

    /// Opens the session of a reserved tab, if it has not been opened yet.
    pub fn ensure_open(&mut self, id: i32) {
        self.open_session(id, FirstPass::Streamed);
    }

    /// The opening itself; `first_pass` says what the first graph pass
    /// does about a graph already on screen ([`FirstPass`]).
    fn open_session(&mut self, id: i32, first_pass: FirstPass) {
        let Some(handle) = self.runtime_handle() else {
            return;
        };
        let book = self.rule_book(id).unwrap_or_default();
        let executor = self.executor.clone();
        let git = self.git_program();
        let Some(tab) = self.tabs.get_mut(&id) else {
            return;
        };
        if tab.session.is_some() {
            return;
        }
        tab.runs += 1;
        let run = tab.runs;
        // Taken on every opening, so none outlives it
        // (`Hub::let_go_of_session` is the only writer).
        let drawn = tab.drawn.take();
        let at = tab.opens_at();
        // Anything queued came from a released session (a task that had
        // its answer when cancellation reached it); read as the new
        // session's, one message can leave the graph on a generation the
        // new stream never reaches (`Feed::clear_queued`). The command log
        // keeps its messages: they name their session
        // (`Feeds::clear_queued_reads`). A session standing in on a drawn
        // graph goes on from that record's number, which counts the numbered
        // graph messages still queued: dropped, the page would stand a
        // generation behind it and walk the graph again at the first relay.
        let stands_in = matches!(first_pass, FirstPass::Swapped) && drawn.is_some();
        if stands_in {
            tab.feeds.clear_queued_reads_but_the_graph();
        } else {
            tab.feeds.clear_queued_reads();
        }
        let feeds = Arc::clone(&tab.feeds);
        let applied = self.settings.defaults.clone();
        let finished = tab.outs.borrow().finished();
        let sink = Arc::new(BridgeSink::new(feeds, run, finished));
        let hooks = crate::harness::pass_hooks();
        // The word of a press the lists have not heard yet went with the
        // queues above.
        tab.tell_turned();
        let session = match first_pass {
            FirstPass::Streamed => {
                let sink = Arc::clone(&sink) as _;
                RepoSession::open(executor, handle, at, sink, hooks, book)
            }
            FirstPass::Swapped => RepoSession::open_standing_in(
                executor,
                handle,
                at,
                Arc::clone(&sink) as _,
                hooks,
                book,
                drawn,
            ),
        };
        apply_repo_settings(&session, &applied);
        // After the settings: they are its permission (`fetch_on_open`).
        session.fetch_on_open();
        if let Some(tab) = self.tabs.get_mut(&id) {
            tab.session = Some(session);
            tab.sink = Some(sink);
        }
        tracing::info!(
            tab = id,
            git,
            auto_fetch_minutes = applied.auto_fetch_minutes,
            network_timeout_secs = applied.network_timeout_secs,
            initial_commits = applied.initial_commits.unwrap_or(0),
            "opened repository tab"
        );
    }

    /// Puts the settings in force on every open tab.
    pub(super) fn reapply_settings(&self) {
        for tab in self.tabs.values() {
            let Some(session) = &tab.session else {
                continue;
            };
            apply_repo_settings(session, &self.settings.defaults);
        }
    }

    /// Lets go of everything a tab read while in front, leaving it in the
    /// strip in the state [`Hub::reserve_tab`] leaves one: a path, empty
    /// feeds, no session. Selecting it again ([`Hub::ensure_open`]) reads
    /// the repository from the start.
    ///
    /// The rows handed to QML go with the page (`RepoPageStack`), which
    /// is why the memory report forgets this tab's models — a gone
    /// model's last report left in would be counted twice. What the
    /// session read goes even with a write still running
    /// (`RepoSession::close`).
    ///
    /// Does nothing to a tab with no session.
    pub fn release_tab(&mut self, id: i32) {
        if !self.let_go_of_session(id, PageAfter::TakenDown) {
            return;
        }
        crate::harness::memprobe::forget(id);
        tracing::info!(tab = id, "released repository tab");
    }

    /// Lets go of the session behind a tab and answers whether there was
    /// one — shared by [`Hub::release_tab`] and [`Hub::restand_tab`];
    /// `page` is the whole difference.
    fn let_go_of_session(&mut self, id: i32, page: PageAfter<'_>) -> bool {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return false;
        };
        let Some(session) = tab.session.take() else {
            return false;
        };
        // The sink first, before the close: it keeps a late write's
        // answer out of the next session's page. A staying page keeps the
        // log's half (`BridgeSink::retire_reads`), retired under the
        // graph's lock as the graph is taken, so what is taken is the last
        // word the page was told — the graph's messages queued before it
        // stay queued for the page, which reads them ahead of the next
        // session's (`Feeds::clear_queued_reads_but_the_graph`). Taken
        // before the close, which throws it away (`DrawnGraph`).
        let sink = tab.sink.take();
        tab.drawn = match page {
            PageAfter::TakenDown => {
                if let Some(sink) = sink {
                    sink.retire();
                }
                None
            }
            PageAfter::Standing(_) => Some(session.take_drawn_graph(|| {
                if let Some(sink) = &sink {
                    sink.retire_reads();
                }
            })),
        };
        session.close();
        match page {
            PageAfter::TakenDown => {
                tab.feeds.release_all();
                // The next page draws them again before anything presses.
                tab.drawn_branches = Arc::default();
                // The page's diff pane goes with it, and the pictures held
                // for it (`preview_images`).
                crate::preview_images::release_tab(id);
            }
            // The wakes stay: the page attaches once, when built, and
            // would be left attached to nothing. Queued reads are the old
            // worktree's; the log's messages stay, and the graph's, which
            // the record taken above counts.
            PageAfter::Standing(_) => tab.feeds.clear_queued_reads_but_the_graph(),
        }
        tab.session_gone(page);
        // After the close: nothing more is asked of it (`LeftWrites::take`).
        if matches!(page, PageAfter::Standing(_)) {
            tab.left_writes.take(&session);
        }
        self.park_writes_of(&session);
        true
    }

    /// Files a tab's commit editor words under the worktree it stands in (see
    /// [`Draft`]). An empty draft is filed too — otherwise a cleared
    /// message would come back. `commit` is the commit that went out with
    /// these words, by its write, where the page has not heard its answer
    /// ([`Self::commit_landed`]); none, they are still the words of the one
    /// they were filed under last, where they are the same — put back before
    /// its answer was told, and left as they were.
    pub fn hold_draft(&mut self, id: i32, draft: Draft, commit: Option<u64>) {
        if let Some(tab) = self.tabs.get_mut(&id) {
            let worktree = tab.path.to_string_lossy().into_owned();
            let filed = tab.drafts.entry(worktree).or_default();
            let untouched = filed.words == draft;
            filed.commit = commit.or(filed.commit.filter(|_| untouched));
            filed.words = draft;
        }
    }

    /// The commit under `write`, asked of a session that went, landed
    /// (`TabMsg::LeftAnswered`): its words are committed, and the draft
    /// holding them goes, whichever worktree it is filed under. Answers them
    /// where the tab stands in that worktree, its page having them in the
    /// boxes.
    pub fn commit_landed(&mut self, id: i32, write: u64) -> Option<Draft> {
        let tab = self.tabs.get_mut(&id)?;
        let standing = tab.path.to_string_lossy();
        let (worktree, filed) = tab
            .drafts
            .extract_if(|_, filed| filed.commit == Some(write))
            .next()?;
        (worktree == standing).then_some(filed.words)
    }

    /// Files what was typed in the worktree a tab stands in under `to`: the
    /// same worktree, its folder renamed or kept after a refusal and spelled
    /// as git lists it (`TabsModel::follow_worktree`). Before the tab is
    /// pointed there, while `Tab::path` still names the old folder; nothing
    /// moves where the two are spelled alike.
    pub fn carry_draft(&mut self, id: i32, to: &str) {
        if let Some(tab) = self.tabs.get_mut(&id) {
            let from = tab.path.to_string_lossy().into_owned();
            if let Some(draft) = tab.drafts.remove(&from) {
                tab.drafts.insert(to.to_string(), draft);
            }
        }
    }

    /// What was typed in the worktree this tab stands in; empty for none, or
    /// for an unknown tab.
    pub fn draft(&self, id: i32) -> Draft {
        self.tabs
            .get(&id)
            .and_then(|tab| tab.drafts.get(tab.path.to_string_lossy().as_ref()))
            .map(|filed| filed.words.clone())
            .unwrap_or_default()
    }

    /// Closes a tab and cancels its session.
    pub fn close_tab(&mut self, id: i32) {
        if let Some(tab) = self.tabs.remove(&id) {
            if let Some(sink) = tab.sink {
                sink.close();
            }
            if let Some(session) = tab.session {
                session.close();
                self.park_writes_of(&session);
            }
            // Whatever its diff pane still held (`preview_images`).
            crate::preview_images::release_tab(id);
            crate::harness::memprobe::forget(id);
            tracing::info!(tab = id, "closed repository tab");
        }
    }

    /// Keeps a closed session's write loop while it has an asked write to
    /// finish — local, or over the network (`RepoSession::close`), so
    /// [`Hub::writes_settled`] and
    /// [`Hub::shutdown`] still see it. Call after the close: no new write
    /// can start then, so zero pending means git has nothing left to write:
    /// a read the loop still holds ends with the close.
    ///
    /// Only the waiting is the hub's: a reopened session queues behind
    /// this write through the worktree's order
    /// (`platitude_core::session::write_order`), not through this handle.
    fn park_writes_of(&mut self, session: &Arc<RepoSession>) {
        if session.asked_writes_pending() == 0 {
            return;
        }
        if let Some(write) = session.take_write_join() {
            self.parked_writes.push(Parked {
                session: Arc::clone(session),
                write,
            });
        }
    }

    /// Whether every write git was asked for is done: open tabs' asked
    /// writes, the parked writes of closed tabs, and the saves
    /// (`hub::saves`). A write is done at git's answer; the reads behind it
    /// stop with the close (`RepoSession::asked_writes_pending`). The quit
    /// gate (`WindowQuitGate`) keeps the window until this is true, so the
    /// join in [`Hub::shutdown`] waits for no git that is writing.
    pub fn writes_settled(&mut self) -> bool {
        self.parked_writes
            .retain(|parked| !parked.write.is_finished());
        self.parked_writes.is_empty()
            && self.saves.pending() == 0
            && self.tabs.values().all(|tab| {
                tab.session
                    .as_ref()
                    .is_none_or(|session| session.asked_writes_pending() == 0)
            })
    }

    /// The asked writes of the tab holding `id` — the session standing on
    /// it, and those its page stood away from ([`LeftWrites`])
    /// (`RepoSession::asked_writes_pending` / `asked_writes_failed`): what
    /// the leave gate waits on and compares across its wait
    /// (`TabsModel::holds`). `None` where no session stands there: a tab off
    /// the front, whose roads were held as it left.
    pub fn tab_writes(&self, id: i32) -> Option<TabWrites> {
        let tab = self.tabs.get(&id)?;
        let session = tab.session.as_ref()?;
        Some(TabWrites {
            pending: session.asked_writes_pending() + tab.left_writes.pending(),
            failed: session.asked_writes_failed() + tab.left_writes.failed(),
        })
    }

    /// Gives up on the asked writes [`Self::tab_writes`] counts
    /// (`RepoSession::abandon_asked_writes`): the leave gate's way out,
    /// where the person chose to go without waiting.
    pub fn abandon_tab_writes(&self, id: i32) {
        let Some(tab) = self.tabs.get(&id) else {
            return;
        };
        for session in tab.session.iter().chain(&tab.left_writes.sessions) {
            session.abandon_asked_writes();
        }
    }

    /// How many asked writes git has answered with a failure on the tabs a
    /// page stands on — each as [`Self::tab_writes`] counts it —, summed:
    /// what the quit gate compares across its wait, whose page in front says
    /// why. Not those of a tab off the front (`parked_writes`): no page
    /// stands to say why, and the tab says it when it is next in front
    /// (`TabMsg::LeftAnswered`). Nor those of a closed tab, which
    /// says nothing: its close waited on them and stayed for a failure, or
    /// the person chose to go without them (`TabsModel::holds`).
    pub fn writes_failed(&self) -> u64 {
        self.tabs
            .keys()
            .filter_map(|id| self.tab_writes(*id))
            .map(|writes| writes.failed)
            .sum()
    }

    /// Gives up on every asked write still out — the open tabs' and those
    /// of sessions let go of mid-write (`parked_writes`): the quit gate's way
    /// out. A configuration save (`hub::saves`) is not given up: it is a
    /// local write, which runs to its end whatever is asked
    /// (`RepoSession::abandon_asked_writes`).
    pub fn abandon_writes(&self) {
        let open = self.tabs.values().filter_map(|tab| tab.session.as_ref());
        let parked = self.parked_writes.iter().map(|parked| &parked.session);
        for session in open.chain(parked) {
            session.abandon_asked_writes();
        }
    }

    /// Re-reads every open tab's author configuration: sessions hold the
    /// last read, so a write from the app's own identity screens — the
    /// global one, a repository's (`RepoConfigModel`) — or one made outside
    /// leaves them stale (`AppBackend::recheck_identity`).
    pub fn refresh_authors(&self) {
        for tab in self.tabs.values() {
            if let Some(session) = &tab.session {
                session.refresh_author();
            }
        }
    }

    /// Has every open tab read `rebase.updateRefs` again — the moment the
    /// settings screen closes, where the person may have changed it
    /// (`RepoSession::reread_update_refs`).
    pub fn reread_update_refs(&self) {
        for tab in self.tabs.values() {
            if let Some(session) = &tab.session {
                session.reread_update_refs();
            }
        }
    }

    pub fn session(&self, id: i32) -> Option<Arc<RepoSession>> {
        self.tabs.get(&id).and_then(|t| t.session.clone())
    }

    pub fn feeds(&self, id: i32) -> Option<Arc<Feeds>> {
        self.tabs.get(&id).map(|t| Arc::clone(&t.feeds))
    }

    /// Messages waiting in each tab's feeds, as `<name>#<tab>:<depth>` for
    /// the non-empty ones. Walks `Feeds::each`, never a hand-kept list.
    pub fn feed_depths(&self) -> String {
        let mut waiting: Vec<String> = Vec::new();
        for (id, tab) in &self.tabs {
            for (name, feed) in tab.feeds.each() {
                let depth = feed.depth();
                if depth > 0 {
                    waiting.push(format!("{name}#{id}:{depth}"));
                }
            }
        }
        waiting.sort();
        waiting.join(" ")
    }

    /// Every open session with its tab number, lowest first — what the
    /// memory report walks.
    pub fn sessions(&self) -> Vec<(i32, Arc<RepoSession>)> {
        let mut open: Vec<(i32, Arc<RepoSession>)> = self
            .tabs
            .iter()
            .filter_map(|(id, tab)| tab.session.clone().map(|s| (*id, s)))
            .collect();
        open.sort_by_key(|(id, _)| *id);
        open
    }
}

/// What git said, without the command line around it — the half a screen
/// quotes (the clone box's red line, `CloneDialog.qml`).
/// The error's `Display` where git said nothing (never started, or killed
/// by the budget).
fn git_said(e: &platitude_core::GitError) -> String {
    let stderr = match e {
        platitude_core::GitError::Failed { stderr, .. }
        | platitude_core::GitError::Reported { stderr, .. } => stderr.trim(),
        _ => "",
    };
    if stderr.is_empty() {
        e.to_string()
    } else {
        stderr.to_string()
    }
}

/// Asks a tab's session something, or `None` with no session: a closed
/// tab, or one not yet opened ([`Hub::ensure_open`]).
pub fn from_session<R>(tab_id: i32, f: impl FnOnce(&Arc<RepoSession>) -> R) -> Option<R> {
    let session = Hub::with(|hub| hub.session(tab_id))??;
    Some(f(&session))
}

/// The same, dropping the answer — a slot that must hand a write's id
/// back to the page uses [`from_session`].
pub fn with_session<R>(tab_id: i32, f: impl FnOnce(&Arc<RepoSession>) -> R) {
    from_session(tab_id, f);
}

/// The sidebar section `section` has applied a listing to its rows,
/// stamped `at` as the read was taken (`session::Standing::stamp`).
///
/// Recorded for that section's own row only (`ops::Row::drawn_by`): the
/// three refs sections draw the same read on separate turns, and a section
/// that stands nothing in is not recorded. Which write it answers is the
/// stand-in's to decide (`ops::StandIn::look_again`).
pub fn listing_applied(tab_id: i32, section: &str, at: u64) {
    let Some(row) = crate::ops::Row::drawn_by(section) else {
        return;
    };
    stand_in(tab_id, |gone| gone.listing_applied(row, at));
}

/// Tab `tab_id`'s worktrees' list draws `entries`, git's newest listing:
/// whose worktrees they are is kept (`Hub::listed_home`), and the tab's
/// refusals, which the rows are drawn by, come back brought to it
/// (`Refusals::listed`) — none for a tab not open.
pub fn worktrees_drawn(
    tab_id: i32,
    entries: &[platitude_core::worktrees::WorktreeEntry],
) -> Refusals {
    Hub::with(|hub| {
        let tab = hub.tabs.get_mut(&tab_id)?;
        let home = entries.iter().find(|entry| entry.main);
        tab.listed_home = home.map(|entry| entry.path.clone());
        tab.refusals.listed(entries);
        Some(tab.refusals.clone())
    })
    .flatten()
    .unwrap_or_default()
}

/// Moves a tab's delete along and answers with the rows it leaves showing
/// as gone (`ops::StandIn`) — none for a tab this hub does not have.
///
/// The caller is handed the rows: the borrow is over before this returns,
/// so the copy a property is read from is taken with the hub free (the
/// re-entrant borrow the bridge panics on — rules/app-ui.md
/// §Qt Bridges・QML の不変条件).
pub fn stand_in(tab_id: i32, f: impl FnOnce(&mut crate::ops::StandIn)) -> crate::ops::Rows {
    Hub::with(|hub| match hub.tabs.get_mut(&tab_id) {
        Some(tab) => {
            f(&mut tab.stand_in);
            tab.stand_in.rows().clone()
        }
        None => crate::ops::Rows::default(),
    })
    .unwrap_or_default()
}

/// Moves a tab's stage presses along and answers with what `f` says — the
/// default for a tab this hub does not have (`ops::StageAhead`).
///
/// The borrow is over before this returns, as in [`stand_in`].
pub fn stage_ahead<R: Default>(tab_id: i32, f: impl FnOnce(&mut crate::ops::StageAhead) -> R) -> R {
    Hub::with(|hub| match hub.tabs.get_mut(&tab_id) {
        Some(tab) => f(&mut tab.stage_ahead),
        None => R::default(),
    })
    .unwrap_or_default()
}

/// [`stage_ahead`] for a status reader, which is not the tab: where what it
/// drew moved the presses (`ops::StageAhead::take_notice`), the tab is told
/// on its own feed (`TabMsg::PressLetGo`) — the reader cannot reach it, and
/// the tab's Commit button waits on the presses.
fn stage_ahead_drawing<R: Default>(
    tab_id: i32,
    f: impl FnOnce(&mut crate::ops::StageAhead) -> R,
) -> R {
    Hub::with(|hub| match hub.tabs.get_mut(&tab_id) {
        Some(tab) => {
            let answer = f(&mut tab.stage_ahead);
            if tab.stage_ahead.take_notice() {
                tab.feeds.tab.push(TabMsg::PressLetGo);
            }
            answer
        }
        None => R::default(),
    })
    .unwrap_or_default()
}

/// Tab `tab_id`'s worktree drew `tree` — where HEAD stands as the screen
/// shows it (`WorktreeModel`), and the rest of its reading — and
/// `head_push`, the push of the branch HEAD is on beside it. The doors read
/// HEAD off it ([`drawn_tree`]), the menus the reading ([`drawn_reading`]),
/// the toolbar's push where it sends ([`head_push_spec`]).
pub fn tree_drawn(
    tab_id: i32,
    tree: impl Into<crate::encode::TreeReading>,
    head_push: platitude_core::remote::HeadPush,
) {
    let tree = tree.into();
    // Where HEAD stands, read: a drawing before the first HEAD report (a
    // count redrawn under a stage press) says nothing of the worktree yet.
    let head_read =
        !tree.standing.head_oid.is_empty() || !tree.standing.branch.is_empty() || tree.unborn;
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            tab.drawn_tree = tree;
            tab.drawn_head_push = head_push;
            tab.left_tree = None;
            // The first such drawing of a stand is told to the tab, which
            // reads the stand again on it (`TabMsg::TreeDrawn`).
            if head_read && tab.stand.is_some_and(|stand| !stand.drawn) {
                tab.move_stand(|stand| stand.drawn = true);
                tab.feeds.tab.push(TabMsg::TreeDrawn);
            }
        }
    });
}

/// Tab `tab_id`'s worktree drew `stop` as the operation standing — none
/// where none does: what a press git would have act on whatever stands holds
/// its write to ([`drawn_stop`]). Apart from [`tree_drawn`]: the badge's tick
/// moves the step ahead of the status the rest is read off.
pub fn stop_drawn(tab_id: i32, stop: platitude_core::integrate::StopSeen) {
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            tab.drawn_stop = stop;
        }
    });
}

/// Whether tab `tab_id`'s page is in a stand ([`Stand`]): every press waits,
/// and every door shows it. None for a tab this hub does not have.
pub fn stands_down(tab_id: i32) -> bool {
    Hub::with(|hub| hub.tabs.get(&tab_id).is_some_and(|tab| tab.stand.is_some())) == Some(true)
}

/// The session of the worktree tab `tab_id` stands in has opened
/// (`TabMsg::Opened`): its stand is over once that worktree has drawn where
/// HEAD is too ([`tree_drawn`]). Every opening says it, and one nobody stood
/// for moves nothing.
pub fn stand_opened(tab_id: i32) {
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            tab.move_stand(|stand| stand.opened = true);
        }
    });
}

/// Lets tab `tab_id`'s stand go without the drawing it waits for, by `why`
/// ([`LetGo`]).
pub fn stand_let_go(tab_id: i32, why: LetGo) {
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id)
            && tab
                .stand
                .is_some_and(|stand| why == LetGo::Refused || stand.opened)
        {
            tab.stand = None;
        }
    });
}

/// Tab `tab_id`'s page forgot the worktree it is leaving and draws `tree`
/// and `head_push`, the nothing it knows now ([`tree_drawn`]) — keeping
/// where HEAD was drawn there for the session about to be let go
/// (`Hub::restand_tab`), which comes after. Its stand begins here
/// ([`Stand`]), anew where one was on (a worktree that would not open,
/// stood back home): no drawing of the worktree left counts for the one
/// stood in.
pub fn tree_forgotten(
    tab_id: i32,
    tree: impl Into<crate::encode::TreeReading>,
    head_push: platitude_core::remote::HeadPush,
) {
    let tree = tree.into();
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            let left = std::mem::replace(&mut tab.drawn_tree, tree).standing;
            tab.drawn_stop = platitude_core::integrate::StopSeen::default();
            tab.drawn_head_push = head_push;
            tab.left_tree = Some(left);
            tab.stand = Some(Stand::default());
        }
    });
}

/// Tab `tab_id`'s sidebar section `section` drew `snapshot`
/// (`NavSectionModel`). Only the branches' is kept: what a row's push and
/// a branch's delete door read (`branch_push_spec`, [`drawn_branches`]).
pub fn refs_drawn(
    tab_id: i32,
    section: &str,
    snapshot: &Arc<platitude_core::session::RefsSnapshot>,
) {
    if section != "branches" {
        return;
    }
    Hub::with(|hub| {
        if let Some(tab) = hub.tabs.get_mut(&tab_id) {
            tab.drawn_branches = Arc::clone(snapshot);
        }
    });
}

/// The branches as tab `tab_id`'s sidebar last drew them ([`refs_drawn`]);
/// an empty listing before it has, and for a tab this hub does not have.
pub fn drawn_branches(tab_id: i32) -> Arc<platitude_core::session::RefsSnapshot> {
    Hub::with(|hub| {
        hub.tabs
            .get(&tab_id)
            .map(|tab| Arc::clone(&tab.drawn_branches))
    })
    .flatten()
    .unwrap_or_default()
}

/// What a press on tab `tab_id`'s toolbar push sends, `force` as pressed:
/// the push of the branch HEAD is on decided off what the worktree drew of
/// it (`HeadPush::spec`) — the keys the button's facts are read from
/// (`RefsSnapshot::head_push`, `PublishFlow.pushFacts`). `fallback` is
/// where a branch that tracks nothing, marked nowhere, goes. `None` while
/// HEAD is on no branch or nothing of its push is known, where the push
/// goes nowhere, and where it asks where to instead (no remote at all).
pub fn head_push_spec(
    tab_id: i32,
    fallback: &str,
    force: platitude_core::remote::PushForce,
) -> Option<platitude_core::remote::PushSpec> {
    Hub::with(|hub| hub.tabs.get(&tab_id)?.drawn_head_push.spec(fallback, force)).flatten()
}

/// What a press on the push row of `branch`'s menu sends, `force` as
/// pressed: decided off the branches as the sidebar drew them and HEAD as
/// the worktree did — the reading the row draws from
/// (`RefsSnapshot::branch_push_spec`, `BranchPushRow`). `None` where the
/// row answers nothing (a branch that listing does not stand behind, the
/// branch HEAD is on), where it asks where the branch goes instead, and
/// where the push goes nowhere.
pub fn branch_push_spec(
    tab_id: i32,
    branch: &str,
    fallback: &str,
    force: platitude_core::remote::PushForce,
) -> Option<platitude_core::remote::PushSpec> {
    Hub::with(|hub| {
        let tab = hub.tabs.get(&tab_id)?;
        tab.drawn_branches
            .branch_push_spec(branch, fallback, force, &tab.drawn_tree.standing)
    })
    .flatten()
}

/// Where tab `tab_id`'s worktree stands as it last drew it; nowhere
/// (`TreeStanding::default`) before it has drawn, and for a tab this hub
/// does not have.
pub fn drawn_tree(tab_id: i32) -> platitude_core::offers::TreeStanding {
    Hub::with(|hub| {
        hub.tabs
            .get(&tab_id)
            .map(|tab| tab.drawn_tree.standing.clone())
    })
    .flatten()
    .unwrap_or_default()
}

/// The stopped operation as tab `tab_id`'s worktree last drew it
/// ([`stop_drawn`]); none before it has drawn, and for a tab this hub does
/// not have.
pub fn drawn_stop(tab_id: i32) -> platitude_core::integrate::StopSeen {
    Hub::with(|hub| hub.tabs.get(&tab_id).map(|tab| tab.drawn_stop.clone()))
        .flatten()
        .unwrap_or_default()
}

/// The whole of what tab `tab_id`'s worktree read as it last drew it
/// ([`tree_drawn`]); nothing read before it has drawn.
pub fn drawn_reading(tab_id: i32) -> crate::encode::TreeReading {
    Hub::with(|hub| hub.tabs.get(&tab_id).map(|tab| tab.drawn_tree.clone()))
        .flatten()
        .unwrap_or_default()
}

/// One of a tab's status readers has drawn a status that looked at `looked`
/// (`ops::StageAhead::drawn`).
pub fn status_drawn(tab_id: i32, reader: crate::ops::Reader, looked: u64) {
    stage_ahead_drawing(tab_id, |ahead| ahead.drawn(reader, looked));
}

/// The open diff draws `seen` — its key and fingerprint — read as `read`
/// for the ask numbered `asked`, or a diff of none of this window's files
/// (`ops::StageAhead::diff_drawn`).
pub fn diff_drawn(
    tab_id: i32,
    seen: Option<(String, u64)>,
    read: Option<crate::ops::DiffRead>,
    asked: u64,
) {
    stage_ahead_drawing(tab_id, |ahead| ahead.diff_drawn(seen, read, asked));
}

/// The open diff asked for a read under its number `asked`
/// (`ops::StageAhead::diff_asked`).
pub fn diff_asked(tab_id: i32, asked: u64) {
    stage_ahead(tab_id, |ahead| ahead.diff_asked(asked));
}

/// The parts drawn over the diff `key` read with `fingerprint`
/// (`ops::StageAhead::diff_parts`).
pub fn diff_parts(tab_id: i32, key: &str, fingerprint: u64) -> Vec<crate::ops::DiffPart> {
    stage_ahead(tab_id, |ahead| ahead.diff_parts(key, fingerprint))
}

/// A status a reader holds, drawn with the stage presses still out over it
/// (`ops::StageAhead::picture`); `None` where they move nothing in it.
///
/// Whether a row's path is a directory is the disk's to say (a gitlink stays
/// where it is): read from this tab's worktree, once a path while presses are
/// out, for the rows a press of rows reaches — a whole bucket's asks nothing
/// (`ops::stage_ahead::picture_of`) — so a status with none costs no lookup.
pub fn status_picture(
    tab_id: i32,
    looked: u64,
    base: &platitude_core::status::WorktreeStatus,
    marks: &[platitude_core::session::EolMark],
) -> Option<crate::ops::Picture> {
    if !stage_ahead(tab_id, |ahead| ahead.unseen()) {
        return None;
    }
    // A picture lets no press go: only a drawing does (`status_drawn`). It
    // can move the doors of a press whose status read failed, which the tab
    // is told as it is of a drawing's news.
    let workdir = from_session(tab_id, |s| s.workdir()).flatten();
    stage_ahead_drawing(tab_id, |ahead| {
        ahead.picture(looked, base, marks, |path| {
            directory_in(workdir.as_deref(), path)
        })
    })
}

/// Whether `path` is a directory in `workdir`, as a row's press asks it
/// (`status_picture`) — once a path while presses are out, on the press's
/// own turn: a press of chosen rows pays one look per row (the order of the
/// cost is in ci/baseline/code-costs-windows-x64.md). With no worktree to
/// look in every path counts as one,
/// so a press of rows leaves its tracked rows to the status rather than
/// guess (untracked rows and a whole bucket's press ask no disk, and move
/// all the same).
fn directory_in(workdir: Option<&std::path::Path>, path: &str) -> bool {
    match workdir {
        Some(workdir) => std::fs::symlink_metadata(workdir.join(path)).is_ok_and(|m| m.is_dir()),
        None => true,
    }
}

fn minutes_to_interval(minutes: u32) -> Option<std::time::Duration> {
    (minutes > 0).then(|| std::time::Duration::from_secs(u64::from(minutes) * 60))
}

/// Puts the settings in force on one session — every value a session runs
/// by passes through here, so none is written but never applied: a key
/// added to the settings is added here too (`git_path` and `git_concurrency`
/// are the application's: `resolve_git`, `Hub::set_git_concurrency`). The
/// Hub keeps no auto-fetch interval of its own (it would double
/// `settings.defaults`). `settings.toml` holds no
/// per-repository value — every tab runs the same numbers, so
/// `AppBackend.autoFetchMinutes` is the truth for all repositories and the
/// fetch button's tooltip may name it. What varies per repository is state
/// only, held by the session: no remote (`known_to_have_no_remote`) and
/// the stop after repeated failures (`suspend_auto_fetch`).
fn apply_repo_settings(session: &Arc<RepoSession>, applied: &platitude_core::settings::Defaults) {
    session.set_auto_fetch(minutes_to_interval(applied.auto_fetch_minutes));
    session.set_network_timeout(std::time::Duration::from_secs(applied.network_timeout_secs));
    // Off holds for an opening's pass too, not only the page's pace.
    session.set_worktrees_pace(applied.worktrees_pace());
    session.set_pace_bounds(applied.pace_bounds());
    // Walks nothing twice on a new session: with no workdir yet the
    // restart returns, and the opening's own `restart_log` reads this.
    session.set_log_limit(applied.initial_commits);
}

#[cfg(test)]
mod tests {
    use super::*;
    use platitude_core::Oid;
    use platitude_core::preview::PictureBlob;

    use super::super::testkit::bare;

    /// A picture to hold, by an object nothing reads here.
    fn picture() -> PictureBlob {
        let oid = Oid::from_hex_str("0123456789abcdef0123456789abcdef01234567").expect("an id");
        PictureBlob::new(oid, 3, "logo.png")
    }

    /// A push of `main` to `origin`, as a press asks it.
    fn push() -> platitude_core::session::RemoteWrite {
        use platitude_core::remote::{PushForce, PushSpec, RemoteBranch};
        platitude_core::session::RemoteWrite::Push {
            spec: PushSpec {
                target: RemoteBranch {
                    remote: "origin".into(),
                    branch: "main".into(),
                },
                local: "refs/heads/main".into(),
                set_upstream: false,
                force: PushForce::None,
                lands: platitude_core::remote::TrackingRef::listed("origin/main"),
            },
        }
    }

    /// The quit gate waits on a write an open tab asked for until git has
    /// answered it (`Hub::writes_settled`) — a push too, which a close lets
    /// run out; with none out, on nothing.
    #[test]
    fn the_quit_waits_on_a_push_an_open_tab_has_out() {
        let tab = super::super::testkit::installed_tab();
        super::super::testkit::open_installed_tab(tab);
        let settled = || Hub::with(Hub::writes_settled).expect("a hub");
        assert!(settled(), "nothing asked");
        from_session(tab, |s| s.submit(push()).map(|asked| asked.id))
            .flatten()
            .expect("accepted");
        assert!(!settled(), "the push holds it");
    }

    /// A road off a tab waits on the push the tab asked before it stood in
    /// another worktree too (`Hub::tab_writes`, `LeftWrites`): the page
    /// stayed through the move, and the person asked for it there. A tab
    /// that left the front has had its roads held, and is asked no more.
    #[test]
    fn a_road_off_a_tab_waits_on_what_it_asked_before_it_stood_elsewhere() {
        let tab = super::super::testkit::installed_tab();
        super::super::testkit::open_installed_tab(tab);
        let pending = || {
            Hub::with(|hub| hub.tab_writes(tab))
                .flatten()
                .map(|writes| writes.pending)
        };
        assert_eq!(pending(), Some(0), "nothing asked");
        from_session(tab, |s| s.submit(push()).map(|asked| asked.id))
            .flatten()
            .expect("accepted");
        assert_eq!(pending(), Some(1));
        assert_eq!(
            Hub::with(|hub| hub.restand_tab(tab, PathBuf::from("elsewhere"))),
            Some(true)
        );
        assert_eq!(
            pending(),
            Some(1),
            "asked on this tab, wherever it stands now"
        );
        Hub::with(|hub| hub.release_tab(tab));
        assert_eq!(pending(), None, "off the front: its roads were held");
        super::super::testkit::open_installed_tab(tab);
        assert_eq!(pending(), Some(0), "back in front, on what it asks now");
    }

    /// A session opening on a tab drops what was queued for the page from
    /// the one before — a word that one of its writes settled among it — and
    /// tells the page to read its writes out again
    /// (`Feeds::clear_queued_reads`).
    #[test]
    fn a_session_opening_drops_the_last_ones_queued_reads() {
        let tab = super::super::testkit::installed_tab();
        let feeds = Hub::with(|hub| Arc::clone(&hub.tabs[&tab].feeds)).expect("a hub");
        feeds.tab.push(TabMsg::WriteSettled { id: 1 });
        super::super::testkit::open_installed_tab(tab);
        let left = feeds.tab.drain();
        assert!(
            !left
                .iter()
                .any(|msg| matches!(msg, TabMsg::WriteSettled { .. })),
            "{left:?}"
        );
        assert!(
            left.iter().any(|msg| matches!(msg, TabMsg::OutsMoved)),
            "{left:?}"
        );
    }

    /// A closed tab's page goes without its diff pane clearing, so the
    /// close itself lets go of what the pane held (`preview_images`), and
    /// of nothing another tab holds.
    #[test]
    fn closing_a_tab_lets_go_of_its_pictures() {
        let mut hub = bare(900);
        let repo = PathBuf::from("repo");
        let closed = hub.reserve_tab(repo.clone(), repo.clone()).expect("a tab");
        let open = hub.reserve_tab(repo.clone(), repo).expect("a tab");
        let gone = crate::preview_images::hold(closed, picture(), None);
        let kept = crate::preview_images::hold(open, picture(), None);

        hub.close_tab(closed);
        assert!(!crate::preview_images::is_held(&gone));
        assert!(crate::preview_images::is_held(&kept));

        hub.close_tab(open);
        assert!(!crate::preview_images::is_held(&kept));
    }

    /// A tab let go of stays, with no session, to be read from the start
    /// when selected again (`Hub::release_tab`): its page goes with the
    /// session, and the pictures the page's diff pane held go with the
    /// page; another tab's stay.
    #[test]
    fn releasing_a_tab_lets_go_of_its_pictures() {
        let mut hub = bare(950);
        let repo = PathBuf::from("repo");
        let released = hub.open_tab(repo.clone(), repo.clone()).expect("a tab");
        let open = hub.open_tab(repo.clone(), repo).expect("a tab");
        let gone = crate::preview_images::hold(released, picture(), None);
        let kept = crate::preview_images::hold(open, picture(), None);

        hub.release_tab(released);
        assert!(!crate::preview_images::is_held(&gone));
        assert!(crate::preview_images::is_held(&kept));
        assert!(hub.tabs.contains_key(&released), "let go of, not closed");

        hub.release_tab(open);
        assert!(!crate::preview_images::is_held(&kept));
    }

    /// A tab stood in another worktree carries the graph's record over to
    /// the next session (`DrawnGraph`), which counts every graph message
    /// the last session sent: one still queued for the page stays queued
    /// through the let-go and the opening, or the page stands a generation
    /// behind the record and the next session's first relay walks the graph
    /// again. The other worktree's reads go.
    #[test]
    fn standing_in_another_worktree_keeps_the_graphs_queue_and_drops_the_reads() {
        let mut hub = bare(1_000);
        let repo = PathBuf::from("repo");
        let id = hub.open_tab(repo.clone(), repo).expect("a tab");
        let feeds = hub.feeds(id).expect("the tab's feeds");
        feeds.graph.push(GraphMsg::Started { generation: 7 });
        feeds.stash.push(StashList {
            entries: Vec::new(),
            looked: 0,
        });

        assert!(hub.restand_tab(id, PathBuf::from("other")));
        assert_eq!(
            feeds.graph.depth(),
            1,
            "the graph's message is the page's to read"
        );
        assert_eq!(feeds.stash.depth(), 0, "the other worktree's read is not");
    }

    /// A git put in force is spawned by every command asked after it, which
    /// waits in the slots the ones before it wait in: the limit is the
    /// machine's, not a git's.
    #[test]
    fn a_git_put_in_force_waits_in_the_same_slots() {
        let mut hub = bare(1_100);
        let before = hub.executor();
        let other = PathBuf::from("elsewhere").join("git");
        hub.put_git_in_force(&other);
        assert_eq!(hub.executor().program(), other.as_os_str());
        assert!(Arc::ptr_eq(before.slots(), hub.executor().slots()));
    }

    /// A row's path is a directory where the disk says so — a gitlink's
    /// folder, not a file or a path gone — and every path is one with no
    /// worktree to look in.
    #[test]
    fn a_directory_is_the_disks_to_say_and_every_path_with_no_worktree() {
        let dir = crate::temp::root().join(format!("pgg-stage-dirs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("nested")).expect("a folder");
        std::fs::write(dir.join("file.txt"), "x\n").expect("a file");

        assert!(directory_in(Some(&dir), "nested"));
        assert!(!directory_in(Some(&dir), "file.txt"));
        assert!(!directory_in(Some(&dir), "gone.txt"), "nothing there");
        assert!(directory_in(None, "file.txt"), "no worktree: counted one");

        std::fs::remove_dir_all(&dir).expect("clean up");
    }

    /// With no worktree to look in, a press of rows leaves its tracked rows
    /// to the status — and moves an untracked one, which asks no disk.
    #[test]
    fn with_no_worktree_a_press_of_rows_moves_only_what_asks_no_disk() {
        use crate::ops::{Reach, Side};
        use platitude_core::status::{StatusItem, WorktreeStatus};

        let tab = super::super::testkit::installed_tab();
        let paths = ["b.txt", "u.txt"].map(String::from).into_iter().collect();
        assert!(stage_ahead(tab, |ahead| ahead.asked(
            Side::Stage,
            Reach::Paths(paths),
            Some(7)
        )));
        let base = WorktreeStatus {
            items: vec![
                StatusItem::Tracked {
                    staged: '.',
                    unstaged: 'M',
                    path: "b.txt".to_string(),
                    orig_path: None,
                },
                StatusItem::Untracked {
                    path: "u.txt".to_string(),
                },
            ],
            ..WorktreeStatus::default()
        };

        let picture = status_picture(tab, 0, &base, &[]).expect("the untracked row moved");
        assert_eq!(
            picture.status.items[0], base.items[0],
            "the tracked row waits"
        );
        assert_eq!(
            picture.status.items[1],
            StatusItem::Tracked {
                staged: 'A',
                unstaged: '.',
                path: "u.txt".to_string(),
                orig_path: None,
            }
        );
    }

    /// A folder that is not there, one that is no worktree now and one git
    /// never answered for are three things the notice says; the rest go by
    /// the picker's word, git ending in an error over a worktree that is
    /// whole among them.
    #[test]
    fn a_worktree_that_did_not_open_is_said_by_what_git_made_of_its_folder() {
        use platitude_core::GitError;
        let path = || PathBuf::from("topic");
        let command = || "git rev-parse".to_string();
        for (error, kind, why) in [
            (
                GitError::NoSuchFolder { path: path() },
                "plain",
                FOLDER_GONE,
            ),
            (
                GitError::NotARepository {
                    path: path(),
                    stderr: String::new(),
                    bare: true,
                },
                "bare",
                NOT_A_WORKTREE,
            ),
            (
                GitError::NotAWorktree { path: path() },
                "other",
                NOT_A_WORKTREE,
            ),
            (
                GitError::BrokenRepository {
                    command: command(),
                    code: 128,
                    stderr: String::new(),
                },
                "other",
                NOT_A_WORKTREE,
            ),
            (
                GitError::Failed {
                    command: command(),
                    code: 128,
                    stderr: String::new(),
                },
                "other",
                "other",
            ),
            (
                GitError::TimedOut {
                    command: command(),
                    timeout: std::time::Duration::ZERO,
                },
                "other",
                "timed-out",
            ),
            (
                GitError::UntrustedOwner {
                    path: path(),
                    stderr: String::new(),
                },
                "untrusted",
                "untrusted",
            ),
            (GitError::Cancelled { command: command() }, "other", "other"),
        ] {
            assert_eq!(worktree_why(&error, kind), why, "{error:?}");
        }
    }
}
