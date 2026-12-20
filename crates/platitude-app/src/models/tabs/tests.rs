//! Tests of how the strip says which tab is in front, through the acts that
//! move it (`TabsModel::carry` / `close` / `set_current_index`): read off
//! the tab, so carrying and closing rows renumbers nothing it holds.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Ask, AskedFrom, Folder, Landing, TabItem, TabsModel};
use crate::hub::{Draft, Hub, OpenMsg, from_session, testkit};

/// A strip of the tabs `ids`, in that order, with `front` in front.
fn strip(ids: &[i32], front: Option<i32>) -> TabsModel {
    let mut model = TabsModel::default();
    for &id in ids {
        let path = Folder::at(&format!("C:/repo{id}"));
        model.items.push(TabItem::standing(
            id,
            format!("repo{id}"),
            path.clone(),
            path,
        ));
    }
    model.current_tab = front;
    model.settle_current();
    model
}

/// The strip's tabs, in order.
fn ids(model: &TabsModel) -> Vec<i32> {
    model.items.iter().map(|tab| tab.tab_id).collect()
}

/// Each row's own answer to "am I in front?".
fn flags(model: &TabsModel) -> Vec<bool> {
    model.items.iter().map(|tab| tab.current).collect()
}

#[test]
fn only_the_row_holding_the_tab_in_front_says_it_is() {
    let model = strip(&[1, 2, 3], Some(2));
    assert_eq!(model.current_index, 1);
    assert_eq!(flags(&model), [false, true, false]);
    assert_eq!(model.current_repo_name, "repo2");
}

#[test]
fn a_strip_with_no_tab_in_front_has_no_row_saying_it_is() {
    let model = strip(&[1, 2], None);
    assert_eq!(model.current_index, -1);
    assert_eq!(flags(&model), [false, false]);
    assert_eq!(model.current_repo_name, "");
}

#[test]
fn the_tab_carried_stays_in_front_where_it_was_put_down() {
    let mut model = strip(&[1, 2, 3, 4], Some(2));
    model.carry(1, 3);
    assert_eq!(ids(&model), [1, 3, 4, 2]);
    assert_eq!(model.current_index, 3);
    assert_eq!(flags(&model), [false, false, false, true]);
}

#[test]
fn a_tab_carried_past_the_one_in_front_moves_its_row_and_not_the_front() {
    let mut model = strip(&[1, 2, 3, 4], Some(2));
    // Rightwards past it: its row shifts left.
    model.carry(0, 3);
    assert_eq!(ids(&model), [2, 3, 4, 1]);
    assert_eq!(model.current_index, 0);
    assert_eq!(flags(&model), [true, false, false, false]);
    // Leftwards past it: its row shifts right.
    model.carry(3, 0);
    assert_eq!(ids(&model), [1, 2, 3, 4]);
    assert_eq!(model.current_index, 1);
    assert_eq!(flags(&model), [false, true, false, false]);
}

#[test]
fn a_tab_closed_to_the_left_leaves_the_one_in_front_in_front() {
    let mut model = strip(&[1, 2, 3], Some(3));
    model.close(1);
    assert_eq!(model.current_tab, Some(3));
    assert_eq!(model.current_index, 1);
    assert_eq!(flags(&model), [false, true]);
}

#[test]
fn a_tab_closed_to_the_right_leaves_the_one_in_front_where_it_is() {
    let mut model = strip(&[1, 2, 3], Some(1));
    model.close(3);
    assert_eq!(model.current_tab, Some(1));
    assert_eq!(model.current_index, 0);
    assert_eq!(flags(&model), [true, false]);
}

#[test]
fn the_front_closed_hands_the_front_to_its_right_neighbour() {
    let mut model = strip(&[1, 2, 3], Some(2));
    model.close(2);
    assert_eq!(model.current_tab, Some(3));
    assert_eq!(model.current_index, 1);
    assert_eq!(flags(&model), [false, true]);
}

#[test]
fn the_last_tab_closed_in_front_hands_the_front_to_the_new_last() {
    let mut model = strip(&[1, 2, 3], Some(3));
    model.close(3);
    assert_eq!(model.current_tab, Some(2));
    assert_eq!(model.current_index, 1);
    assert_eq!(flags(&model), [false, true]);
}

