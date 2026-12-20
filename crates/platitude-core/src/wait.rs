//! What a unit test waits with: the budget that names a hung await, and
//! the hand that drives a future to the point where it has to wait. Twin
//! of `tests/it/support/wait.rs`, which a unit test cannot reach.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};
use std::time::Duration;

/// Backstop for a whole wait: nothing correct takes this long. Same as
/// the integration suite's `OVERALL_BUDGET`.
pub(crate) const OVERALL_BUDGET: Duration = Duration::from_secs(900);

/// Bounds an await that no event answers — a hand-stepped tick, a
/// tracked completion, a spawned task — so one nobody schedules fails
/// by name.
pub(crate) async fn bounded<T>(what: &str, wait: impl Future<Output = T>) -> T {
    match tokio::time::timeout(OVERALL_BUDGET, wait).await {
        Ok(answer) => answer,
        Err(_) => panic!("{what}: no answer within the overall budget ({OVERALL_BUDGET:?})"),
    }
}

/// Polls `future` once, so it runs to its first wait point and stops
/// there (core.md §非同期・並行テストの実装方針). After `Pending`, awaiting it
/// carries on from that point.
pub(crate) fn poll_once<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    Pin::new(future).poll(&mut cx)
}

/// What `ask` answers, once it is seen to put its first question to a
/// blocking thread: the one such thread its runtime has is held, so a
/// question put to it is out at the first poll, and one asked on the worker
/// is answered within that poll.
pub(crate) fn answered_off_the_workers<T>(what: &str, ask: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .expect("a runtime");
    runtime.block_on(async {
        let (release, held) = std::sync::mpsc::channel::<()>();
        let holder = tokio::task::spawn_blocking(move || held.recv_timeout(OVERALL_BUDGET).is_ok());
        let mut asking = Box::pin(ask);
        assert!(
            poll_once(&mut asking).is_pending(),
            "{what}: asked on the worker itself"
        );
        release.send(()).expect("the holder stands");
        let answer = bounded(what, asking).await;
        assert!(bounded("the holder", holder).await.expect("no panic"));
        answer
    })
}
