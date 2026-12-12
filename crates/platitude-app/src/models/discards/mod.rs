//! What destructive operations took away from the repository on screen,
//! read off git's reflogs and Platitude GG's own record
//! when the discard log asks (`platitude_core::discards`), and brought back
//! through the tab's session.
//!
//! Off the session, as `RepoConfigModel`'s reads are: the log reads when it
//! is opened and when it is asked again, not on the session's refresh. An
//! answer is matched to its ask by number, and the next ask cancels the
//! read before it. A restore is a write, queued on the tab's session like
//! every other (`ElsewhereWrite::RestoreDiscard`).
//!
//! **One ask is answered twice**: what was taken away since the moment the
//! list's first fold starts at (`discards::read_since`), then the whole
//! (`discards::read_repo`) — both under way from the ask, the first the
//! lighter, so the newest entries need not wait for everything the reflogs
//! hold. What each answer leaves standing is [`Standing`]'s.

use std::path::PathBuf;
use std::sync::Arc;

use platitude_core::Oid;
use platitude_core::discards::Discard;
use platitude_core::session::ElsewhereWrite;
use qtbridge::qobject;
use tokio_util::sync::CancellationToken;

use crate::encode::DiscardRows;
use crate::hub::{Feed, Hub};

use super::qml_register;

mod qobject;

/// What a spawned read sends back.
enum DiscardMsg {
    /// The first answer: what was taken away at or after `since`.
    First {
        generation: u64,
        since: i64,
        found: Vec<Discard>,
    },
    /// The whole answer, the ask's last.
    Whole {
        generation: u64,
        found: Vec<Discard>,
    },
    Failed {
        generation: u64,
        message: String,
    },
}

/// The entries standing, and how much of the log they are.
#[derive(Default)]
struct Standing {
    /// The entries, newest first, by row — what the graph draws for the one
    /// picked, and what a restore brings back.
    found: Vec<Discard>,
    /// The entries from before the last first answer's moment are a whole
    /// read's.
    whole_stands: bool,
    /// A first answer stands with nothing read past it: the entries are the
    /// newest alone, and how many older ones there are is not known.
    rest_unread: bool,
}

impl Standing {
    /// A first answer — the entries at or after `since`: over a whole
    /// answer standing it takes the place of the entries of its time and
    /// leaves the older ones, as a read again leaves every row until it
    /// answers; with none standing it is all there is, the rest unread.
    fn take_first(&mut self, mut found: Vec<Discard>, since: i64) {
        let standing = std::mem::take(&mut self.found);
        if self.whole_stands {
            found.extend(standing.into_iter().filter(|entry| entry.at < since));
        }
        self.rest_unread = !self.whole_stands;
        self.found = found;
    }

    fn take_whole(&mut self, found: Vec<Discard>) {
        self.found = found;
        self.whole_stands = true;
        self.rest_unread = false;
    }

    /// A read that failed leaves nothing standing: the rows of an earlier
    /// read, or of this one's first answer, would stay up to be picked and
    /// restored under a failure that may mean they moved.
    fn fail(&mut self) {
        *self = Self::default();
    }
}

pub struct DiscardModel {
    /// The entries, newest first, as QML words them (`RecoverEntries`).
    rows: DiscardRows,
    standing: Standing,
    /// "idle" | "reading" | "ready" | "error".
    state: String,
    /// git's words when the read failed.
    error: String,
    feed: Arc<Feed<DiscardMsg>>,
    attached: bool,
    /// The tab whose session a restore is queued on.
    tab_id: i32,
    /// The number of the read standing; an answer under any other is dropped.
    generation: u64,
    cancel: Option<CancellationToken>,
    /// [`Standing::rest_unread`], as the rows were laid.
    rest_unread: bool,
    /// How many times the rows have been laid: anew at each answer, and what
    /// went by a row's number is found again by its key (`key_at`).
    answers: i32,
}

impl Default for DiscardModel {
    fn default() -> Self {
        Self {
            rows: DiscardRows::default(),
            standing: Standing::default(),
            state: "idle".into(),
            error: String::new(),
            feed: Arc::new(Feed::default()),
            attached: false,
            tab_id: 0,
            generation: 0,
            cancel: None,
            rest_unread: false,
            answers: 0,
        }
    }
}