#[test]
fn the_only_tab_closed_leaves_none_in_front() {
    let mut model = strip(&[1], Some(1));
    model.close(1);
    assert_eq!(model.current_tab, None);
    assert_eq!(model.current_index, -1);
    assert_eq!(model.current_repo_name, "");
}

#[test]
fn a_row_put_in_front_brings_its_tab_and_none_takes_it_away() {
    let mut model = strip(&[1, 2, 3], Some(1));
    model.set_current_index(2);
    assert_eq!(model.current_tab, Some(3));
    assert_eq!(flags(&model), [false, false, true]);
    model.set_current_index(-1);
    assert_eq!(model.current_tab, None);
    assert_eq!(model.current_index, -1);
    assert_eq!(flags(&model), [false, false, false]);
}

/// Another git in force: the tab in front is opened again where it stands —
/// on a session of its own, the words typed there kept — and a tab off the
/// front, which holds none, is left to open on it as it comes forward.
#[test]
fn reopening_gives_the_tab_in_front_a_session_of_its_own_where_it_stands() {
    let front = testkit::installed_tab();
    testkit::open_installed_tab(front);
    let off = Hub::with(|hub| hub.reserve_tab(PathBuf::from("off"), PathBuf::from("off")))
        .flatten()
        .expect("a tab");
    let mut model = TabsModel::default();
    for (id, path) in [(off, "off"), (front, "repo")] {
        model.items.push(TabItem::standing(
            id,
            path.into(),
            Folder::at(path),
            Folder::at(path),
        ));
    }
    model.current_tab = Some(front);
    model.settle_current();
    let typed = Draft {
        subject: "half a message".into(),
        ..Draft::default()
    };
    Hub::with(|hub| hub.hold_draft(front, typed.clone(), None));
    let session = |tab| from_session(tab, Arc::clone);
    let before = session(front).expect("a session");

    model.reopen();

    let after = session(front).expect("a session");
    assert!(!Arc::ptr_eq(&before, &after), "opened again");
    assert!(session(off).is_none(), "nobody is reading it");
    assert_eq!(Hub::with(|hub| hub.draft(front)), Some(typed));
    assert_eq!(model.current_tab, Some(front));
}

/// No tab, no session to open again.
#[test]
fn reopening_a_window_with_no_tab_does_nothing() {
    let mut model = strip(&[], None);
    model.reopen();
    assert_eq!(model.current_tab, None);
}

/// A strip of one tab, its session held by the hub, opened as the repository
/// `repo` standing in `worktree`.
fn strip_of_one(repo: &str, worktree: &str) -> (i32, TabsModel) {
    let front = testkit::installed_tab();
    let mut model = TabsModel::default();
    model.items.push(TabItem::standing(
        front,
        super::title_of(repo),
        Folder::at(repo),
        Folder::at(worktree),
    ));
    model.current_tab = Some(front);
    model.settle_current();
    (front, model)
}

/// The page of the tab `tab` lists the worktrees of the repository `repo`.
fn lists_worktrees_of_repo(tab: i32) {
    let listing = b"worktree repo\0detached\0\0worktree repo/beside\0detached\0\0";
    let entries = platitude_core::worktrees::parse_worktrees(listing).expect("a listing");
    crate::hub::worktrees_drawn(tab, &entries);
}

/// [`strip_of_one`]: the repository `repo`, standing in its linked worktree
/// `repo/stood`, its worktrees listed.
fn standing_in_a_worktree() -> (i32, TabsModel) {
    let (front, model) = strip_of_one("repo", "repo/stood");
    lists_worktrees_of_repo(front);
    (front, model)
}

/// Where the strip's tabs stand, in order.
fn worktrees(model: &TabsModel) -> Vec<&str> {
    model
        .items
        .iter()
        .map(|tab| tab.worktree_path.as_str())
        .collect()
}

/// The strip a start puts back from a state file naming the tabs `saved` —
/// the worktree each stood in, and its repository —, the one at `active` in
/// front.
fn restored<const N: usize>(saved: [(&str, &str); N], active: usize) -> TabsModel {
    use platitude_core::settings::{TabRecord, TabsState};

    testkit::installed_tab();
    let record = |(path, repo): (&str, &str)| TabRecord {
        path: path.into(),
        repo: repo.into(),
    };
    Hub::with(|hub| {
        hub.set_tabs_state(TabsState {
            tabs: saved.map(record).into_iter().collect(),
            active,
        });
    });
    let mut model = TabsModel::default();
    model.restore_tabs();
    model
}

