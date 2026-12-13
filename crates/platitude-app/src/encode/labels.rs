//! The ref chips on a graph row, as QML draws them: one record per name
//! the commit carries, and the words the rest of the app tells a chip's
//! kind by.

use platitude_core::session::{LabelKind, RefLabel};
use qtbridge::qtbridge_type_lib::QVariantMap;

use super::wire::{Fields, Listed, Record, field};

/// Branch names wearing the PR badge. Until PR data joins (Phase 4) only
/// the harness fills it (`harness::Knobs::fake_pr`); without the harness
/// it is empty.
pub(crate) fn pr_set() -> &'static std::collections::HashSet<String> {
    &crate::harness::knobs().fake_pr
}

/// One chip: what the frame says (the kind), what the name says (where
/// the ref is), and the marks around it. A record QML reads by field
/// name: a field added here goes into both halves of the `Record` impl
/// (`to_map` and `from_map`, which the round-trip test pins together),
/// the QML that reads it, and `chip()` in the QML tests' `chips.js`, which
/// spells every field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    pub kind: LabelKind,
    pub name: String,
    /// HEAD is on this branch (bold name, and the colour "here").
    pub is_head: bool,
    /// On a remote as well — the cloud badge.
    pub has_remote: bool,
    /// A PR is open for it — the badge's other face; the two never stack.
    pub has_pr: bool,
    /// This repository holds the ref: the whereabouts the chip writes in
    /// the name's colour (デザイン規約 §ref の種別). False for a remote
    /// branch, and for a tag only a remote has.
    pub here: bool,
    /// Another worktree has this branch checked out — the green
    /// frame, and why git refuses a `switch` onto it.
    pub held: bool,
    /// `git worktree lock` is on that worktree — the padlock beside the name.
    pub locked: bool,
    /// A `worktree` chip naming the repository's own worktree — the house
    /// beside the name instead of the tree (`RefLabel::main`).
    pub home: bool,
    /// Whose reading this is, when it is not this repository's: the
    /// remotes carrying a tag, comma-separated. Empty for everything else.
    pub remote: String,
}

/// The chips of one row in core's order (HEAD first, tags last); the
/// row's one card shows the first. A branch before a tag: the chip column
/// answers where the row can go, and only a branch is somewhere to go —
/// a tag on the same commit is a sheet behind it, read in the card.
/// Branches and tags share the one column: split, each name would get
/// half the width and neither would read.
pub type Chips = Listed<Chip>;

/// The word a chip's kind goes out under. A kind added here is a word to
/// add to `RefChip.kindKeyOf` and the menus.
pub fn kind_word(kind: LabelKind) -> &'static str {
    match kind {
        LabelKind::Head => "head",
        LabelKind::LocalBranch => "branch",
        LabelKind::RemoteBranch => "remote",
        LabelKind::Worktree => "worktree",
        LabelKind::Tag => "tag",
    }
}

pub fn kind_from_word(word: &str) -> Option<LabelKind> {
    match word {
        "head" => Some(LabelKind::Head),
        "branch" => Some(LabelKind::LocalBranch),
        "remote" => Some(LabelKind::RemoteBranch),
        "worktree" => Some(LabelKind::Worktree),
        "tag" => Some(LabelKind::Tag),
        _ => None,
    }
}

/// The kind a chip's word names *as a ref the menus can act on*: the
/// same word for a branch, a remote branch and a tag, and `""` for the
/// two markers (the detached HEAD, a worktree with no branch out),
/// which name no ref.
///
/// The double-click doors do not read this: each picks its own kinds
/// (`GraphRowDelegate.primaryChip`, `RefListPopup`'s `leadsNowhere`),
/// so the chip of a worktree with no branch (named by its folder) leads
/// into that worktree, on a new branch under that name, whatever this
/// answers. The `""` for `worktree` keeps that worktree's row in a chip's
/// stacked list from choosing its commit on a plain click
/// (`RefListPopup`'s `nameable`); its menu and its rename go by
/// `named_kind_word`.
pub fn ref_kind_word(word: &str) -> &'static str {
    match kind_from_word(word) {
        Some(LabelKind::LocalBranch) => "branch",
        Some(LabelKind::RemoteBranch) => "remote",
        Some(LabelKind::Tag) => "tag",
        Some(LabelKind::Head | LabelKind::Worktree) | None => "",
    }
}

