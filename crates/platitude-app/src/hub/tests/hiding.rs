//! What a repository keeps off its graph, through the hub (`hub::hiding`):
//! a press, and what its sessions make of the rules on their own, kept in the
//! window's state by the repository — and the press told to its lists.
use super::super::testkit::{installed_tab, open_installed_tab};
use super::super::*;
use platitude_core::hiding::{BRANCHES, Hiding};

/// A tab open on a repository that hides nothing.
fn open_tab() -> i32 {
    let id = installed_tab();
    open_installed_tab(id);
    told(id);
    id
}

/// Whether each list of tab `id` is to read the rules again, the word taken
/// off its feed.
fn told(id: i32) -> Vec<bool> {
    Hub::with(|hub| {
        let feeds = &hub.tabs.get(&id).expect("the tab").feeds;
        let words = feeds.hiding.iter().map(|feed| !feed.drain().is_empty());
        words.collect()
    })
    .expect("the installed hub")
}

/// What the state has of the installed tab's repository, by its own worktree
/// — what the state file is keyed by.
fn kept() -> Arc<Hiding> {
    Hub::with(|hub| hub.state.hiding.of("repo")).expect("the installed hub")
}

/// The branches the section lists, by full key.
fn listed() -> Vec<String> {
    ["feature/a", "feature/b", "old"]
        .map(|name| format!("{BRANCHES}{name}"))
        .to_vec()
}

#[test]
fn a_press_is_kept_for_the_repository_and_told_to_every_list() {
    let id = open_tab();

    toggle_hiding(id, "refs/heads/feature/", &listed());
    assert!(hiding_of(id).hides("refs/heads/feature/topic"));
    assert_eq!(kept(), hiding_of(id));
    assert_eq!(told(id), [true; 5]);

    // Pressed again, nothing is hidden and the repository has no entry
    // left to write.
    toggle_hiding(id, "refs/heads/feature/", &listed());
    assert!(hiding_of(id).is_empty() && kept().is_empty());
    assert_eq!(told(id), [true; 5]);
}

/// A tab opens by the rules the state has for its repository, which its
/// session turns. The word of a press its lists had not heard goes with what
/// else the session before had queued for them: they read the rules again.
#[test]
fn a_tab_opens_by_the_rules_kept_for_its_repository() {
    let id = installed_tab();
    let rules = Arc::new(Hiding::from_keys(["refs/tags/"]));
    Hub::with(|hub| hub.state.hiding.set("repo", Arc::clone(&rules)));
    assert_eq!(hiding_of(id), rules, "with no session yet");

    open_installed_tab(id);
    assert_eq!(told(id), [true; 5]);
    toggle_hiding(id, "refs/tags/", &[]);
    assert!(hiding_of(id).is_empty() && kept().is_empty());
}

/// One branch of a hidden folder shown again ends the folder as a whole:
/// the branch beside it stays hidden by its own name, and one that arrives
/// is drawn.
#[test]
fn one_shown_again_ends_the_folder_it_was_hidden_with() {
    let id = open_tab();
    toggle_hiding(id, "refs/heads/feature/", &listed());
    toggle_hiding(id, "refs/heads/feature/b", &listed());
    assert_eq!(*kept(), Hiding::from_keys(["refs/heads/feature/a"]));
}

/// A session a tab has left moves the rules as the one standing does — git
/// may end a rename in it after that: with the tab stood in another worktree,
/// off the front and back, and closed and opened anew, its folder spelled
/// otherwise. The window's next report of the state has them; the lists are
/// told nothing, and read them with the rows they are on.
#[test]
fn a_session_left_behind_still_moves_the_rules() {
    let id = open_tab();
    let left = session_of(id);
    Hub::with(|hub| hub.restand_tab(id, PathBuf::from("beside")));
    told(id);
    move_to(&left, "refs/heads/one");
    Hub::with(Hub::flush_state);
    assert_eq!(*kept(), Hiding::from_keys(["refs/heads/one"]));
    assert_eq!(told(id), [false; 5]);

    let left = session_of(id);
    Hub::with(|hub| hub.release_tab(id));
    move_to(&left, "refs/heads/two");
    open_installed_tab(id);
    let two = Hiding::from_keys(["refs/heads/one", "refs/heads/two"]);
    assert_eq!(*hiding_of(id), two);

    let left = session_of(id);
    Hub::with(|hub| hub.close_tab(id));
    let anew = Hub::with(|hub| hub.reserve_tab("repo/".into(), "repo/".into()));
    let anew = anew.flatten().expect("a tab");
    assert_eq!(*hiding_of(anew), two);
    move_to(&left, BRANCHES);
    assert_eq!(*hiding_of(anew), Hiding::from_keys([BRANCHES]));
    Hub::with(Hub::flush_state);
    assert_eq!(kept(), hiding_of(anew));
}

/// The window closed writes out what every book has come to, that of a tab
/// closed before it too, ahead of the writes it waits for — and again behind
/// them, a rename among them having moved one.
#[test]
fn the_rules_are_written_out_as_the_window_closes() {
    let dir = crate::temp::root().join(format!("pgg-hidden-kept-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    let written = {
        let dir = dir.clone();
        move || Store::at(&dir).load_state().hiding.of("repo")
    };
    let id = open_tab();
    let left = session_of(id);
    let ahead = Arc::new(std::sync::OnceLock::new());
    let idle = Hub::with(|hub| {
        hub.store = Store::at(&dir);
        hub.close_tab(id);
        let (session, written, ahead) = (left.clone(), written.clone(), ahead.clone());
        let renaming = async move {
            ahead.set(written()).expect("looked once");
            move_to(&session, "refs/tags/late");
        };
        // Run by the wait and nothing else, on a runtime with none of the
        // session's own tasks.
        let runtime = tokio::runtime::Builder::new_current_thread().build();
        let runtime = runtime.expect("a runtime");
        let write = runtime.spawn(renaming);
        let session = left.clone();
        hub.parked_writes.push(Parked { session, write });
        hub.runtime.replace(runtime)
    });
    move_to(&left, "refs/heads/new");
    Hub::shutdown();
    drop(idle);
    let behind = written();
    std::fs::remove_dir_all(&dir).expect("the directory gone");
    let new = Hiding::from_keys(["refs/heads/new"]);
    assert_eq!(ahead.get().map(|rules| &**rules), Some(&new));
    assert_eq!(
        *behind,
        Hiding::from_keys(["refs/heads/new", "refs/tags/late"])
    );
}

fn session_of(id: i32) -> Arc<RepoSession> {
    Hub::with(|hub| hub.session(id))
        .flatten()
        .expect("the tab's session")
}

/// `session` takes `key` into the rules with the hub not told, as it does
/// the new name of what git renamed.
fn move_to(session: &Arc<RepoSession>, key: &str) {
    session.toggle_hiding(key, []);
}
