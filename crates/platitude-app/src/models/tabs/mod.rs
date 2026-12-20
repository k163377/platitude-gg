use std::collections::VecDeque;
use std::sync::Arc;

use qtbridge::{QListModel, QListModelBase, QModelItem, QObjectHolder, qobject};

use crate::encode::{Fields, Listed, Record, field};
use crate::hub::{Feed, Hub, NOT_A_WORKTREE, OpenMsg};
use crate::urlpath::file_url_to_path;

use super::{impl_move_notified, impl_notify_runs, push_run, qml_register, tab_name};

/// One tab of the strip as the settings list offers it: its shown name
/// and the path of the worktree git is run in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenRepo {
    pub name: String,
    pub path: String,
}

/// The strip, in its own order.
pub type OpenRepos = Listed<OpenRepo>;

impl Record for OpenRepo {
    fn to_map(&self) -> qtbridge::qtbridge_type_lib::QVariantMap {
        Fields::new()
            .put("name", &self.name)
            .put("path", &self.path)
            .done()
    }

    fn from_map(map: &qtbridge::qtbridge_type_lib::QVariantMap) -> Option<Self> {
        Some(Self {
            name: field(map, "name")?,
            path: field(map, "path")?,
        })
    }
}

mod folder;
mod leave;
mod qobject;
mod strip;
#[cfg(test)]
mod tests;

// The siblings reach these through `use super::*`.
use folder::Folder;
use leave::Leave;
use strip::{Landing, landing_for, title_of};

// ---------------------------------------------------------------------------
// TabsModel: open repositories (the tab strip)
// ---------------------------------------------------------------------------

#[derive(QModelItem, Default, Clone)]
pub struct TabItem {
    tab_id: i32,
    title: String,
    /// The repository's own worktree: what the tab is named after and
    /// what says whether two folders are one repository
    /// (`repo::Place::repo`). Not what git is run in — that is `worktree_path`.
    /// Where git would not say whose the worktree is as the tab was opened,
    /// that worktree stands for itself here, until the tab goes to another of
    /// its worktrees (`TabsModel::learn_repository`).
    repo_path: String,
    /// `repo_path`'s `Folder::key`, for the strip alone: a field here is a
    /// role, and QML reads none of this one.
    repo_open_key: String,
    /// The worktree the tab stands in (`repo_path` or one of its
    /// linked worktrees): what the session opens, and what the hover shows
    /// (デザイン規約 §hover のツールチップ).
    worktree_path: String,
    /// `worktree_path`'s, as `repo_open_key` is `repo_path`'s.
    worktree_open_key: String,
    /// That worktree's folder name, empty in the repository's own — which
    /// says whether the strip draws anything after the name
    /// ([`worktree_name_of`]; デザイン規約 §タブの所作).
    worktree_name: String,
    /// Whether this is the tab in front (`TabsModel::current_tab`), settled
    /// with it (`settle_current`). Every reader asking "is this one in
    /// front?" reads its own row's flag: the flag rides with its row through
    /// a close or a carry, where a row number compared against
    /// `currentIndex` is renumbered before `currentIndex` catches up.
    current: bool,
}

impl TabItem {
    /// One row of the strip: the repository whose own worktree is
    /// `repo`, standing in `worktree`. The one door rows are made through, so
    /// no road that opens a tab can leave `worktree_name` out.
    fn standing(tab_id: i32, title: String, repo: Folder, worktree: Folder) -> Self {
        Self {
            tab_id,
            title,
            worktree_name: worktree_name_of(&repo, &worktree),
            repo_path: repo.path,
            repo_open_key: repo.key,
            worktree_path: worktree.path,
            worktree_open_key: worktree.key,
            current: false,
        }
    }

    /// The repository's own worktree, as it came in.
    fn repo(&self) -> Folder {
        Folder {
            path: self.repo_path.clone(),
            key: self.repo_open_key.clone(),
        }
    }

    /// The worktree the tab stands in, as it came in.
    fn worktree(&self) -> Folder {
        Folder {
            path: self.worktree_path.clone(),
            key: self.worktree_open_key.clone(),
        }
    }

    /// Names the repository this row's worktree is of
    /// (`TabsModel::learn_repository`).
    fn belong_to(&mut self, repo: Folder) {
        self.worktree_name = worktree_name_of(&repo, &self.worktree());
        self.repo_path = repo.path;
        self.repo_open_key = repo.key;
    }

    /// Stands this row in another worktree of the same repository
    /// (`TabsModel::switch_worktree`). The repository, title and id stay: the
    /// page is built on the id (`Hub::restand_tab`).
    fn stand_in(&mut self, worktree: Folder) {
        self.worktree_name = worktree_name_of(&self.repo(), &worktree);
        self.worktree_path = worktree.path;
        self.worktree_open_key = worktree.key;
    }
}