/// The kind a chip's word aims a right-click menu and the rename gesture
/// at: [`ref_kind_word`], and `worktree` for a worktree with no branch out —
/// it has a menu (its WORKTREE card) and a folder to rename, though no ref
/// the switch gesture can move to. `""` for the detached HEAD.
pub fn named_kind_word(word: &str) -> &'static str {
    match kind_from_word(word) {
        Some(LabelKind::Worktree) => "worktree",
        _ => ref_kind_word(word),
    }
}

impl Chip {
    /// What this chip answers to on the row and on the card alike: kind
    /// and name, nothing of how it is drawn — a background pass that
    /// learns of a remote rewrites the chip, and would lose a gesture
    /// keyed on the whole (デザイン規約 §グラフ行のダブルクリック). The kind
    /// stays: a tag may share a branch's name.
    pub fn key(&self) -> String {
        chip_key(kind_word(self.kind), &self.name)
    }
}

/// The key a chip of that kind and name answers to ([`Chip::key`]), for
/// the callers that hold the two halves and no chip — the gone set.
pub fn chip_key(kind: &str, name: &str) -> String {
    format!("{kind}:{name}")
}

/// The kind a graph row's commit is keyed under where the row draws no
/// name ([`row_click_key`]): no chip's kind ([`kind_word`]).
const COMMIT_WORD: &str = "commit";

/// What a click on a graph row is a click on — the target a second click
/// is told by (`ReclickGesture`): the key of the chip the row draws first
/// (`chip_key`, "" for none), so the row and its chip's line in the card
/// are one target; else the row's commit, keyed as no chip can be — keyed
/// alike, every row with no name would take a quick click on another for
/// a double-click's second; "" for the row that names no commit (the
/// uncommitted row's `oid_hex`), the one row keyed so.
pub fn row_click_key(oid_hex: &str, chip_key: &str) -> String {
    if !chip_key.is_empty() {
        chip_key.to_owned()
    } else if !oid_hex.is_empty() {
        self::chip_key(COMMIT_WORD, oid_hex)
    } else {
        String::new()
    }
}

/// Labels → chips. `pr` names the branches wearing the PR badge
/// ([`pr_set`]); only a local branch wears it. Handed in, not read here:
/// the caller reads `pr_set()` once at its boundary, so encode's unit
/// tests never read the process environment. The nav models' readers
/// (`nav/field.rs`, `nav/drain.rs`) are that boundary and read it direct.
pub fn chips_of(labels: &[RefLabel], pr: &std::collections::HashSet<String>) -> Chips {
    Listed::new(
        labels
            .iter()
            .map(|l| Chip {
                kind: l.kind,
                name: l.text.to_string(),
                is_head: l.is_head,
                has_remote: l.has_remote,
                has_pr: matches!(l.kind, LabelKind::LocalBranch) && pr.contains(l.text.as_str()),
                here: l.here,
                held: l.held_elsewhere,
                locked: l.locked,
                home: l.main,
                remote: l.remote.clone(),
            })
            .collect(),
    )
}

/// What the gone set calls the mark a worktree going puts on the branch it
/// has out — the green frame and its padlock. Not a kind word: the mark is
/// no chip of its own.
const HELD_KEY: &str = "held";

