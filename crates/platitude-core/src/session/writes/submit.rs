//! The queue's door: a write planned off its value ([`Write`]), numbered,
//! placed in its worktrees' orders and queued under one lock, and answered
//! with what it was accepted under ([`Accepted`]).

use super::super::write_order;
use super::*;

/// The worktrees' orders one write takes a turn in
/// (`session::write_order`).
struct Turns {
    /// This worktree's: the write changes what it holds — its kind's word
    /// ([`OperationKind::writes_here`]), or a push that writes here too
    /// (`Planned::writing_here`).
    here: bool,
    /// Other worktrees' it puts work into or reads work out of.
    others: Vec<Arc<WriteOrder>>,
}

impl RepoSession {
    /// Accepts one write for the queue. Answers with what the tab registers
    /// it under — the id every event about it carries, what it may change,
    /// the names it takes off the screen — or `None` once the session's loop
    /// has ended (an id then would name a write nothing answers).
    ///
    /// Accepted synchronously, so queue order is the order the UI asked in
    /// (`session::write`).
    pub fn submit(self: &Arc<Self>, write: impl Into<Write>) -> Option<Accepted> {
        let Planned {
            kind,
            after,
            footprint,
            removes,
            leaving,
            orders,
            writes_here,
            task,
        } = write.into().plan(self);
        let turns = Turns {
            here: writes_here,
            others: self.other_orders(orders),
        };
        let id = self.accept(kind, after, footprint.clone(), leaving, turns, task)?;
        Some(Accepted {
            id,
            footprint,
            removes,
        })
    }

    /// A fetch nobody asked for (`session::auto_fetch`): what every fetch may
    /// change, read behind as refs alone, in this worktree's order. Its lane
    /// is the kind's (`OperationKind::lane`) — the timer's and the opening's
    /// kinds die with a close.
    pub(in crate::session) fn submit_unasked_fetch<F, Fut>(
        self: &Arc<Self>,
        kind: OperationKind,
        run: F,
    ) -> Option<OperationId>
    where
        F: FnOnce(GitExecutor, RepoInfo, CancellationToken) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<(), GitError>> + Send + 'static,
    {
        debug_assert_eq!(kind.lane(), Lane::UnaskedFetch, "{kind:?} is asked");
        self.accept(
            kind,
            AfterWrite::Refs,
            fetch_footprint(),
            None,
            Turns {
                here: kind.writes_here(),
                others: Vec::new(),
            },
            task(run),
        )
    }

    /// The orders of the other worktrees `orders` names, less this one's and
    /// any named twice.
    fn other_orders(&self, orders: Orders) -> Vec<Arc<WriteOrder>> {
        let own = self.write_order();
        match orders {
            Orders::Own => Vec::new(),
            Orders::Into(git_dirs) => {
                let mut found: Vec<Arc<WriteOrder>> = Vec::new();
                for git_dir in git_dirs {
                    let order = write_order::of(&git_dir);
                    let known = own
                        .iter()
                        .chain(&found)
                        .any(|held| Arc::ptr_eq(held, &order));
                    if !known {
                        found.push(order);
                    }
                }
                found
            }
            Orders::Reading(there) => write_order::on_workdir(&there)
                .filter(|order| !own.iter().any(|held| Arc::ptr_eq(held, order)))
                .into_iter()
                .collect(),
        }
    }

    fn accept(
        self: &Arc<Self>,
        kind: OperationKind,
        after: AfterWrite,
        footprint: Footprint,
        leaving: Option<Pending>,
        turns: Turns,
        task: Task,
    ) -> Option<OperationId> {
        let stands_in = leaving.is_some();
        // The place in the tree's order is taken inside the call that hands
        // the id back, so a tab opened over a running write cannot step in
        // front of it (`session::write_order`). Taken by what changes this
        // worktree ([`Turns::here`]), not by lane: a composite delete is
        // network-paced yet takes a ref away here.
        //
        // **Numbered, placed and queued under one lock.** The loop serves
        // the queue in order — but for an unasked fetch, which takes no place
        // (`Line::next`) — and each request waits for its own place, so a pair
        // placed in the other order than queued leaves the loop waiting, for
        // good, on a place held by a request only it can run. Numbered
        // outside, two racing requests could also be logged in the wrong
        // order across sessions. Ids answer to equality alone
        // ([`OperationId`]).
        let (operation, asked, sent) = {
            let _accepting = relock(&self.accepting);
            let operation = Operation::new(kind, after);
            // Every write somebody asked for is counted, for the quit gate
            // (`asked_writes_pending`); an unasked fetch dies with a close.
            let asked = operation.lane.asked();
            let own = turns.here.then(|| self.write_order()).flatten();
            let (place, into) = write_order::take_places(own.as_ref(), &turns.others);
            // Counted before it is sent, so the count can never trail the
            // queue: the loop's decrement pairs with exactly one increment.
            if asked {
                self.asked_writes.fetch_add(1, Ordering::SeqCst);
            }
            // Written down before it is sent, so no answer can come for a
            // delete that is not.
            if let Some(leaving) = leaving {
                self.leave(operation.id, leaving);
            }
            // Fails only once the loop has ended.
            let sent = self.write_tx.send(WriteRequest {
                operation,
                place,
                into,
                footprint,
                run: task,
                generation: relock(&self.abandoned).generation,
            });
            (operation, asked, sent)
        };
        // A refused request is dropped here with its place, which is how a
        // tree stops waiting for a write nobody will run.
        if sent.is_err() {
            if asked {
                self.asked_writes.fetch_sub(1, Ordering::SeqCst);
            }
            self.leaving_done(operation.id);
            tracing::debug!(?operation, "write not accepted: the session is closed");
            return None;
        }
        if stands_in {
            self.relay_screen_soon();
        }
        Some(operation.id)
    }
}