/// A state file a person has written may hold the platform's own spelling:
/// the tab it brings back keeps `/` in both its paths, the hover's and the
/// one the strip names it by (デザイン規約 §パスの区切り). Windows only:
/// elsewhere a backslash is a letter of the name.
#[test]
#[cfg(windows)]
fn a_restored_tab_is_spelled_for_the_screen() {
    let repo = env!("CARGO_MANIFEST_DIR");
    let path = format!(r"{repo}\src");
    assert!(repo.contains('\\'), "a native spelling: {repo}");

    let model = restored([(&path, repo)], 0);

    let [tab] = model.items.as_slice() else {
        panic!("one tab: {:?}", worktrees(&model));
    };
    let shown = repo.replace('\\', "/");
    assert_eq!(tab.repo_path, shown);
    assert_eq!(tab.worktree_path, format!("{shown}/src"));
    assert_eq!(model.current_tab, Some(tab.tab_id));
}

/// A saved tab whose worktree is gone stands in the repository's own, and one
/// whose repository is gone too is left out. The tab in front stays the one it
/// was, a row further up: another stands after it, in the row it was saved at.
#[test]
fn a_restored_tab_falls_back_to_its_repository_and_goes_with_it() {
    let repo = crate::urlpath::shown_path(env!("CARGO_MANIFEST_DIR"));
    let other = format!("{repo}/src");
    let [gone, linked] = ["repo", "linked"].map(|leaf| format!("{repo}/no-such-folder/{leaf}"));

    let model = restored([(&linked, &gone), (&linked, &repo), (&other, &other)], 1);

    assert_eq!(worktrees(&model), [&repo, &other]);
    assert_eq!(model.items[0].worktree_name, "");
    assert_eq!(flags(&model), [true, false]);
}

/// A tab put back in the repository's own worktree since the folder it stood
/// in is gone: that one is refused to it, which is all that marks the row of
/// a locked worktree — git's listing does not look for its folder
/// (`hub::Refusals::listed`). One put back where it stood was refused
/// nothing.
#[test]
fn the_worktree_a_restored_tab_fell_back_from_is_refused_to_it() {
    let repo = crate::urlpath::shown_path(env!("CARGO_MANIFEST_DIR"));
    let gone = format!("{repo}/no-such-folder/linked");
    let there = format!("{repo}/src");
    let why = |worktree: &str| {
        let model = restored([(worktree, &repo)], 0);
        crate::hub::refusals_of(model.items[0].tab_id).why(worktree)
    };

    assert_eq!(why(&gone), Some(crate::hub::FOLDER_GONE));
    assert_eq!(why(&there), None);
}

/// A repository saved twice comes back as the first of its two. The tab in
/// front stays the one it was: that first one where the second was in front,
/// and one saved after them a row further up, another standing where it was.
#[test]
fn a_repository_saved_twice_is_restored_once() {
    let repo = crate::urlpath::shown_path(env!("CARGO_MANIFEST_DIR"));
    let [linked, other, last] = ["src", "tests", "src/ui"].map(|at| format!("{repo}/{at}"));
    for (active, front) in [(1, 0), (2, 1)] {
        let saved = [
            (repo.as_str(), repo.as_str()),
            (&linked, &repo),
            (&other, &other),
            (&last, &last),
        ];

        let model = restored(saved, active);

        assert_eq!(worktrees(&model), [&repo, &other, &last]);
        assert_eq!(model.current_index, front, "saved in front: {active}");
    }
}

fn refused(path: &str) -> OpenMsg {
    OpenMsg::Refused {
        path: path.into(),
        near: String::new(),
        kind: "plain",
        message: String::new(),
        worktree_why: "gone",
    }
}

fn placed(worktree: &str, repo: &str) -> OpenMsg {
    OpenMsg::Placed {
        place: platitude_core::repo::Place {
            info: platitude_core::repo::RepoInfo {
                workdir: worktree.into(),
                git_dir: repo.into(),
                config_path: repo.into(),
                shallow_path: repo.into(),
                object_format: platitude_core::repo::ObjectFormat::Sha1,
                ref_store: platitude_core::repo::RefStore::Files,
            },
            repo: Some(repo.into()),
        },
    }
}