/// The gone set: the keys of chips shown as gone while git is still
/// deleting their refs — one per kind at most, empty halves left out — and,
/// for a worktree going, its chip (`worktree`, by the folder's name) or the
/// mark it puts on the branch it has out (`held`, by the branch's).
///
/// Known gap: a chip knows its folder's name only, so another worktree on
/// no branch whose folder has the same name, on another commit, hides too
/// while the delete is out. The rows and core's holders go by path.
pub fn gone_keys<S: AsRef<str>>(
    branch: &[S],
    remote: &[S],
    tag: &[S],
    worktree: &[S],
    held: &[S],
) -> Vec<String> {
    [
        ("branch", branch),
        ("remote", remote),
        ("tag", tag),
        ("worktree", worktree),
        (HELD_KEY, held),
    ]
    .into_iter()
    .flat_map(|(kind, names)| names.iter().map(move |name| (kind, name.as_ref())))
    .filter(|(_, name)| !name.is_empty())
    .map(|(kind, name)| chip_key(kind, name))
    .collect()
}

/// The chips less the gone set (デザイン規約 §消す操作は先に画面から消す): a
/// branch whose worktree is going keeps its chip and loses that worktree's
/// mark.
pub fn chips_shown(chips: &Chips, gone: &[String]) -> Chips {
    if gone.is_empty() {
        return chips.clone();
    }
    Listed::new(
        chips
            .iter()
            .filter(|chip| !gone.contains(&chip.key()))
            .map(|chip| {
                if chip.held && gone.contains(&chip_key(HELD_KEY, &chip.name)) {
                    Chip {
                        held: false,
                        locked: false,
                        ..chip.clone()
                    }
                } else {
                    chip.clone()
                }
            })
            .collect(),
    )
}

impl Record for Chip {
    fn to_map(&self) -> QVariantMap {
        Fields::new()
            .put("kind", kind_word(self.kind))
            .put("name", &self.name)
            .put("isHead", &self.is_head)
            .put("hasRemote", &self.has_remote)
            .put("hasPr", &self.has_pr)
            .put("here", &self.here)
            .put("held", &self.held)
            .put("locked", &self.locked)
            .put("home", &self.home)
            .put("remote", &self.remote)
            .put("key", &self.key())
            .done()
    }

    fn from_map(map: &QVariantMap) -> Option<Self> {
        Some(Self {
            kind: kind_from_word(&field::<String>(map, "kind")?)?,
            name: field(map, "name")?,
            is_head: field(map, "isHead")?,
            has_remote: field(map, "hasRemote")?,
            has_pr: field(map, "hasPr")?,
            here: field(map, "here")?,
            held: field(map, "held")?,
            locked: field(map, "locked")?,
            home: field(map, "home")?,
            remote: field(map, "remote")?,
        })
    }
}

