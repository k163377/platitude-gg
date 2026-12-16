//! `state.toml`: what the last session left behind.

use std::collections::BTreeMap;
use std::sync::Arc;

use toml::{Table, Value};

use crate::hiding::Hiding;

use super::SCHEMA_VERSION;
use super::toml::{coord, flag, int_in, int_within, repo_key, sub_table, width_or_auto};

/// Where the window was left. Position is optional: "never saved" lets
/// the window manager place the window, "saved at 0,0" names the corner.
/// So is the size: never saved, the window takes a share of the screen it
/// opens on (`WindowShape.builtLength`) — a screen's size is the UI's to
/// know, so no size stands here for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowState {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub maximized: bool,
}

/// Which sidebar sections are expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sections {
    pub branches: bool,
    pub remotes: bool,
    pub worktree: bool,
    pub stashes: bool,
    pub tags: bool,
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            branches: true,
            remotes: true,
            worktree: true,
            stashes: true,
            tags: true,
        }
    }
}

/// One set for the whole application (pane widths, folds, sections, tree
/// or flat): per tab, the layout would jump on every tab switch, and the
/// jump would be kept across restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutState {
    pub sidebar_width: i32,
    pub sidebar_collapsed: bool,
    pub details_width: i32,
    /// Chip and lane columns inside the graph, or [`AUTO_WIDTH`] while
    /// nobody has moved that divider, so an untouched one goes on
    /// following the pane's default when that default changes.
    pub graph_labels_width: i32,
    pub graph_lanes_width: i32,
    /// How tall the log stands. Whether it is up is not kept: a session
    /// that left it up has no claim on the next one's screen.
    pub commands_height: i32,
    pub wip_tree: bool,
    pub details_tree: bool,
    /// Whether a diff is read side by side; one column by default. A way
    /// of reading, not a property of the file, so the machine's (実装計画.md
    /// §7「設定はマシン単位で持つ」).
    pub diff_split: bool,
    pub sections: Sections,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            sidebar_width: 260,
            sidebar_collapsed: false,
            details_width: 400,
            graph_labels_width: AUTO_WIDTH,
            graph_lanes_width: AUTO_WIDTH,
            commands_height: 280,
            wip_tree: true,
            details_tree: true,
            diff_split: false,
            sections: Sections::default(),
        }
    }
}

/// "No width was chosen here" — see [`LayoutState::graph_labels_width`].
pub const AUTO_WIDTH: i32 = -1;

/// So a tab list hand-edited into something enormous cannot make startup
/// crawl.
const MAX_TABS: usize = 64;

/// One tab as the last run left it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabRecord {
    /// The worktree the tab stood in — the folder opened again.
    pub path: String,
    /// The repository that worktree belongs to, which names the tab
    /// (`repo::Place::repo`). Written beside the path: for a linked worktree
    /// the strip cannot work it out without asking git, and a restored
    /// tab is not opened until it is looked at. The worktree's own path where
    /// the file does not say.
    pub repo: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabsState {
    pub tabs: Vec<TabRecord>,
    /// Index into `tabs`. Always in range once loaded.
    pub active: usize,
}

/// What each repository keeps off its graph (`crate::hiding`), by the
/// repository's own worktree as [`repo_key`] spells it — one set for every
/// worktree of it, since they share the refs. Kept here and not in the
/// repository: it is how this application draws, not a fact git holds
/// (CLAUDE.md 絶対制約). A repository with nothing hidden has no entry.
///
/// Shared, not copied: the window's state and the copy kept of the last
/// write hold the same sets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HidingState {
    by_repo: BTreeMap<String, Arc<Hiding>>,
}

impl HidingState {
    /// The rules of the repository at `repo`; none where it has none.
    pub fn of(&self, repo: &str) -> Arc<Hiding> {
        self.by_repo
            .get(&repo_key(repo))
            .map(Arc::clone)
            .unwrap_or_default()
    }

    /// Records `rules` for `repo`, dropping its entry where nothing is left.
    pub fn set(&mut self, repo: &str, rules: Arc<Hiding>) {
        let key = repo_key(repo);
        if rules.is_empty() {
            self.by_repo.remove(&key);
        } else {
            self.by_repo.insert(key, rules);
        }
    }

