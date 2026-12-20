//! What a tab's session is opened on (`Tab::opens_at`), and what comes of it
//! where that is another repository's folder.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use platitude_core::{GitCommand, GitExecutor};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::super::testkit::bare;
use super::super::{Hub, NOT_A_WORKTREE, TabMsg, Wake};

/// A folder that is another repository's by now would open under the name of
/// the tab's own, so a session in a worktree other than the repository's own
/// is told whose it is.
#[test]
fn a_session_in_another_worktree_is_held_to_the_tabs_repository() {
    let mut hub = bare(1_200);
    let id = hub
        .reserve_tab(PathBuf::from("topic"), PathBuf::from("repo"))
        .expect("a tab");
    let at = hub.tabs[&id].opens_at();
    assert_eq!((at.path, at.home), ("topic".into(), Some("repo".into())));

    assert!(hub.restand_tab(id, PathBuf::from("repo")));
    let at = hub.tabs[&id].opens_at();
    assert_eq!((at.path, at.home), ("repo".into(), None), "its own");
}

/// git opens the other repository without a word: only the session told whose
/// worktree the folder was listed as ends it.
#[test]
fn a_tab_opens_no_other_repository_in_its_worktrees_folder() {
    let dir = crate::temp::root().join(format!("pgg-hub-opening-{}", std::process::id()));
    let mut hub = driven(1_250, &dir);
    let (repo, topic) = (dir.join("repo"), dir.join("topic"));
    for folder in [&repo, &topic] {
        init(&hub, folder);
    }
    let id = hub.reserve_tab(topic, repo).expect("a tab");
    let answer = opening(&mut hub, id);
    drop(hub);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(answer, Err(NOT_A_WORKTREE));
}

/// A hub on a runtime that runs what its tabs' sessions ask, with a git kept
/// off this machine's configuration.
fn driven(next_tab_id: i32, dir: &Path) -> Hub {
    let mut hub = bare(next_tab_id);
    hub.runtime = Some(
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("a runtime"),
    );
    hub.executor = GitExecutor::new(&hub.path_git).with_env([
        ("GIT_CONFIG_GLOBAL", dir.join("no-config").into_os_string()),
        ("GIT_CONFIG_NOSYSTEM", "1".into()),
        (
            "XDG_CONFIG_HOME",
            dir.join("no-config-home").into_os_string(),
        ),
    ]);
    hub
}

/// A repository of its own at `folder`.
fn init(hub: &Hub, folder: &Path) {
    std::fs::create_dir_all(folder).expect("the repository's folder");
    let runtime = hub.runtime.as_ref().expect("a runtime");
    runtime
        .block_on(hub.executor.run(
            GitCommand::new().cwd(folder).args(["init", "-q"]),
            &CancellationToken::new(),
        ))
        .expect("git init");
}

/// Opens tab `id` and waits for what its page is told of it: the folder it
/// opened on, or the word for the worktree that would not open.
fn opening(hub: &mut Hub, id: i32) -> Result<String, &'static str> {
    let feed = Arc::clone(&hub.tabs[&id].feeds.tab);
    let told = Arc::new(Notify::new());
    let teller = Arc::clone(&told);
    feed.attach(Wake::calling(move || teller.notify_one()));
    hub.ensure_open(id);
    let answer = async {
        loop {
            for message in feed.drain() {
                match message {
                    TabMsg::Opened { path, .. } => return Ok(path),
                    TabMsg::OpenFailed { worktree_why, .. } => return Err(worktree_why),
                    _ => {}
                }
            }
            told.notified().await;
        }
    };
    let runtime = hub.runtime.as_ref().expect("a runtime");
    runtime.block_on(async {
        // waits(ceiling): an opening that never answers is a named failure here
        tokio::time::timeout(std::time::Duration::from_secs(900), answer)
            .await
            .expect("the opening answered within the ceiling")
    })
}