impl DiscardModel {
    fn listen(&mut self) {
        if self.attached {
            return;
        }
        self.feed.attach(crate::hub::Wake::drain(self, Self::drain));
        self.attached = true;
    }

    /// Reads `path`'s reflogs, each to `limit` lines (the graph's window), or
    /// whole — what was taken away since `since` first.
    fn read(&mut self, path: String, limit: Option<usize>, since: i64) {
        if path.is_empty() {
            return;
        }
        self.generation += 1;
        if let Some(previous) = self.cancel.take() {
            previous.cancel();
        }
        let cancel = CancellationToken::new();
        self.cancel = Some(cancel.clone());
        self.state = "reading".into();
        self.listen();
        let feed = Arc::clone(&self.feed);
        let generation = self.generation;
        let spawned = Hub::with(|hub| {
            let Some(handle) = hub.runtime_handle() else {
                return false;
            };
            let executor = hub.executor();
            handle.spawn(async move {
                use platitude_core::discards::{read_repo, read_since};
                let workdir = PathBuf::from(&path);
                // The first answer is pushed as it comes, the whole read under
                // way beside it; a whole read that ends first is the answer,
                // and the first read is dropped where it stands (its gits
                // with it). A first read that fails says nothing: the whole
                // read meets the same repository, and its answer or its
                // failure is the ask's.
                let first = async {
                    match read_since(&executor, &workdir, limit, since, &cancel).await {
                        Ok(found) => feed.push(DiscardMsg::First {
                            generation,
                            since,
                            found,
                        }),
                        Err(e) => {
                            tracing::debug!(error = %e, "the discard log's first read failed");
                        }
                    }
                };
                let whole = read_repo(&executor, &workdir, limit, &cancel);
                tokio::pin!(whole);
                let answer = tokio::select! {
                    biased;
                    answer = &mut whole => answer,
                    () = first => whole.await,
                };
                match answer {
                    Ok(found) => feed.push(DiscardMsg::Whole { generation, found }),
                    Err(e) if e.is_cancelled() => {}
                    Err(e) => feed.push(DiscardMsg::Failed {
                        generation,
                        message: e.to_string(),
                    }),
                }
            });
            true
        })
        .unwrap_or(false);
        if !spawned {
            self.fail("internal: runtime unavailable".into());
        }
        self.changed();
    }

    /// What the feed posts its consumer (`hub::Wake`).
    fn drain(&mut self) {
        for msg in self.feed.drain() {
            match msg {
                DiscardMsg::First { generation, .. }
                | DiscardMsg::Whole { generation, .. }
                | DiscardMsg::Failed { generation, .. }
                    if generation != self.generation =>
                {
                    tracing::debug!(
                        generation,
                        "a reflog read answered an ask the log has moved past"
                    );
                }
                DiscardMsg::First { since, found, .. } => {
                    self.standing.take_first(found, since);
                    self.lay();
                }
                DiscardMsg::Whole { found, .. } => {
                    self.standing.take_whole(found);
                    self.lay();
                    self.state = "ready".into();
                    self.error = String::new();
                }
                DiscardMsg::Failed { message, .. } => self.fail(message),
            }
        }
        self.changed();
    }

    /// Lays what stands as the rows.
    fn lay(&mut self) {
        self.rows = crate::encode::discard_rows(&self.standing.found);
        self.rest_unread = self.standing.rest_unread;
        self.answers = self.answers.wrapping_add(1);
    }

    /// The read failed, in git's words: nothing is left standing
    /// ([`Standing::fail`]).
    fn fail(&mut self, message: String) {
        self.standing.fail();
        self.lay();
        self.state = "error".into();
        self.error = message;
    }