    fn from_table(table: &Table) -> Self {
        let ruled = table.iter().filter_map(|(repo, keys)| {
            let rules = Hiding::from_keys(keys.as_array()?.iter().filter_map(Value::as_str));
            let repo = repo_key(repo);
            (!rules.is_empty() && !repo.is_empty()).then(|| (repo, Arc::new(rules)))
        });
        Self {
            by_repo: ruled.collect(),
        }
    }

    fn to_table(&self) -> Table {
        let keys = |rules: &Hiding| rules.keys().map(|key| Value::String(key.into())).collect();
        self.by_repo
            .iter()
            .map(|(repo, rules)| (repo.clone(), Value::Array(keys(rules))))
            .collect()
    }
}

/// `state.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub window: WindowState,
    pub layout: LayoutState,
    pub tabs: TabsState,
    pub hiding: HidingState,
}

impl State {
    pub(super) fn from_table(table: &Table) -> Self {
        let mut state = Self::default();

        if let Some(w) = sub_table(table, "window") {
            let d = WindowState::default();
            state.window = WindowState {
                x: coord(w, "x"),
                y: coord(w, "y"),
                width: int_within(w, "width", 320..=32_000),
                height: int_within(w, "height", 240..=32_000),
                maximized: flag(w, "maximized", d.maximized),
            };
        }

        if let Some(l) = sub_table(table, "layout") {
            let d = LayoutState::default();
            state.layout = LayoutState {
                sidebar_width: int_in(l, "sidebar_width", 180..=4_000, d.sidebar_width),
                sidebar_collapsed: flag(l, "sidebar_collapsed", d.sidebar_collapsed),
                // The right pane's floor is the app's, answered by its headings in the window's face
                // (`PageLayout.rightFloorWidth`; 220 on Windows); the pane holds a saved width to it, so the
                // range only drops what no floor could be.
                details_width: int_in(l, "details_width", 160..=4_000, d.details_width),
                graph_labels_width: width_or_auto(l, "graph_labels_width"),
                graph_lanes_width: width_or_auto(l, "graph_lanes_width"),
                commands_height: int_in(l, "commands_height", 120..=4_000, d.commands_height),
                wip_tree: flag(l, "wip_tree", d.wip_tree),
                details_tree: flag(l, "details_tree", d.details_tree),
                diff_split: flag(l, "diff_split", d.diff_split),
                sections: match sub_table(l, "sections") {
                    Some(s) => Sections {
                        branches: flag(s, "branches", d.sections.branches),
                        remotes: flag(s, "remotes", d.sections.remotes),
                        worktree: flag(s, "worktree", d.sections.worktree),
                        stashes: flag(s, "stashes", d.sections.stashes),
                        tags: flag(s, "tags", d.sections.tags),
                    },
                    None => d.sections,
                },
            };
        }

        if let Some(t) = sub_table(table, "tabs") {
            let strings = |key: &str| -> Vec<String> {
                t.get(key)
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(repo_key)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            // Paired by position before the empty ones are dropped: a
            // blank would otherwise shift every repository one tab along.
            let repos = strings("repos");
            let tabs: Vec<TabRecord> = strings("paths")
                .into_iter()
                .enumerate()
                .filter(|(_, path)| !path.is_empty())
                .map(|(at, path)| {
                    let repo = repos.get(at).filter(|r| !r.is_empty()).unwrap_or(&path);
                    TabRecord {
                        repo: repo.clone(),
                        path,
                    }
                })
                .take(MAX_TABS)
                .collect();
            let active = t
                .get("active")
                .and_then(Value::as_integer)
                .and_then(|v| usize::try_from(v).ok())
                .filter(|v| *v < tabs.len())
                .unwrap_or(0);
            state.tabs = TabsState { tabs, active };
        }

        if let Some(hiding) = sub_table(table, "hiding") {
            state.hiding = HidingState::from_table(hiding);
        }

        state
    }

    pub(super) fn to_table(&self) -> Table {
        let mut root = Table::new();
        root.insert("version".into(), Value::Integer(SCHEMA_VERSION));

        let mut window = Table::new();
        if let Some(x) = self.window.x {
            window.insert("x".into(), Value::Integer(x.into()));
        }
        if let Some(y) = self.window.y {
            window.insert("y".into(), Value::Integer(y.into()));
        }
        if let Some(width) = self.window.width {
            window.insert("width".into(), Value::Integer(width.into()));
        }
        if let Some(height) = self.window.height {
            window.insert("height".into(), Value::Integer(height.into()));
        }
        window.insert("maximized".into(), Value::Boolean(self.window.maximized));
        root.insert("window".into(), Value::Table(window));

        let l = &self.layout;
        let mut layout = Table::new();
        layout.insert(
            "sidebar_width".into(),
            Value::Integer(l.sidebar_width.into()),
        );
        layout.insert(
            "sidebar_collapsed".into(),
            Value::Boolean(l.sidebar_collapsed),
        );
        layout.insert(
            "details_width".into(),
            Value::Integer(l.details_width.into()),
        );
        layout.insert(
            "graph_labels_width".into(),
            Value::Integer(l.graph_labels_width.into()),
        );
        layout.insert(
            "graph_lanes_width".into(),
            Value::Integer(l.graph_lanes_width.into()),
        );
        layout.insert(
            "commands_height".into(),
            Value::Integer(l.commands_height.into()),
        );
        layout.insert("wip_tree".into(), Value::Boolean(l.wip_tree));
        layout.insert("details_tree".into(), Value::Boolean(l.details_tree));
        layout.insert("diff_split".into(), Value::Boolean(l.diff_split));
        let mut sections = Table::new();
        sections.insert("branches".into(), Value::Boolean(l.sections.branches));
        sections.insert("remotes".into(), Value::Boolean(l.sections.remotes));
        sections.insert("worktree".into(), Value::Boolean(l.sections.worktree));
        sections.insert("stashes".into(), Value::Boolean(l.sections.stashes));
        sections.insert("tags".into(), Value::Boolean(l.sections.tags));
        layout.insert("sections".into(), Value::Table(sections));
        root.insert("layout".into(), Value::Table(layout));

        let mut tabs = Table::new();
        let kept: Vec<&TabRecord> = self
            .tabs
            .tabs
            .iter()
            .filter(|tab| !tab.path.is_empty())
            .take(MAX_TABS)
            .collect();
        let written = |of: fn(&TabRecord) -> &String| -> Vec<Value> {
            kept.iter()
                .map(|tab| Value::String(repo_key(of(tab))))
                .collect()
        };
        let active = i64::try_from(self.tabs.active.min(kept.len().saturating_sub(1))).unwrap_or(0);
        tabs.insert("active".into(), Value::Integer(active));
        tabs.insert("paths".into(), Value::Array(written(|tab| &tab.path)));
        tabs.insert("repos".into(), Value::Array(written(|tab| &tab.repo)));
        root.insert("tabs".into(), Value::Table(tabs));

        if !self.hiding.by_repo.is_empty() {
            root.insert("hiding".into(), Value::Table(self.hiding.to_table()));
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::STATE_FILE;
    use crate::settings::testkit::dir_store;
    #[test]
    fn one_bad_value_costs_only_that_key() {
        let dir = crate::temp::dir();
        std::fs::write(
            dir.path().join(STATE_FILE),
            r#"
version = 1
[window]
width = "wide"
height = 1000
[layout]
sidebar_width = 0
details_width = 640
colour = "midnight"
"#,
        )
        .expect("write");

        let state = dir_store(dir.path()).load_state();
        let d = State::default();
        assert_eq!(state.window.width, None, "a wrong type is no size");
        assert_eq!(state.window.height, Some(1000), "the good key survives");
        assert_eq!(
            state.layout.sidebar_width, d.layout.sidebar_width,
            "an unusable width falls back like a wrong type"
        );
        assert_eq!(state.layout.details_width, 640);
    }

    /// A window never saved has no size to write, and none comes back: the
    /// UI takes a share of the screen instead.
    #[test]
    fn an_unsaved_window_has_no_size() {
        let dir = crate::temp::dir();
        let store = dir_store(dir.path());
        store.save_state(&State::default()).expect("save");
        let text = std::fs::read_to_string(dir.path().join(STATE_FILE)).expect("read");
        assert!(!text.contains("\nwidth = "), "{text}");
        assert!(!text.contains("\nheight = "), "{text}");
        let back = store.load_state().window;
        assert_eq!((back.width, back.height), (None, None));
    }

    /// A right pane dragged to its floor stands there again after a restart.
    #[test]
    fn a_right_pane_at_its_floor_survives_a_restart() {
        let dir = crate::temp::dir();
        let store = dir_store(dir.path());
        let mut state = State::default();
        state.layout.details_width = 220;
        store.save_state(&state).expect("save");
        assert_eq!(store.load_state().layout.details_width, 220);
    }

    /// [`AUTO_WIDTH`] has to survive the same range check that throws out
    /// a stored 3.
    #[test]
    fn an_untouched_graph_divider_is_not_a_width() {
        let dir = crate::temp::dir();
        std::fs::write(
            dir.path().join(STATE_FILE),
            r#"
version = 1
[layout]
graph_labels_width = -1
graph_lanes_width = 3
"#,
        )
        .expect("write");

        let state = dir_store(dir.path()).load_state();
        assert_eq!(
            state.layout.graph_labels_width, AUTO_WIDTH,
            "-1 is a value, not a bad one"
        );
        assert_eq!(
            state.layout.graph_lanes_width, AUTO_WIDTH,
            "a column too narrow to hold a lane falls back like a wrong type"
        );

        let mut moved = state;
        moved.layout.graph_labels_width = 190;
        moved.layout.graph_lanes_width = 300;
        let store = dir_store(dir.path());
        store.save_state(&moved).expect("save");
        let back = store.load_state().layout;
        assert_eq!(
            (back.graph_labels_width, back.graph_lanes_width),
            (190, 300)
        );
    }

    #[test]
    fn active_tab_outside_the_list_falls_back() {
        let dir = crate::temp::dir();
        std::fs::write(
            dir.path().join(STATE_FILE),
            "[tabs]\nactive = 9\npaths = ['C:/a', '', 'C:/b']\n",
        )
        .expect("write");
        let tabs = dir_store(dir.path()).load_state().tabs;
        assert_eq!(
            paths_of(&tabs),
            vec!["C:/a".to_string(), "C:/b".to_string()]
        );
        assert_eq!(tabs.active, 0);
    }

    /// The two lists are read by position, so a blank in the paths takes
    /// its repository with it.
    #[test]
    fn a_tab_keeps_the_repository_its_worktree_hangs_off() {
        let dir = crate::temp::dir();
        std::fs::write(
            dir.path().join(STATE_FILE),
            "[tabs]\nactive = 0\npaths = ['C:/a/worktree', '', 'C:/b']\nrepos = ['C:/a', 'C:/gone', 'C:/b']\n",
        )
        .expect("write");
        let tabs = dir_store(dir.path()).load_state().tabs;
        assert_eq!(
            paths_of(&tabs),
            vec!["C:/a/worktree".to_string(), "C:/b".to_string()]
        );
        assert_eq!(
            tabs.tabs.iter().map(|t| t.repo.clone()).collect::<Vec<_>>(),
            vec!["C:/a".to_string(), "C:/b".to_string()]
        );
    }

    #[test]
    fn a_file_with_no_repositories_names_each_tab_after_its_own_worktree() {
        let dir = crate::temp::dir();
        std::fs::write(
            dir.path().join(STATE_FILE),
            "[tabs]\nactive = 0\npaths = ['C:/a', 'C:/b']\n",
        )
        .expect("write");
        let tabs = dir_store(dir.path()).load_state().tabs;
        assert!(tabs.tabs.iter().all(|tab| tab.repo == tab.path));
    }

    /// A repository's rules come back under the spelling every worktree of
    /// it is keyed by, and a key no ref could have is left behind.
    #[test]
    fn a_repositorys_hidden_refs_survive_a_restart() {
        let dir = crate::temp::dir();
        std::fs::write(
            dir.path().join(STATE_FILE),
            r#"
[hiding]
"C:\\a\\" = ["refs/remotes/origin/dependabot/", "refs/heads/*"]
"C:/b" = []
"#,
        )
        .expect("write");
        let store = dir_store(dir.path());
        let state = store.load_state();
        let rules = state.hiding.of("C:/a");
        assert_eq!(
            rules.keys().collect::<Vec<_>>(),
            vec!["refs/remotes/origin/dependabot/"]
        );
        assert!(
            state.hiding.of("C:/b").is_empty(),
            "nothing hidden is no entry"
        );

        store.save_state(&state).expect("save");
        assert_eq!(store.load_state().hiding, state.hiding);
        let mut cleared = state;
        cleared.hiding.set("C:/a", Arc::new(Hiding::default()));
        store.save_state(&cleared).expect("save");
        let text = std::fs::read_to_string(dir.path().join(STATE_FILE)).expect("read");
        assert!(!text.contains("hiding"), "{text}");
    }

    fn paths_of(tabs: &TabsState) -> Vec<String> {
        tabs.tabs.iter().map(|tab| tab.path.clone()).collect()
    }
}