/// A press on the page of the tab [`standing_in_a_worktree`] puts in front.
fn pressed_on(front: i32) -> AskedFrom {
    AskedFrom::Page {
        tab_id: front,
        repo: Some(Folder::at("repo")),
    }
}

/// A worktree the tab in front was sent to and git would not open: refused
/// on that tab, the repository's only one, which stays where it stands.
#[test]
fn a_worktree_that_will_not_open_moves_no_tab_and_adds_none() {
    let (front, mut model) = standing_in_a_worktree();
    model.land(
        &Ask {
            folder: Folder::at("repo/gone"),
            from: pressed_on(front),
        },
        refused("repo/gone"),
    );
    assert_eq!(ids(&model), [front]);
    assert_eq!(worktrees(&model), ["repo/stood"]);
    assert_eq!(model.current_tab, Some(front));
    assert_eq!(
        crate::hub::refusals_of(front).why("repo/gone"),
        Some("gone"),
        "kept for its WORKTREES row to say"
    );
}

/// A path no page asked for, which git would not open: a tab of its own says
/// so, on its failure screen.
#[test]
fn a_bare_path_that_will_not_open_gets_a_tab_to_say_so() {
    let (front, mut model) = standing_in_a_worktree();
    model.land(
        &Ask {
            folder: Folder::at("elsewhere"),
            from: AskedFrom::Path,
        },
        refused("elsewhere"),
    );
    assert_eq!(worktrees(&model), ["repo/stood", "elsewhere"]);
    assert_ne!(model.current_tab, Some(front));
}

/// A worktree's folder with its `.git` gone, under another worktree's: git
/// climbs out of it and answers with the one around it, which nobody asked
/// for.
#[test]
fn a_worktree_git_answers_for_with_the_one_around_it_moves_no_tab() {
    let (front, mut model) = standing_in_a_worktree();
    model.land(
        &Ask {
            folder: Folder::at("repo/inside"),
            from: pressed_on(front),
        },
        placed("repo", "repo"),
    );
    assert_eq!(ids(&model), [front]);
    assert_eq!(worktrees(&model), ["repo/stood"]);
}

/// A worktree's folder holding a repository of its own now: not the worktree
/// asked for, whatever else it opens as.
#[test]
fn a_worktree_turned_into_another_repository_moves_no_tab_and_adds_none() {
    let (front, mut model) = standing_in_a_worktree();
    model.land(
        &Ask {
            folder: Folder::at("repo/beside"),
            from: pressed_on(front),
        },
        placed("repo/beside", "repo/beside"),
    );
    assert_eq!(ids(&model), [front]);
    assert_eq!(worktrees(&model), ["repo/stood"]);
}

/// The worktree opened and git would not list whose it is: it is the
/// repository's whose page listed it, and the tab stands in it.
#[test]
fn a_worktree_git_would_not_place_is_the_repositorys_that_listed_it() {
    let (front, mut model) = standing_in_a_worktree();
    let OpenMsg::Placed { mut place } = placed("repo/beside", "repo") else {
        unreachable!("a placed folder");
    };
    place.repo = None;
    model.land(
        &Ask {
            folder: Folder::at("repo/beside"),
            from: pressed_on(front),
        },
        OpenMsg::Placed { place },
    );
    assert_eq!(ids(&model), [front]);
    assert_eq!(worktrees(&model), ["repo/beside"]);
}

/// Sends the tab `tab` to the worktree at `path` from its page, the slot
/// the page's presses call; answers the ask git is left to place, `None`
/// where the strip answered by itself.
fn pressed(model: &mut TabsModel, tab: i32, path: &str) -> Option<Ask> {
    // No Qt object stands behind the strip for the answers to wake.
    model.attached = true;
    model.open_worktree_path(tab, path.into());
    model.asking.pop_front()
}