    fn entry(&self, index: i32) -> Option<&Discard> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.standing.found.get(i))
    }

    fn index_of(&self, key: &str) -> i32 {
        if key.is_empty() {
            return -1;
        }
        self.standing
            .found
            .iter()
            .position(|entry| crate::encode::discard_key(entry) == key)
            .and_then(|at| i32::try_from(at).ok())
            .unwrap_or(-1)
    }

    /// The entry's tips on the graph, each once, full hex — the parts'
    /// where they stand, none for a part that draws nothing
    /// (`Part::drawn_tip`).
    fn tips_of(&self, index: i32) -> Vec<(Oid, &'static str)> {
        let mut seen = std::collections::HashSet::new();
        self.entry(index)
            .map(|entry| {
                entry
                    .parts
                    .iter()
                    .filter_map(|part| {
                        let tip = part.drawn_tip()?;
                        seen.insert(tip)
                            .then(|| (tip, crate::encode::look_word(part.look)))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The remotes a restore of the entry puts back as settings alone
    /// (`Part::fetched_after`).
    fn fetched_after(&self, index: i32) -> Vec<String> {
        self.entry(index)
            .map(|entry| {
                entry
                    .parts
                    .iter()
                    .filter_map(|part| part.fetched_after().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Each copy part's base made for it, and the commit it stands on.
    fn stands_of(&self, index: i32) -> Vec<String> {
        self.entry(index)
            .map(|entry| {
                entry
                    .parts
                    .iter()
                    .filter_map(|part| {
                        let stands = part.stands?;
                        Some(format!(
                            "{} {} {}",
                            part.tip.to_hex(),
                            stands.made.to_hex(),
                            stands.on.to_hex()
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The commits every part of the entry would bring back.
    fn lost_of(&self, index: i32) -> Vec<String> {
        self.entry(index)
            .map(|entry| entry.lost().iter().map(Oid::to_hex).collect())
            .unwrap_or_default()
    }

    /// Queues the restore of the entry's part `part`, or of every part
    /// (`part` < 0); the id the session took it under.
    fn restore(&self, index: i32, part: i32) -> Option<platitude_core::OperationId> {
        let entry = self.entry(index)?;
        let parts = match usize::try_from(part) {
            Ok(at) => entry.parts.get(at).cloned().into_iter().collect(),
            Err(_) => entry.parts.clone(),
        };
        if parts.is_empty() {
            return None;
        }
        // It brings back any kind of thing: every write out holds it.
        let gate = crate::hub::Gate::Door(platitude_core::doors::Door::Recover);
        crate::hub::ask_pressed(
            self.tab_id,
            gate,
            ElsewhereWrite::RestoreDiscard { parts },
            crate::ops::Asked::Recover,
        )
        .map(|asked| asked.id)
    }
}

qml_register!(DiscardModel, "DiscardModel", singleton = false);

#[cfg(test)]
mod tests {
    use platitude_core::discards::DiscardKind;

    use super::*;

    fn taken(name: &str, at: i64) -> Discard {
        Discard {
            kind: DiscardKind::Reset,
            name: name.to_string(),
            remote: String::new(),
            worktree: String::new(),
            worktree_path: String::new(),
            at,
            parts: Vec::new(),
        }
    }

    fn names(standing: &Standing) -> Vec<&str> {
        standing
            .found
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }

    /// With no whole answer standing, a first answer is all there is and
    /// the rest is unread — at the first read, and after a read that
    /// failed; the whole answer reads it.
    #[test]
    fn a_first_answer_alone_leaves_the_rest_unread_until_the_whole_one() {
        let mut standing = Standing::default();

        standing.take_first(vec![taken("new", 140)], 100);
        assert_eq!(
            (names(&standing), standing.rest_unread),
            (vec!["new"], true)
        );

        standing.take_whole(vec![taken("new", 140), taken("old", 10)]);
        assert_eq!(
            (names(&standing), standing.rest_unread),
            (vec!["new", "old"], false)
        );

        standing.fail();
        assert_eq!((names(&standing), standing.rest_unread), (vec![], false));
        standing.take_first(vec![taken("new", 140)], 100);
        assert_eq!(
            (names(&standing), standing.rest_unread),
            (vec!["new"], true)
        );
    }

    /// Over a whole answer the standing rows of the first answer's time go
    /// — the one of its very second too, and one brought back since with
    /// them — and the older ones stay under it, none of them unread.
    #[test]
    fn a_first_answer_takes_the_place_of_the_standing_rows_of_its_time() {
        let mut standing = Standing::default();
        standing.take_whole(vec![
            taken("brought back since", 130),
            taken("at the moment", 100),
            taken("before it", 99),
            taken("long before", 10),
        ]);

        standing.take_first(vec![taken("new", 140), taken("at the moment", 100)], 100);

        assert_eq!(
            (names(&standing), standing.rest_unread),
            (
                vec!["new", "at the moment", "before it", "long before"],
                false
            )
        );
    }
}