impl platitude_core::mem::Footprint for Chip {
    fn heap_bytes(&self) -> usize {
        self.name.heap_bytes() + self.remote.heap_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qtbridge::QVariantConvertible;

    fn label(text: &str, kind: LabelKind) -> RefLabel {
        RefLabel {
            text: text.into(),
            kind,
            has_remote: false,
            is_head: false,
            here: true,
            remote: String::new(),
            held_elsewhere: false,
            locked: false,
            main: false,
        }
    }

    fn chips_no_pr(labels: &[RefLabel]) -> Chips {
        chips_of(labels, &Default::default())
    }

    #[test]
    fn a_chip_carries_every_mark_the_label_had_and_round_trips() {
        let chips = chips_no_pr(&[
            RefLabel {
                has_remote: true,
                is_head: true,
                ..label("main", LabelKind::LocalBranch)
            },
            RefLabel {
                held_elsewhere: true,
                locked: true,
                ..label("feature/topic-a", LabelKind::LocalBranch)
            },
            RefLabel {
                has_remote: true,
                here: false,
                remote: "origin, fork".into(),
                ..label("v9.9", LabelKind::Tag)
            },
            RefLabel {
                locked: true,
                ..label("spike", LabelKind::Worktree)
            },
            label("HEAD", LabelKind::Head),
            RefLabel {
                main: true,
                ..label("repo", LabelKind::Worktree)
            },
        ]);
        assert_eq!(
            chips[0],
            Chip {
                kind: LabelKind::LocalBranch,
                name: "main".into(),
                is_head: true,
                has_remote: true,
                has_pr: false,
                here: true,
                held: false,
                locked: false,
                home: false,
                remote: String::new(),
            }
        );
        assert!(chips[1].held && chips[1].locked);
        assert!(!chips[2].here);
        assert_eq!(chips[2].remote, "origin, fork");
        // A branchless worktree's marker carries the padlock alone: it names
        // no branch, so `held` stays down (the kind puts the frame on it).
        assert!(chips[3].locked && !chips[3].held);
        // The repository's own worktree's marker wears the house; no other chip does.
        assert!(chips[5].home && !chips[3].home);
        assert_eq!(
            <Chips as QVariantConvertible>::try_from_qvariant(&chips.to_qvariant()),
            Some(chips)
        );
    }

    /// Spelled out whole: a word that moves is a test that fails.
    #[test]
    fn a_chip_goes_out_under_the_words_the_other_side_reads() {
        let chip = chips_no_pr(&[RefLabel {
            is_head: true,
            has_remote: true,
            ..label("main", LabelKind::LocalBranch)
        }]);
        let map = chip[0].to_map();
        assert_eq!(field::<String>(&map, "kind"), Some("branch".into()));
        assert_eq!(field::<String>(&map, "name"), Some("main".into()));
        assert_eq!(field::<bool>(&map, "isHead"), Some(true));
        assert_eq!(field::<bool>(&map, "hasRemote"), Some(true));
        assert_eq!(field::<bool>(&map, "hasPr"), Some(false));
        assert_eq!(field::<bool>(&map, "here"), Some(true));
        assert_eq!(field::<bool>(&map, "held"), Some(false));
        assert_eq!(field::<bool>(&map, "locked"), Some(false));
        assert_eq!(field::<String>(&map, "remote"), Some(String::new()));
        assert_eq!(field::<String>(&map, "key"), Some("branch:main".into()));
        for (kind, word) in [
            (LabelKind::Head, "head"),
            (LabelKind::LocalBranch, "branch"),
            (LabelKind::RemoteBranch, "remote"),
            (LabelKind::Worktree, "worktree"),
            (LabelKind::Tag, "tag"),
        ] {
            assert_eq!(kind_word(kind), word);
            assert_eq!(kind_from_word(word), Some(kind));
        }
        assert_eq!(kind_from_word(""), None);
    }

    /// The set is an argument, so this test is a fact about its inputs alone.
    #[test]
    fn the_pr_badge_answers_the_named_branches() {
        let labels = [
            label("topic", LabelKind::LocalBranch),
            label("topic", LabelKind::Tag),
        ];
        let pr = std::collections::HashSet::from(["topic".to_string()]);
        let chips = chips_of(&labels, &pr);
        assert!(chips[0].has_pr, "the branch wears the badge");
        assert!(!chips[1].has_pr, "the tag sharing its name does not");
    }

    #[test]
    fn a_ref_kind_is_the_word_the_menus_branch_on_and_a_marker_is_none() {
        assert_eq!(ref_kind_word("branch"), "branch");
        assert_eq!(ref_kind_word("remote"), "remote");
        assert_eq!(ref_kind_word("tag"), "tag");
        assert_eq!(ref_kind_word("head"), "", "nothing to act on");
        assert_eq!(ref_kind_word("worktree"), "", "nor is a worktree");
        assert_eq!(ref_kind_word(""), "");
    }

    /// A worktree's chip opens a menu (its card) and has a folder to
    /// rename, and still names no ref (`ref_kind_word`).
    #[test]
    fn a_worktrees_chip_aims_a_menu_and_the_head_marker_none() {
        assert_eq!(named_kind_word("worktree"), "worktree");
        assert_eq!(named_kind_word("branch"), "branch");
        assert_eq!(named_kind_word("tag"), "tag");
        assert_eq!(named_kind_word("head"), "");
    }

    #[test]
    fn the_gone_set_takes_chips_out_by_kind_and_name() {
        let chips = chips_no_pr(&[
            label("main", LabelKind::LocalBranch),
            label("main", LabelKind::Tag),
            label("origin/main", LabelKind::RemoteBranch),
        ]);
        // A tag sharing the branch's name stays: the kind is part of the
        // identity.
        let shown = chips_shown(
            &chips,
            &gone_keys(
                &["main"],
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
            ),
        );
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0].kind, LabelKind::Tag);
        assert_eq!(shown[1].name, "origin/main");
        assert_eq!(
            chips_shown(
                &chips,
                &gone_keys(
                    &["main"],
                    &["origin/main"],
                    &["main"],
                    &[] as &[&str],
                    &[] as &[&str]
                )
            ),
            Chips::default()
        );
        assert_eq!(chips_shown(&chips, &[]), chips);
        assert_eq!(
            chips_shown(
                &Chips::default(),
                &gone_keys(
                    &["main"],
                    &[] as &[&str],
                    &[] as &[&str],
                    &[] as &[&str],
                    &[] as &[&str]
                )
            ),
            Chips::default()
        );
        assert!(
            gone_keys(
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str]
            )
            .is_empty()
        );
        assert_eq!(
            gone_keys(
                &["main"],
                &[] as &[&str],
                &["v1"],
                &[] as &[&str],
                &[] as &[&str]
            ),
            ["branch:main", "tag:v1"]
        );
    }

    /// A worktree going takes its chip where it is on no branch, and the
    /// branch's frame and padlock where it has one out — the branch's chip
    /// stays, and so does every other worktree's.
    #[test]
    fn the_gone_set_takes_a_worktree_and_what_it_marks() {
        let held = RefLabel {
            held_elsewhere: true,
            locked: true,
            ..label("topic", LabelKind::LocalBranch)
        };
        let other = RefLabel {
            held_elsewhere: true,
            ..label("other", LabelKind::LocalBranch)
        };
        let chips = chips_no_pr(&[
            held,
            other,
            label("spike", LabelKind::Worktree),
            label("loose", LabelKind::Worktree),
        ]);

        let shown = chips_shown(
            &chips,
            &gone_keys(
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &["topic"],
            ),
        );
        assert_eq!(shown.len(), 4);
        assert!(!shown[0].held && !shown[0].locked, "{:?}", shown[0]);
        assert!(shown[1].held, "another worktree's branch keeps its frame");

        let shown = chips_shown(
            &chips,
            &gone_keys(
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &["spike"],
                &[] as &[&str],
            ),
        );
        assert_eq!(
            shown
                .iter()
                .map(|chip| chip.name.as_str())
                .collect::<Vec<_>>(),
            ["topic", "other", "loose"]
        );
        assert!(shown[0].held, "a worktree on no branch marks no branch");
        assert_eq!(
            gone_keys(
                &[] as &[&str],
                &[] as &[&str],
                &[] as &[&str],
                &["spike"],
                &["topic"]
            ),
            ["worktree:spike", "held:topic"]
        );
    }

    /// A row with a name is its chip's target; one with none, its commit's,
    /// apart from every other commit's; the uncommitted row, "".
    #[test]
    fn a_row_is_clicked_as_its_chip_or_else_its_commit() {
        assert_eq!(row_click_key("ab12", "branch:topic"), "branch:topic");
        assert_eq!(row_click_key("ab12", ""), "commit:ab12");
        assert_ne!(row_click_key("ab12", ""), row_click_key("cd34", ""));
        assert_eq!(row_click_key("", ""), "");
    }

    /// No chip's key can be a commit's: no kind is spelled as the commit's.
    #[test]
    fn no_chip_kind_is_the_commits_word() {
        for kind in [
            LabelKind::Head,
            LabelKind::LocalBranch,
            LabelKind::RemoteBranch,
            LabelKind::Worktree,
            LabelKind::Tag,
        ] {
            // A kind added to `LabelKind` stops this match until it is listed above.
            match kind {
                LabelKind::Head
                | LabelKind::LocalBranch
                | LabelKind::RemoteBranch
                | LabelKind::Worktree
                | LabelKind::Tag => assert_ne!(kind_word(kind), COMMIT_WORD),
            }
        }
    }
}