/// A worktree's folder another repository stands in, that one open in a tab
/// of its own: the press is still about the worktree, and refused on the tab
/// that asked.
#[test]
fn a_worktree_turned_into_a_repository_open_beside_is_refused_where_it_was_pressed() {
    let (front, mut model) = standing_in_a_worktree();
    let beside = front + 1;
    model.items.push(TabItem::standing(
        beside,
        "beside".into(),
        Folder::at("repo/beside"),
        Folder::at("repo/beside"),
    ));

    let ask = pressed(&mut model, front, "repo/beside").expect("git is asked");
    model.land(&ask, placed("repo/beside", "repo/beside"));

    assert_eq!(model.current_tab, Some(front), "and the strip stays");
    assert_eq!(worktrees(&model), ["repo/stood", "repo/beside"]);
    assert_eq!(
        crate::hub::refusals_of(front).why("repo/beside"),
        Some(crate::hub::NOT_A_WORKTREE)
    );
}

/// The worktree the tab stands in: nothing is asked of git.
#[test]
fn a_press_on_the_worktree_stood_in_stays() {
    let (front, mut model) = standing_in_a_worktree();
    assert!(pressed(&mut model, front, "repo/stood").is_none());
    assert_eq!(model.current_tab, Some(front));
}

/// A tab opened where git would not say whose its worktree was, which stands
/// for itself: another worktree is no stranger for that. The tab goes there,
/// and is the repository's from then on — the one its list names, or the one
/// git answers with where no list has come.
#[test]
fn a_tab_whose_repository_was_never_said_learns_it_from_the_worktree_it_goes_to() {
    for listed in [true, false] {
        let (front, mut model) = strip_of_one("repo/topic", "repo/topic");
        if listed {
            lists_worktrees_of_repo(front);
        }

        let ask = pressed(&mut model, front, "repo/beside").expect("git is asked");
        model.land(&ask, placed("repo/beside", "repo"));

        assert_eq!(ids(&model), [front], "listed: {listed}");
        assert_eq!(worktrees(&model), ["repo/beside"]);
        assert_eq!(crate::hub::refusals_of(front).why("repo/beside"), None);
        let tab = &model.items[0];
        assert_eq!(
            [&tab.repo_path, &tab.title, &tab.worktree_name],
            ["repo", "repo", "beside"]
        );
        assert_eq!(
            Hub::with(|hub| hub.home_worktree(front)).flatten(),
            Some("repo".to_string()),
            "and where it is stood back to"
        );
    }
}

/// Makes `link` lead to `folder`: on Windows a junction, which takes no
/// privilege to make.
fn lead(link: &Path, folder: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(folder, link).expect("a link");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let made = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .args([link, folder])
            // No console of its own, as the product's git (`process::family`).
            .creation_flags(0x0800_0000)
            .output()
            .expect("cmd");
        assert!(made.status.success(), "{made:?}");
    }
}

/// Takes `link` away, what it leads to staying.
fn unlink(link: &Path) {
    #[cfg(unix)]
    std::fs::remove_file(link).expect("the link goes");
    #[cfg(windows)]
    std::fs::remove_dir(link).expect("the link goes");
}

/// Looking for a folder among the tabs asks the disk nothing of theirs
/// (`Folder::key`): this tab came in through a link gone since, and is found by
/// the folders the link led to.
#[test]
fn the_folders_of_the_tabs_are_not_asked_after_again() {
    let dir = crate::temp::root().join(format!("pgg-strip-tabs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let link = dir.join("link");
    for folder in ["there/repo", "there/linked"] {
        std::fs::create_dir_all(dir.join(folder)).expect("a folder");
    }
    lead(&link, &dir.join("there"));
    let at = |folder: PathBuf| Folder::at(&folder.to_string_lossy());
    let front = testkit::installed_tab();
    let mut model = TabsModel::default();
    model.items.push(TabItem::standing(
        front,
        "repo".into(),
        at(link.join("repo")),
        at(link.join("linked")),
    ));
    unlink(&link);

    let repo = at(dir.join("there/repo"));
    let linked = at(dir.join("there/linked"));
    let landings = [
        super::landing_for(&model.items, &linked, &repo),
        super::landing_for(&model.items, &repo, &repo),
    ];
    // No Qt object stands behind the strip for git's answer to wake.
    model.attached = true;
    model.ask(linked.path, AskedFrom::Path);
    let asked = model.asking.len();
    let _ = std::fs::remove_dir_all(&dir);

    assert_eq!(landings, [Landing::Show(0), Landing::Switch(0)]);
    assert_eq!(asked, 0, "the strip answers, git is not asked");
    assert_eq!(model.current_tab, Some(front));
}