/// What the strip says after the name: the linked worktree's folder name,
/// empty for the repository's own worktree.
fn worktree_name_of(repo: &Folder, worktree: &Folder) -> String {
    if repo.same(worktree) {
        return String::new();
    }
    crate::urlpath::path_leaf(&worktree.path).to_string()
}

/// A folder somebody asked for, waiting on git to say where it opens
/// (`TabsModel::ask`).
struct Ask {
    /// The folder as handed over — what a refusal names, having no
    /// worktree to name instead.
    folder: Folder,
    from: AskedFrom,
}

/// The road an ask came by, which says where its refusal goes
/// (デザイン規約 §リポジトリを開く).
#[derive(Debug, Clone)]
enum AskedFrom {
    /// The folder picker: back to it, through the dialog.
    Picker,
    /// The page of tab `tab_id`, for a worktree of the repository it shows: a
    /// notice over that page, the strip staying as it stands. `repo` is that
    /// repository by git's listing (`Hub::listed_home`), `None` before one has
    /// come.
    Page { tab_id: i32, repo: Option<Folder> },
    /// A bare path — a clone just made, `_PGG_AUTO_OPEN`: a tab of its own,
    /// on its failure screen.
    Path,
}

pub struct TabsModel {
    items: Vec<TabItem>,
    /// Which tab is in front, by its id: the one fact the strip keeps
    /// about the front. A close or a carry moves rows, not tabs, so nothing
    /// here is renumbered by one; the row it sits in (`current_index`) and
    /// each row's flag (`TabItem::current`) are read off it
    /// (`settle_current`).
    current_tab: Option<i32>,
    /// The row `current_tab` sits in, for the readers that go by row: the
    /// page stack's `StackLayout` (which seat it shows), the settings
    /// chooser, the file's `active`, and whether any tab is in front at all
    /// (`WindowBody`); -1 while none is. Whatever asks "is this one in
    /// front?" reads its own row's flag instead.
    current_index: i32,
    /// The front tab's repository and worktree names (`TabItem::worktree_name`),
    /// for the operation panel. Settled with the row, so the panel does
    /// not wait on the page's own git answer.
    ///
    /// The repository by its own folder name, not the strip's title: that
    /// one grows a parent folder beside a namesake (`tab_name::names_for`),
    /// and the panel has none.
    current_repo_name: String,
    current_worktree_name: String,
    /// The strip as one list (`OpenRepo` per tab), for the settings
    /// screen's repository chooser: a list bound to a property cannot walk
    /// the model's rows, and a picked name has to lead back to a path.
    open_repos: OpenRepos,
    /// Answers about asked-for folders; attached on the first ask.
    asks: Arc<Feed<OpenMsg>>,
    attached: bool,
    /// Folders asked for and not yet answered, in ask order; git is asked
    /// about the front one only, because answers return in whatever order
    /// git finishes and tabs must land in the order asked.
    asking: VecDeque<Ask>,
    /// Whether anything in that queue is still waiting on git
    /// (`opening`).
    opening: bool,
    /// The road off the tab in front held for its writes (`leave`).
    held: Option<leave::Held>,
    /// A held road being taken: the roads it walks pass the gate.
    leaving_now: bool,
}

impl Default for TabsModel {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            current_tab: None,
            // No tab: a derived 0 would point at a tab that does not exist;
            // the UI reads < 0 as none open.
            current_index: -1,
            current_repo_name: String::new(),
            current_worktree_name: String::new(),
            open_repos: OpenRepos::default(),
            asks: Arc::new(Feed::default()),
            attached: false,
            asking: VecDeque::new(),
            opening: false,
            held: None,
            leaving_now: false,
        }
    }
}

impl QListModel for TabsModel {
    type Item = TabItem;

    fn len(&self) -> usize {
        self.items.len()
    }
    fn get(&self, index: usize) -> Option<&TabItem> {
        self.items.get(index)
    }
    fn remove_unnotified(&mut self, index: usize) -> TabItem {
        self.items.remove(index)
    }
    fn insert_unnotified(&mut self, index: usize, value: TabItem) {
        self.items.insert(index, value);
    }
    fn reset_unnotified(&mut self) {
        self.items.clear();
    }
    fn push_unnotified(&mut self, value: TabItem) {
        self.items.push(value);
    }
}

impl_move_notified!(TabsModel, items);
impl_notify_runs!(TabsModel);

qml_register!(TabsModel, "TabsModel", singleton = false);
