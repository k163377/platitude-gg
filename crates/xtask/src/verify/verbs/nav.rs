//! The left list: the name boxes it opens, the rename gesture, what a
//! fold takes away, and the tooltips that spell out an elided row.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // A rename git turns down for what the box could not know (`--preset
    // reflock`: another git holds the new name's lock): the box stays open
    // holding what was typed, not refused, to try again; the bar says who
    // turned it down and sends the reader to the log for git's words
    // (デザイン規約 §答えの要らない報せ). `tone=warning`: the gesture is still
    // going.
    // The files store's lock on the ref (`--preset reflock`), named by git.
    Verb {
        name: "rename-taken",
        // A reftable store's lock (`--preset reftable-lock`, git 2.48+ —
        // the host's line alone, verb-tiers.txt): git's branch rename says
        // only `branch rename failed`, so no lock is named.
        when: &[(
            Arg::WithPreset("reftable-lock"),
            "rename_taken open=true refused=false tone=warning place=GIT COMMANDS \
             says=git turned it down — see GIT COMMANDS",
        )],
        plain: "rename_taken open=true refused=false tone=warning place=GIT COMMANDS \
                says=Another git process seems to be running — see GIT COMMANDS",
    },
    // A tag renamed to its own name in other letters: git writes a ref as
    // a file, so on a case-insensitive disk both names would go — core
    // refuses it and the box says so (デザイン規約 §答えの要らない報せ).
    // The pair is the refused run and one that goes through, since a box
    // refusing everything frames the same. Every field is the output side
    // (`AutoActNavBoxVerbs.qml`, `tag_name_box`): `box=` drawn and focused,
    // `tip=` read through the box, `text=` the sentence the reader gets.
    // The other names a tag's box refuses before the press: git 2.55's own
    // rules (`HEAD`), and the tags already there — taken, a folder's
    // clash, letter case alone (デザイン規約 §左メニューの所作「名前の衝突」).
    Verb {
        name: "rename-tag-box",
        when: &[
            (
                Arg::Is("v1.0"),
                "tag_name_box was=v0.3-local typed=v1.0 box=true refused=false tip=false text=",
            ),
            (
                Arg::Is("HEAD"),
                "typed=HEAD box=true refused=true tip=true text=\"HEAD\" is reserved by git",
            ),
            (
                Arg::Is("v0.2"),
                "typed=v0.2 box=true refused=true tip=true text=Tag already exists",
            ),
            (
                Arg::Is("v0.2/fix"),
                "typed=v0.2/fix box=true refused=true tip=true \
                 text=Conflicts with v0.2, which would have to be a folder",
            ),
            (
                Arg::Is("V0.2"),
                "typed=V0.2 box=true refused=true tip=true \
                 text=v0.2 differs only in letter case — some disks take it for the same name",
            ),
        ],
        plain: "tag_name_box was=v0.3-local typed=V0.3-LOCAL box=true refused=true tip=true \
                text=Only the letter case differs — on this disk that deletes both names",
    },
    // The same box on a branch (`--preset basic`: `main`, beside
    // `feature/topic-a`): the branch rules, and the branches already there.
    Verb {
        name: "rename-branch-box",
        when: &[
            (
                Arg::Is("HEAD"),
                "box=true refused=true tip=true text=\"HEAD\" is reserved by git",
            ),
            (
                Arg::Is("feature/topic-a"),
                "box=true refused=true tip=true text=Branch already exists",
            ),
            (
                Arg::Is("feature"),
                "box=true refused=true tip=true \
                 text=Conflicts with feature/topic-a, which uses this name as a folder",
            ),
            (
                Arg::Is("feature/topic-a/more"),
                "box=true refused=true tip=true \
                 text=Conflicts with feature/topic-a, which would have to be a folder",
            ),
            (
                Arg::Is("Feature/Topic-A"),
                "box=true refused=true tip=true \
                 text=feature/topic-a differs only in letter case — some disks take it for the same name",
            ),
            // `--preset worktree-places`: `fix/rebasing` is held by the
            // rebase stopped in `../rebasing` — git renames it from nowhere,
            // whatever the name.
            (
                Arg::Is("fix/rebasing:fix/renamed"),
                "was=fix/rebasing typed=fix/renamed box=true refused=true tip=true \
                 text=Being rebased in another worktree — rebasing",
            ),
        ],
        plain: "box=true refused=false tip=false text=",
    },
    // A tag both sides hold, renamed here, and the bar asking what the
    // remote does about it (デザイン規約 §手元の改名の後のリモート).
    // `rows=3` / `shown=` are read off the chooser itself, so a pick that
    // never reached the form says so where the flow's own number would
    // call it taken. `hold=` / `neutral=` are the bar dressed by the pick:
    // only the answer taking a name off the remote is held, only the one
    // writing nothing stays plain (§状態). `here=true`: the local rename
    // landed, so the bar is this road's; `mark=true`: the row under it.
    Verb {
        name: "rename-tag-remote",
        when: &[
            (
                Arg::Ends(":replace"),
                "rename_carry kind=tag rows=3 pick=replace shown=true answerable=true hold=true \
                 neutral=false pill=Replace here=true mark=true",
            ),
            (
                Arg::Ends(":add"),
                "rename_carry kind=tag rows=3 pick=add shown=true answerable=true hold=false \
                 neutral=true pill=Create here=true mark=true",
            ),
            (
                Arg::Ends(":leave"),
                "rename_carry kind=tag rows=3 pick=leave shown=true answerable=true hold=false \
                 neutral=true pill=Leave here=true mark=true",
            ),
        ],
        plain: "rename_carry kind=tag rows=3 pick=none shown=true answerable=true hold=false \
                neutral=true pill=Create here=true mark=true",
    },
    // The same road with the answer given: the lines above plus the write
    // (judged by the run's `write-failures`); no argument means `replace`.
    Verb {
        name: "rename-tag-remote-go",
        when: &[
            (
                Arg::Ends(":add"),
                "rename_carry kind=tag rows=3 pick=add shown=true answerable=true hold=false \
                 neutral=true pill=Create here=true mark=true",
            ),
            (
                Arg::Ends(":leave"),
                "rename_carry kind=tag rows=3 pick=leave shown=true answerable=true hold=false \
                 neutral=true pill=Leave here=true mark=true",
            ),
        ],
        plain: "rename_carry kind=tag rows=3 pick=replace shown=true answerable=true hold=true \
                neutral=false pill=Replace here=true mark=true",
    },
    // …with a hand on the held pill, the one answer whose tip says the
    // running order. `tip=true`: the words opened.
    Verb {
        name: "rename-tag-remote-tip",
        when: &[],
        plain: "rename_carry kind=tag rows=3 pick=replace shown=true answerable=true hold=true \
                neutral=false pill=Replace here=true mark=true tip=true",
    },
    // Every door onto the history, graph and left pane, while a rebase
    // replays behind the screen. A refused door frames like an untouched
    // window, so the doors are the line and the picture is the rows around
    // them staying. `frozen=false` tells this apart from the plan's freeze,
    // which takes the pane whole. The turned-away switch says so on the
    // notice bar (`RepoPage.pressHeld`).
    Verb {
        name: "doors-held",
        when: &[],
        plain: "doors_held held=true frozen=false road=true noticed=Did not switch to base \
                rowmenu=true drop=true box=false plus=true menu=true switchrow=true why=true",
    },
    // The row taken away before git answered
    // (デザイン規約 §消す操作は先に画面から消す). `row=-1` is the sidebar
    // without it and `chips=true` the graph without its chip; the pair is
    // the rule, since a run reaching the state after the refs landed says
    // the same `row=-1`.
    Verb {
        name: "delete-gone",
        when: &[],
        plain: "gone_row tag=v0.3-local row=-1 total=2 chips=true",
    },
    // …and the same row let go of again: a row gone from the list draws
    // like a row the window is drawing without. `stood=true` is the press
    // having taken it away and `chips=false` the stand-in over; either
    // alone passes a window that never stood the row in or never let go.
    // Put down by counting listings (`ops::StandIn`), a stand-in can end
    // on a reading that never saw the write, or never — the second waits
    // out the ceiling here.
    Verb {
        name: "delete-stood-down",
        when: &[],
        plain: "stood_down tag=v0.3-local stood=true row=-1 total=2 chips=false",
    },
    // The delete row dressed with git's answer before any click: an
    // unasked row and one answered merged both wear `branch --delete`, so
    // the line is the only witness. `asked=` also fails a card opened while
    // a delete was out, otherwise a silent watchdog
    // (`AutoActRefVerbs.earlyDeleteTimer`). `from=` stays out of the claim:
    // an in-window branch answers off the drawn rows, others off git, by
    // the refs' timing. `merged=` is one word on both roads; `unknown` (the
    // reads fell over) fails here.
    Verb {
        name: "delete-branch-early",
        when: &[(
            Arg::Is("feature/topic-a"),
            "merged=no code=branch -D presses=3 note=not merged",
        )],
        plain: "delete_early asked=true",
    },
    // The same menu over a branch whose tip no drawn row holds, so
    // `from=git` is claimed: `--preset deep-parked` forks `parked` below the
    // window's cut, which sends the question to `merge-base`
    // (`GraphModel::branch_delete_merged` empty →
    // `RepoSession::check_branch_delete`). `merged=no` is the half nothing
    // else reaches — git's answer is compared as a string in one place
    // (`RefBranchMenu.refused`), on this road alone, and a wrong word
    // there silently offers the plain delete. `plain` because the verb has
    // one repository and one branch; anything else should fail.
    Verb {
        name: "delete-branch-early-far",
        when: &[],
        plain: "delete_early asked=true from=git merged=no code=branch -D presses=3 \
                note=not merged",
    },
    // The three deletes of the left row's menu. Each press has to leave the
    // page: the page drops a delete asked while a write runs
    // (`RepoPage.deleteRow`), and the run would then wait on a write nobody
    // made, silent until the watchdog — `delete_row asked=true`, said at the
    // press. A line said after git's answer holds it too: a press that never
    // left ends the run before that line comes.
    //
    // A merged branch's plain delete, judged on the menu going once git
    // took it: the menu stays up for a refusal, so only the answer
    // `RefRowMenu` binds on its card (`RefBranchMenu.landedDelete`) takes
    // it down — the graph row's is `delete-branch-chip`'s. `was=true` says
    // it stood at the press, which a closed menu cannot tell from one
    // nobody opened. `code=` tells a landing from a refusal (turned
    // `branch -D`).
    Verb {
        name: "delete-branch",
        when: &[(
            Arg::Is("base"),
            "ref_delete branch=base row=-1 code=branch --delete was=true menu=false",
        )],
        plain: "delete_row asked=true",
    },
    // git's refusal as the card took it (`forced=`, its `forceDeleteBranch`)
    // before the `-D` it leaves is pressed through: `feature/topic-a` wears
    // `-D` from the early check, so nothing else tells a refusal that
    // reached the card from one the `refusedDelete` `RefRowMenu` binds on
    // it dropped.
    Verb {
        name: "delete-branch-go",
        when: &[],
        plain: "ref_menu forced=true",
    },
    Verb {
        name: "delete-branch-refused",
        when: &[],
        plain: "delete_row asked=true",
    },
    // The delete table's greyed rows with their tooltip up. The sentences
    // are read by `tests/qml/tst_branchcard.qml`; only `:remote` claims its
    // own here. A window adds the two lookups the rows are told apart by,
    // one run each: `:remote` that the card's record named the reading it
    // greys on (`cardOf`'s `remoteCounterpart`), `worktrees` that
    // the worktree holding the branch did. `:remote` does not tell a
    // drifted reading from a far side that never arrived — both grey the
    // row in the same words —, so the drift is `menu::tests::lines`'
    // to judge. No run on the current branch: `current` is core's own
    // word, so that row stands on no lookup.
    Verb {
        name: "delete-blocked-tip",
        when: &[
            // The current branch of `basic`, whose reading has moved: the
            // sentence names that reading, so the row is this one run.
            (
                Arg::Is(":remote"),
                "delete_blocked code=push --delete tip=true aside=true holder= \
                 reason=Differs from origin/main",
            ),
            (
                Arg::Ends(":remote"),
                "delete_blocked code=push --delete tip=true aside=true holder= reason=Differs from ",
            ),
            // `holder=` is the folder of the worktree holding this branch —
            // the witness that the card looked the worktree up.
            (
                Arg::Is("feature/topic-a"),
                "delete_blocked code=branch --delete tip=true aside=true holder=topic",
            ),
        ],
        plain: "delete_blocked code=branch --delete tip=true aside=true",
    },
    // A worktree's WORKTREE card, raised from its WORKTREES row. The
    // picture shows a greyed row; only the line says it is out rather
    // than pale, which sentence its hover gives, and whether the menu
    // stands on the branch the worktree has out (`branch=`) — the two locks
    // of `--preset worktrees` (with and without a reason), a worktree on a
    // branch and one on none. `presses=2`: the row is a plain delete's two
    // presses; `cut=false`: the folder came out whole, which a Linux font
    // once missed by a pixel. `longnames`' worktree is cut on purpose: its
    // forced hover gives the whole line back. `says=` is the tip's text.
    Verb {
        name: "worktree-menu",
        when: &[
            (
                Arg::Is("a-very-long-linked-worktree-folder-name"),
                "worktree_menu worktree=a-very-long-linked-worktree-folder-name card=true offered=true \
                 blocked=false tip=true code=worktree remove branch=true presses=2 cut=true \
                 says=worktree remove a-very-long-linked-worktree-folder-name",
            ),
            (
                Arg::Is("hotfix"),
                "worktree_menu worktree=hotfix card=true offered=true blocked=true tip=true \
                 code=worktree remove branch=true presses=2 cut=false \
                 says=Locked — release run is using this checkout",
            ),
            (
                Arg::Is("spike"),
                "worktree_menu worktree=spike card=true offered=true blocked=true tip=true \
                 code=worktree remove branch=true presses=2 cut=false \
                 says=This worktree is locked",
            ),
            (
                Arg::Is("detached"),
                "worktree_menu worktree=detached card=true offered=true blocked=false tip=false \
                 code=worktree remove branch=false presses=2 cut=false",
            ),
            // The repository's own worktree: its branch's menu, and a card
            // that makes worktrees but has no `worktree remove` — git never
            // removes it.
            (
                Arg::Is("repo"),
                "worktree_menu worktree=repo card=true offered=false blocked=false tip=false \
                 code=worktree remove branch=true",
            ),
            (
                Arg::WithPreset("worktrees"),
                "card=true offered=true blocked=false tip=false code=worktree remove",
            ),
        ],
        // No preset: a worktree of `demo-repo worktrees` opened with
        // `--repo` is the one this tab stands in (`AutoActWorktreeVerbs.qml`).
        plain: "card=true offered=true blocked=true tip=true code=worktree remove branch=true \
                presses=2 cut=false says=This tab is showing this worktree",
    },
    // The same card from the graph: the row the worktree stands on, its
    // menu aimed at the chip of the worktree with no branch, named by its
    // folder (`detached`), or at the branch chip of the worktree that has
    // it out (`topic`). `:go` presses it, and the worktree leaves the list
    // as from the sidebar.
    Verb {
        name: "worktree-graph",
        when: &[
            (Arg::Ends(":go"), "worktree_gone row=-1 log=false"),
            (
                Arg::Is("detached"),
                "worktree_menu worktree=detached card=true offered=true blocked=false tip=false \
                 code=worktree remove branch=false presses=2 cut=false",
            ),
            (
                Arg::Is("topic"),
                "worktree_menu worktree=topic card=true offered=true blocked=false tip=false \
                 code=worktree remove branch=true presses=2 cut=false",
            ),
        ],
        plain: "card=true offered=true code=worktree remove",
    },
    // The worktree leaves the list for good (`row=-1` once the listing that
    // saw the removal is drawn), and a landing raises no log.
    Verb {
        name: "worktree-remove",
        when: &[],
        plain: "worktree_gone row=-1 log=false",
    },
    // The press's in-between, held open: the row is off the list, and so is
    // what the worktree marked — its own chip on no branch (`detached`), its
    // branch's frame on the graph and tree mark in the branches list where it
    // has one out (`topic`; `mark=` is that row's word, empty where `HELD`
    // stood).
    Verb {
        name: "worktree-held",
        when: &[
            (
                Arg::Is("topic"),
                "worktree_held row=-1 chips=held:feature/topic-a branch=feature/topic-a mark= \
                 worktree=topic",
            ),
            (
                Arg::Is("detached"),
                "worktree_held row=-1 chips=worktree:detached branch= mark= worktree=detached",
            ),
        ],
        plain: "worktree_held row=-1",
    },
    // A worktree holding work: its `worktree remove` row stands greyed on
    // the card and says why before any press (git would keep it), with
    // nothing pressed — the same with the worktree hidden from the graph
    // (`topic:hidden`): what was read of it greys the row, not its row.
    Verb {
        name: "worktree-remove-refused",
        when: &[
            (
                Arg::Is("topic"),
                "worktree_menu worktree=topic card=true offered=true blocked=true tip=true \
                 code=worktree remove branch=true presses=2 cut=false \
                 says=Has uncommitted changes — commit or discard them first",
            ),
            (
                Arg::Is("topic:hidden"),
                "worktree_menu worktree=topic card=true offered=true blocked=true tip=true \
                 code=worktree remove branch=true presses=2 cut=false \
                 says=Has uncommitted changes — commit or discard them first",
            ),
        ],
        plain: "worktree_menu worktree=topic card=true offered=true blocked=true tip=true",
    },
    // The two rows that make a worktree, on the WORKTREE card
    // (デザイン規約 §worktree を作る — `card=` is that card opened).
    // `here=` is `Create worktree here…`, on every row with a commit;
    // `add=` is `worktree add`, on every local branch — greyed on the tree's
    // own branch (`main`) and on one another worktree holds (`worktrees`'
    // `feature/topic-a`, whose `switch` row opens that worktree instead).
    // `folder=` is where it would go, and `worktree-places` puts something in
    // the way of two branches: the row is greyed and its forced hover says
    // which — a greyed row and a pale one are a picture apart, the
    // sentence none. Its one long branch is cut on the row (`cut=`), and
    // the forced hover gives the whole line back. The tip stands beside the
    // row (`aside=`) with the tree mark in front of the folder (`mark=`,
    // デザイン規約 §ref の種別); `says=` is the tip's text.
    Verb {
        name: "worktree-add-menu",
        when: &[
            (
                Arg::Is("branch:feature/blocked"),
                "worktree_add_menu card=true here=true add=true folder=feature-blocked blocked=true tip=true \
                 aside=true mark=feature-blocked cut=false \
                 says=The folder is not empty — feature-blocked",
            ),
            (
                Arg::Is("branch:fix/listed"),
                "worktree_add_menu card=true here=true add=true folder=fix-listed blocked=true tip=true \
                 aside=true mark=fix-listed cut=false \
                 says=Taken by another worktree — fix-listed",
            ),
            // The one branch whose place is free there: offered as on `basic`,
            // its own folder named.
            (
                Arg::Is("branch:feature/free"),
                "worktree_add_menu card=true here=true add=true folder=feature-free blocked=false tip=false \
                 aside=false mark= cut=false",
            ),
            (
                Arg::Has("long-enough"),
                "worktree_add_menu card=true here=true add=true \
                 folder=feature-a-name-long-enough-to-cut-its-folder blocked=false tip=true aside=true \
                 mark=feature-a-name-long-enough-to-cut-its-folder cut=true \
                 says=worktree add feature-a-name-long-enough-to-cut-its-folder",
            ),
            // Held by a worktree stopped part-way through a rebase, which the
            // list shows detached (`WorktreeEntry::held`): git refuses it
            // to any other worktree, so the row stands greyed on its holder.
            (
                Arg::Is("branch:fix/rebasing"),
                "worktree_add_menu card=true here=true add=true folder=fix-rebasing blocked=true tip=true \
                 aside=true mark=rebasing cut=false says=Checked out in another worktree — rebasing",
            ),
            (
                Arg::WithPreset("worktrees"),
                "worktree_add_menu card=true here=true add=true folder=feature-topic-a blocked=true tip=true \
                 aside=true mark=topic cut=false says=Checked out in another worktree — topic",
            ),
            // The same row through the graph's door (`CommitMenuState`).
            (
                Arg::OneOf(&["branch:main", "branch:main@graph"]),
                "worktree_add_menu card=true here=true add=true folder=main blocked=true tip=true \
                 aside=true mark= cut=false says=Switch away first — this is the branch you are on",
            ),
            // The branch a rebase stopped here replays (`--preset
            // rebase-conflict`): the tree is detached and no listing names a
            // holder, but git still counts it out here.
            (
                Arg::WithPreset("rebase-conflict"),
                "worktree_add_menu card=true here=true add=true folder=feature-clash blocked=true tip=true \
                 aside=true mark= cut=false says=Being rebased in this worktree",
            ),
            // A tag has no branch to take out: only the new one.
            (
                Arg::Starts("tag:"),
                "worktree_add_menu card=true here=true add=false folder= blocked=false",
            ),
            // The folder a remote's branch takes. Its 19 letters fit the 20 a
            // name beside words bids in the code face (`Metrics.labelColChars`),
            // so it stands whole in every mono face, with no tip forced up.
            (
                Arg::Has("remote-only"),
                "worktree_add_menu card=true here=true add=true folder=feature-remote-only blocked=false tip=false \
                 aside=false mark= cut=false",
            ),
        ],
        plain: "worktree_add_menu card=true here=true add=true folder=feature-topic-a blocked=false tip=false \
                aside=false mark= cut=false",
    },
    // The box `Create worktree here…` opens, and what it turns down before
    // the press: a name git would not take, one a branch already has, and
    // one whose folder holds something (`feature-blocked` is where the
    // branch `feature/blocked` would go as well). `tip=` the reason up in
    // the box's own tip, `mark=` the folder its tree mark stands before —
    // a sentence about a branch has none.
    Verb {
        name: "worktree-box",
        when: &[
            (
                Arg::Ends("=feature-blocked"),
                "worktree_box where=graph open=true mode=worktree refused=true tip=true \
                 mark=feature-blocked why=The folder is not empty — feature-blocked",
            ),
            (
                Arg::Ends("=feature/free"),
                "worktree_box where=graph open=true mode=worktree refused=true tip=true mark= \
                 why=Branch already exists",
            ),
            // A name opening with `-`, which git would run as an option of
            // its own `git branch` (`ref_name::refusal`).
            (
                Arg::Ends("=-m"),
                "worktree_box where=graph open=true mode=worktree refused=true tip=true mark= \
                 why=Cannot start with \"-\"",
            ),
            // A folder of branches already there, and a branch's name in
            // other letter case (`RefsSnapshot::local_clash`).
            (
                Arg::Ends("=feature"),
                "worktree_box where=graph open=true mode=worktree refused=true tip=true mark= \
                 why=Conflicts with feature/a-name-long-enough-to-cut-its-folder, which uses this name as a folder",
            ),
            (
                Arg::Ends("=Feature/Free"),
                "worktree_box where=graph open=true mode=worktree refused=true tip=true mark= \
                 why=feature/free differs only in letter case — some disks take it for the same name",
            ),
            (
                Arg::Ends("@graph"),
                "worktree_box where=graph open=true mode=worktree refused=false tip=false mark= why=",
            ),
        ],
        plain: "worktree_box where=nav open=true mode=worktree refused=false tip=false mark= why=",
    },
    // The spaced second click on a worktree (デザイン規約 §グラフ行のダブルクリック
    // 「箱のプレースホルダ」): a worktree on no branch opens the box on its
    // folder (`kind=worktreeFolder placeholder=Worktree name`), one with a
    // branch renames the branch, a lock opens no box and the notice bar
    // says why (`noticed=`), and what is typed is turned down before the
    // press with the reason in the tip. The placeholder and the
    // tip's words are not the picture's: a box holding a name draws neither.
    Verb {
        name: "worktree-rename-box",
        when: &[
            (
                Arg::Is("topic"),
                "worktree_rename_box where=nav open=true kind=branch \
                 placeholder=Branch name text=feature/topic-a refused=false tip=false mark= noticed= why=",
            ),
            (
                Arg::Is("vaulted"),
                "worktree_rename_box where=nav open=false kind= placeholder= text= refused=false \
                 tip=false mark= noticed=vaulted cannot be renamed why=This worktree is locked",
            ),
            (
                Arg::Is("vaulted@graph"),
                "worktree_rename_box where=graph open=false kind= placeholder= text= refused=false \
                 tip=false mark= noticed=vaulted cannot be renamed why=This worktree is locked",
            ),
            (
                Arg::Is("detached="),
                "worktree_rename_box where=nav open=true kind=worktreeFolder \
                 placeholder=Worktree name text= refused=true tip=true mark= noticed= why=A name is needed",
            ),
            (
                Arg::Is("detached=@graph"),
                "worktree_rename_box where=graph open=true kind=worktreeFolder \
                 placeholder=Worktree name text= refused=true tip=true mark= noticed= why=A name is needed",
            ),
            (
                Arg::Is("detached=topic@graph"),
                "worktree_rename_box where=graph open=true kind=worktreeFolder \
                 placeholder=Worktree name text=topic refused=true tip=true mark=topic \
                 noticed= why=Taken by another worktree — topic",
            ),
            (
                Arg::Is("detached=a/b"),
                "worktree_rename_box where=nav open=true kind=worktreeFolder \
                 placeholder=Worktree name text=a/b refused=true tip=true mark= noticed= why=Not a folder name",
            ),
            // What Windows keeps out of a folder's name (`worktrees::Disk`) is
            // turned down there before the press — a device's name would leave
            // the worktree broken — and is a free name everywhere else.
            (
                Arg::IsOnWindows("detached=CON"),
                "worktree_rename_box where=nav open=true kind=worktreeFolder \
                 placeholder=Worktree name text=CON refused=true tip=true mark= \
                 noticed= why=Not a folder name on Windows — CON is kept for a device",
            ),
            (
                Arg::Is("detached=CON"),
                "worktree_rename_box where=nav open=true kind=worktreeFolder \
                 placeholder=Worktree name text=CON refused=false tip=false mark= noticed= why=",
            ),
            (
                Arg::IsOnWindows("detached=why?@graph"),
                "worktree_rename_box where=graph open=true kind=worktreeFolder \
                 placeholder=Worktree name text=why? refused=true tip=true mark= \
                 noticed= why=Not a folder name on Windows — ? is not allowed",
            ),
            (
                Arg::Is("detached=why?@graph"),
                "worktree_rename_box where=graph open=true kind=worktreeFolder \
                 placeholder=Worktree name text=why? refused=false tip=false mark= noticed= why=",
            ),
            (
                Arg::Is("detached@graph"),
                "worktree_rename_box where=graph open=true kind=worktreeFolder \
                 placeholder=Worktree name text=detached refused=false tip=false mark= noticed= why=",
            ),
        ],
        plain: "worktree_rename_box where=nav open=true kind=worktreeFolder \
                placeholder=Worktree name text=detached refused=false tip=false mark= noticed= why=",
    },
    // The folder renamed through either box: the listing names the new folder
    // and no longer the old one, and the box came down on the answer.
    Verb {
        name: "worktree-rename",
        when: &[(
            Arg::Ends("@graph"),
            "worktree_renamed where=graph from=detached to=renamed listed=true gone=true box=false",
        )],
        plain: "worktree_renamed where=nav from=detached to=renamed listed=true gone=true box=false",
    },
    // A worktree made and the tab stood in it: the folder the rule names, the
    // branch out in it, one tab (the tab moved, not grew), the page kept,
    // and no log raised by the landing.
    Verb {
        name: "worktree-new",
        when: &[(
            Arg::Ends("=feature/next"),
            "worktree_made stood=true worktree=feature-next branch=feature/next tabs=1 kept=true \
             log=false",
        )],
        plain: "worktree_made stood=true worktree=hotfix-patch branch=hotfix/patch tabs=1 kept=true \
                log=false",
    },
    // The row's own branch out in a new worktree: a local branch as it is, a
    // remote one with no local branch made local and following it.
    Verb {
        name: "worktree-add",
        when: &[
            (
                Arg::Has("remote-only"),
                "worktree_made stood=true worktree=feature-remote-only branch=feature/remote-only \
                 tabs=1 kept=true log=false",
            ),
            // Made, and its `post-checkout` hook failed: git keeps the
            // worktree, so the tab stands in it as for any made one, and the
            // report came along with the page.
            (
                Arg::WithPreset("postcheckout"),
                "worktree_made stood=true worktree=feature-topic-a branch=feature/topic-a tabs=1 \
                 kept=true log=false \
                 said=feature-topic-a was opened in this tab, but its post-checkout hook failed \
                 place=GIT COMMANDS says=See GIT COMMANDS for what the hook said.",
            ),
        ],
        plain: "worktree_made stood=true worktree=feature-topic-a branch=feature/topic-a tabs=1 \
                kept=true log=false",
    },
    // A name taken between the box and git: the worktree was not made, said
    // over the graph in the gesture's colour with the log left shut
    // (デザイン規約 §worktree を作る), the heading naming the folder behind its tree mark.
    Verb {
        name: "worktree-new-refused",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=warning log=false wrong=false \
                said=hotfix-patch was not created mark=true place=GIT COMMANDS \
                says=git turned it down — see GIT COMMANDS",
    },
    // An elided row whose hover says the whole name. The wider lines name
    // no pane: `tree=` echoes the view asked for (`-tree`, where row 0 is
    // the elided folder chain), `tip=` the shared instance's visible. The
    // carried pane is also claimed by its words: its model folds by
    // `<run>:<path>` and keeps the path beside it, so a folder row handed
    // the fold key says `whole:src`, and the hover is the only place the
    // path is spelled out. `topic` is the worktree whose one file is nested.
    // `mark=` is the mark the box draws in front of the path: a flat view's
    // rows are all files, a folder chain's row a folder.
    Verb {
        name: "path-tip",
        when: &[
            (
                Arg::Is("carried:topic-tree"),
                "path_tip pane=carried tree=true tip=true aside=true mark=folder text=src",
            ),
            (
                Arg::Is("carried:topic"),
                "path_tip pane=carried tree=false tip=true aside=true mark=file text=src/topic.txt",
            ),
            (Arg::Ends("-tree"), "tree=true tip=true aside=true"),
        ],
        plain: "tree=false tip=true aside=true mark=file",
    },
    // The same tooltip copied: `copied=` is the whole tip read back out of
    // a selection on it as `Ctrl+C` takes it, the path's mark room left
    // out, false the moment the words stop being a field (a `Text` in place
    // of the field would frame identically).
    Verb {
        name: "tip-copy",
        when: &[],
        plain: "tip=true copied=true",
    },
    // …and swept from the air around the words — every place in a tip
    // nobody else takes is a start (規約 §hover のツールチップ); the starts
    // are a grid over the tip minus the points on the sentence. `all=` /
    // `hand=` as in verbs.md §面の掃き. `caret=`: a selection with no
    // keyboard on it is not one `Ctrl+C` can take
    // (デザイン規約「選択できることと持ち帰れることは別」).
    Verb {
        name: "tip-sweep",
        when: &[],
        plain: "tip_sweep all=true caret=true hand=true",
    },
    // A row's tooltip. `lit=` is the control: the first WORKTREES row
    // answered the same pointer on the way in (by opening — every
    // repository has a row there), so an empty overlay is the row's own
    // answer. `wants=` / `tip=` are the row's words and the shared instance
    // carrying them. Rows left on this side: the remote's own row, fold
    // rows, the working tree's files (BRANCHES / REMOTES / WORKTREES /
    // STASHES go through `nav-open`, tags `nav-open-tag`).
    // `branch:2 --preset nested` is the folder `backend` at
    // `team/backend`: a tip built from the shown
    // segment instead of the fold key fails there, where a top-level folder
    // would spell the two the same.
    Verb {
        name: "nav-tip",
        when: &[(
            Arg::Is("branch:2"),
            "lit=true wants=true tip=true open=false aside=true text=team/backend",
        )],
        plain: "lit=true wants=true tip=true open=false aside=true",
    },
    // Where one click on a left-panel row leads. The window opens with a
    // row already lit, so a graph that jumped and one that never moved
    // frame the same. `same=` is the graph's row carrying the commit the
    // row named, `lit=` the light on it; `wip=false` because the history
    // must be the face on screen. `at=` / `name=` are the repository's
    // numbers and stay out of the claim.
    // With its section hidden, a row's click puts that one thing back on
    // the graph and leaves the section hidden: `chips=` is every chip of the
    // kind drawn, HEAD's aside. `v1.1-kept`'s commit only the tag reaches,
    // so its row is the walk's too; `v1.0` and `feature/topic-a` stand on
    // rows there all along. `…:away` clicks another commit's graph row
    // after: the clicked row's mark dims, and the chip goes — with the row
    // only it reached (`at=-1`). A stash wears no chip: `chips=` is the
    // entries with a row, and `band=` the details pane standing on it as
    // an entry, though it had no row when it was clicked.
    Verb {
        name: "nav-jump",
        when: &[
            (
                Arg::IsOn("tag:0:hidden:away", "tagonly"),
                "left=true lit=true marked=true mark=away wip=false eye=hidden chips= at=-1",
            ),
            (
                Arg::Ends(":away"),
                "left=true lit=true marked=true mark=away wip=false",
            ),
            (
                Arg::IsOn("tag:0:hidden", "tagonly"),
                "same=true lit=true marked=true wip=false eye=hidden chips=v1.1-kept mark=here",
            ),
            (
                Arg::IsOn("tag:1:hidden", "tagonly"),
                "same=true lit=true marked=true wip=false eye=hidden chips=v1.0 mark=here",
            ),
            (
                Arg::Is("branch:1:hidden"),
                "same=true lit=true marked=true wip=false eye=hidden \
                 chips=feature/topic-a mark=here",
            ),
            (
                Arg::Is("stash:0:hidden"),
                "same=true lit=true marked=true wip=false eye=hidden \
                 chips=Onmain:experimentonthelibrary mark=here band=true",
            ),
        ],
        plain: "same=true lit=true marked=true wip=false",
    },
    // A left-panel row opens its facts under itself rather than raising
    // the shared tooltip (`NavRowFacts`): nothing in the tooltip, the row
    // open. What the facts come out as is `tests/qml/tst_navfacts.qml`'s,
    // over stood-in models; left for a window is the lookups — the real
    // model answering, for the row that asked — which `says=` claims, one
    // run per lookup a section makes. `says=` carrying a name is also the
    // row having opened (the sentence is empty until then). The colour of
    // the counts (`HeadTrack`) is `tst_navfacts.qml`'s too. Each claim is
    // keyed on the argument alone, not the preset.
    Verb {
        name: "nav-open",
        when: &[
            // The ordinary branch row: the section's own lookup
            // (`readingOf`) answering a reading listed on a remote.
            (
                Arg::Is("branch:2"),
                "says=main local= track=1/0 held= up=origin/main gone=false",
            ),
            // A reading git can no longer reach (`--preset gone`, the one
            // repository with a `[gone]` upstream; the row wears the
            // warning colour and `!`): the same lookup answering a gone one,
            // off the `BranchItem` the row's badge (`Role::Bucket`) is drawn
            // from. A lookup answering only refs that exist loses this state
            // (`up=` empty, `gone=false`).
            (
                Arg::Is("branch:1"),
                "says=release-1.2 local= track=0/0 held= up=origin/release-1.2 gone=true",
            ),
            // The current branch's stand-in builds its own row's worth of
            // answers (`HeadPinRow.gatherFacts`) — a second way in, and the
            // only one whose counts are the section's `headCounts`.
            (
                Arg::Is("head:topic"),
                "says=main local= track=1/0 held= up=origin/main gone=false",
            ),
            // The stand-in a fold makes, with a hand on it (`nav-pin-seat`
            // is the seat with none): opening pushes the rows below, so a
            // stand-in placed by counting whole rows leaves its seat here.
            (Arg::Is("head::1"), "open=true under=1 sat=true"),
            // `--preset tracked-elsewhere`: `trackedBy`, `worktreeHolding`
            // and the path's leaf.
            (
                Arg::Is("remote:1:topic-a"),
                "says=origin/feature/topic-a local=feature/topic-a track=1/0 held=topic",
            ),
            // WORKTREES rows: the lines are what BRANCHES says of the
            // branch held (name, counts, upstream) and the state. The
            // folder name leads; `why=` / `path=` are free text at the
            // tail (the path is this machine's), so a claim stops before
            // them. The state is claimed, not its words. `worktree:1` on
            // `--preset tracked-elsewhere` holds a branch reading a remote:
            // the lines and counts (`track=`) are that branch's, asked of
            // the branches' section in four slots no role of this row
            // carries. The same argument on `--preset worktrees` lands
            // this claim on a detached row and fails (read that row off the
            // picture).
            (
                Arg::Is("worktree:1"),
                "says=topic local= track=1/0 held= up=origin/feature/topic-a gone=false \
                 branch=feature/topic-a",
            ),
            // `--preset worktrees`' gone folder: `Role::Change`. `why=`
            // (`Folder is gone`) is git's state name, left to the picture.
            // No claim for a lock (`worktree:3`): a lock draws no line
            // (`tst_navfacts.qml`) and `Role::Change` carrying `LOCKED` is
            // `models::nav::tests::field`'.
            (
                Arg::Is("worktree:2"),
                "says=gone local= track=0/0 held= up= gone=false branch=gone/branch state=PRUNABLE",
            ),
            // `--preset stashes`' newest entry: no lookup — the run that
            // says the section's list opens its rows (`NavSections`'
            // `offersFacts`, which `tst_navfacts` sets on its row by hand
            // and so never reaches), on the message the row draws, not on
            // the commit the row is known by. Nothing else is folded, so no
            // line answers.
            (
                Arg::Is("stash:0"),
                "says=On main: third, with a sketch local= track=0/0 held= up= gone=false branch= state=",
            ),
        ],
        plain: "wants=false tip=false open=true",
    },
    // A TAGS row, which opens on the remotes carrying its name; one, two
    // and no carriers all frame as a row with lines under it. `remotes=`
    // is what the lines name; `against=` / `apart=` which reading the
    // others are read against and which stands elsewhere, both off the
    // index alone (`RemoteTagIndex::carriers_against`); `here_apart=`
    // the copy here weighed by the same test — what the row's own name
    // wears (`RemoteTagIndex::apart_at`); `by=` the remotes whose reading
    // counts as the right one, empty where they disagree. The picture
    // shows which lines are marked, never what they were weighed against
    // (the default remote, not the copy here). The empty list means
    // something only because the run fetches and waits for the reading
    // first (`AutoActNavOpenVerbs.navOpenTagTimer`).
    Verb {
        name: "nav-open-tag",
        // `says=` carrying the name is the row having opened; `open=` is
        // left out because a claim is one run of the line and the geometry
        // stands between them.
        when: &[
            // The marked line's supplement, the only place its colour is
            // explained; it names the reading it is apart from. The run
            // rests on the first line, which here is the one apart.
            (
                Arg::Is("v1.5:drift:tip"),
                "apart=fork here_apart=true by=origin why= path= tip=true text=Differs from origin",
            ),
            // The same for the row's own name: the copy here stands where
            // the fork does, off origin's commit, and says so in the same
            // words.
            (
                Arg::Is("v1.5:drift:name"),
                "apart=fork here_apart=true by=origin why= path= tip=true text=Differs from origin",
            ),
            // Origin silent, fork and mirror agreeing: they decide, and the
            // copy here — moved off their commit — is the one apart, named
            // against both of them.
            (
                Arg::Is("v3.1-moved:name"),
                "remotes=fork,mirror against=origin apart= here_apart=true by=fork,mirror \
                 why= path= tip=true text=Differs from fork, mirror",
            ),
            // Origin silent, fork and mirror disagreeing: nobody decides,
            // and every holder — the copy here too — stands apart.
            (
                Arg::Is("v3.2-split:tip"),
                "remotes=fork,mirror against=origin apart=fork,mirror here_apart=true by= \
                 why= path= tip=true text=Remotes disagree",
            ),
            // Only fork and mirror, agreeing, and nothing here: nobody apart.
            (
                Arg::Is("v3.0-pair"),
                "says=v3.0-pair local= track=0/0 held= up= gone=false branch= state= \
                 remotes=fork,mirror against=origin apart= here_apart=false by=fork,mirror",
            ),
            // Carried by both remotes, on one commit.
            (
                Arg::Is("v1.0:remote"),
                "says=v1.0 local= track=0/0 held= up= gone=false branch= state= \
                 remotes=fork,origin against=origin apart= here_apart=false",
            ),
            // The two remotes hold the name on different commits; the ones
            // marked are those apart from the reading this window acts on —
            // the fork, and the local tag standing where the fork is.
            (
                Arg::Is("v1.5:drift"),
                "says=v1.5 local= track=0/0 held= up= gone=false branch= state= \
                 remotes=fork,origin against=origin apart=fork here_apart=true",
            ),
            // A name only `fork` has (no local ref): nobody stands apart,
            // since the reference remote has no reading of it.
            (
                Arg::Is("v0.9-theirs:remote"),
                "says=v0.9-theirs local= track=0/0 held= up= gone=false branch= state= \
                 remotes=fork against=origin apart= here_apart=false",
            ),
            // And the row that opens on nothing at all.
            (
                Arg::Is("v2.0-local"),
                "says=v2.0-local local= track=0/0 held= up= gone=false branch= state= \
                 remotes= against=origin apart= here_apart=false",
            ),
        ],
        plain: "open=true",
    },
    // A menu asked for on one carrier's line of an open TAGS row: that
    // remote, named on its own, is the one every row reaching over there
    // acts on — even where nobody could be picked unasked (`v3.0-pair`,
    // carried by fork and mirror, origin silent). `reach=` is what no
    // picture of a row that names no remote could say.
    Verb {
        name: "tag-line-menu",
        when: &[(
            Arg::Is("v3.0-pair:1"),
            "tag_reach reach=mirror offered=true blocked=false push=to mirror \
             del=v3.0-pair from mirror why=",
        )],
        plain: "tag_reach reach=",
    },
    // The rest that opened a row, held, with the worktree's path as
    // the tip. `open=`: a tip over a row that never opened is the shared
    // instance answering for something else. `same=` is the box's words
    // against what the row asks for (`NavRowFacts.said`) — an empty box
    // answers `tip=true` too, and the path is this machine's, so it cannot
    // be a literal.
    Verb {
        name: "nav-open-tip",
        when: &[],
        plain: "open=true tip=true same=true",
    },
    // A press on a closed row's line that starts to move without waiting
    // out the rest: the lines came out at once (`open=`), the drag reached
    // them (`copied=`), and the row took no click (`clicked=false`).
    Verb {
        name: "nav-drag-open",
        when: &[],
        plain: "open=true caret=true copied=true clicked=false",
    },
    // The same rest on the last row of an overfull section
    // (`--preset stack`): the list has to scroll, or the lines open under
    // its bottom edge. `shown=` weighs where the row landed against what
    // the list shows, not the scroll asked for (a list noting a move it
    // never made would vouch for itself); with `open=`, since an unopened
    // row shows whole too. `away`: the list scrolls back when the hand
    // leaves, and `back=` is the run's own note of where it stood — the
    // list's memory is what is tested, so it cannot be the witness. `bar`:
    // taking the list's bar closes the row at the grab (`shut=`) and gives
    // the list back the same way, and the row asked for again while the bar
    // is held stays shut.
    Verb {
        name: "nav-open-foot",
        when: &[
            (Arg::Is(""), "open=true shown=true"),
            (Arg::Is("away"), "open=false shown=false back=true"),
            (Arg::Is("bar"), "open=false shown=false back=true shut=true"),
        ],
        plain: "open=",
    },
    // The open row, then the hand's next move, one line each: it closes on
    // leaving, on a name box, on a menu over the list, goes with the row a
    // filter removes, and stays under a menu it raised itself. `lit=`: an
    // open row wears the wash whole, and one dark under its own lines
    // reads as a row nothing is on.
    Verb {
        name: "nav-open-then",
        // Each claim is one run of the line: the words between are claimed.
        when: &[
            (Arg::Is("away"), "open=false lit=false box=false"),
            (Arg::Is("edit"), "open=false lit=true box=true"),
            (Arg::Is("menu"), "open=false lit=true box=false menu=true"),
            (
                Arg::Is("filter"),
                "open=false lit=false box=false menu=false rows=0",
            ),
            // A menu raised on the open row — its lines, or its own line —
            // keeps the row open: it is what the menu is about; `menu`
            // above is the pair that closes.
            (
                Arg::Is("rightclick"),
                "open=true lit=true box=false menu=true",
            ),
            (
                Arg::Is("rightclick-name"),
                "open=true lit=true box=false menu=true",
            ),
            // A drag over the lines copies and the row hears nothing (its
            // second click would open a name box); a press that never moved
            // is the row's click. `own=`: the graph went to the row's own
            // commit — the tap lands on the lines' foot, which no band
            // covers, and a tap caught by a band would go where that line
            // names while leaving the same click mark.
            (Arg::Is("sweep"), "caret=true copied=true clicked=false"),
            (Arg::Is("tap"), "copied=false clicked=true own=true"),
        ],
        plain: "open=",
    },
    // A name box first, then a hand on its row: nothing may open, since
    // opening moves the rows below and the box with them. `lit=true` says
    // the hand landed, so `open=false` is the row staying shut.
    Verb {
        name: "nav-open-held",
        when: &[],
        plain: "box=true open=false lit=true",
    },
    // A line of an open row that names another commit, pressed: the graph
    // goes there and the panel stays. `followed=` the line had somewhere
    // to go, `landed=` the graph's row for it is lit, `marked=` the panel's
    // click is still the open row's; `box=false` because a click that armed
    // the name gesture would open a box a moment later.
    Verb {
        name: "nav-follow",
        when: &[],
        plain: "followed=true landed=true marked=true box=false",
    },
    // The pointer resting on that line: the band drawn there (`aimed=`)
    // and the hand cursor (`hand=`), from two parts; the row still open.
    Verb {
        name: "nav-follow-lit",
        when: &[],
        plain: "aimed=true hand=true open=true",
    },
    // The folded rail's counts each under its mark: where a line's ink
    // falls is the face's answer (at 12px the baseline drops about 11px
    // in Hiragino Sans on macOS, 13 in Yu Gothic UI, 14 in Noto Sans JP),
    // so the rail seats them by ink, and `counts=` reads the ink of what
    // each one says: under its mark's box and centred in the room below
    // it. A count that climbed into the mark frames as a smudge under it.
    // `ink=` is where the ink fell, for a run that came out false.
    // `struck=`: the sections whose mark is struck through, off the graph
    // whole.
    Verb {
        name: "nav-fold",
        when: &[(Arg::Is("hidden"), "struck=branch,tag counts=true")],
        plain: "struck= counts=true",
    },
    // The left menu's eyes, pressed in turn. `eyes=` is what each says once
    // the graph by the last rules has settled, `gone=` the rows the graph
    // had lost after each press: on `basic` the `origin` row hides the one
    // commit only `origin/feature/remote-only` reaches, and a hidden branch
    // whose commits its remote still reaches loses its chip and no row. The
    // folder pressed, then its branch: the branch shown again ends the
    // folder as a whole. On `tagonly` the TAGS heading's takes the commit
    // only a tag reaches, and brings it back.
    Verb {
        name: "nav-eye",
        when: &[
            (Arg::Is("remote:0"), "nav_eye eyes=hidden gone=1"),
            (
                Arg::Is("branch:0,branch:1"),
                "nav_eye eyes=shown,shown gone=0,0",
            ),
            (
                Arg::IsOn("tag:head,tag:head", "tagonly"),
                "nav_eye eyes=shown,shown gone=1,0",
            ),
        ],
        plain: "nav_eye eyes=hidden gone=0",
    },
    // The same rules pressed through a menu's row, at each entrance: `row=`
    // is the row's words as pressed, naming what it hides, `eye=` what that
    // thing's eye says after. On `basic` `origin/feature/remote-only` and the
    // `origin` row each take the one commit only that branch reaches, and the
    // stash its own row; the `feature/topic-a` chip takes its chip and no
    // row, as the worktree `detached` does, on a commit `main` has.
    Verb {
        name: "nav-eye-menu",
        when: &[
            (
                Arg::Is("chip:feature/topic-a"),
                "nav_eye_menu row=Hide_feature/topic-a eye=hidden gone=0",
            ),
            (
                Arg::Is("remote:origin"),
                "nav_eye_menu row=Hide_origin eye=hidden gone=1",
            ),
            (
                Arg::Is("ref:origin/feature/remote-only"),
                "nav_eye_menu row=Hide_origin/feature/remote-only eye=hidden gone=1",
            ),
            (
                Arg::Is("stash:0"),
                "nav_eye_menu row=Hide_On_main:_experiment_on_the_library eye=hidden gone=1",
            ),
            (
                Arg::Is("stash-row:0"),
                "nav_eye_menu row=Hide_On_main:_experiment_on_the_library eye=hidden gone=1",
            ),
            (
                Arg::Is("worktree:detached"),
                "nav_eye_menu row=Hide_detached eye=hidden gone=0",
            ),
        ],
        plain: "nav_eye_menu row=Hide_feature/topic-a open=true",
    },
    // A shown row's eye comes out under the hand, a heading's lights, and
    // each says it is shown. The hand on the eye itself is told what a press
    // does (`tip=`), against the eye with no gap between (`flush=`), and the
    // row does not open for it (`open=`).
    Verb {
        name: "nav-eye-hover",
        when: &[(
            Arg::Is("branch:1:eye"),
            "nav_eye_hover eye=shown out=true tip=Hide_feature/topic-a flush=true open=false",
        )],
        plain: "nav_eye_hover eye=shown out=true",
    },
    // The same opening inside the folded rail's popup: `peek=true` is the
    // popup surviving the rows under it moving. Neither half proves
    // anything alone: a row that never opened and one that opened as the
    // peek went both leave a picture with no lines.
    Verb {
        name: "nav-peek-open",
        when: &[(
            // A WORKTREES row in the peek says what its section's row says
            // (`nav-open worktree:1`): the branch it holds, that branch's
            // measure and reading, asked of the branches' model the peek
            // hands its rows. Read off the peek's own row (`says=`), not the
            // hidden section's, which has the same key open.
            Arg::Is("worktree:1"),
            "peek=true open=true says=topic local= track=1/0 held= up=origin/feature/topic-a gone=false \
             branch=feature/topic-a",
        )],
        plain: "peek=true open=true",
    },
    // The four ways the pointer leaves the folded rail's open section:
    // `peek=` empty is the section gone, `peek=<kind>` standing, and only
    // `-into` (the hand inside what it opened) must stand — the pair that
    // keeps a leave that may close apart from one that must not
    // (`AutoActNavVerbs.qml`). A section on its way out (`HoverSeat` waits
    // a beat) frames like one standing, so the eye passes the state these
    // verbs disprove. `top=` follows because `peek=` alone is a prefix of
    // `peek=branch`; `width=` is the rail's and stays out of the claim.
    // The claims name `branch` whatever the argument, so another
    // section's run fails.
    Verb {
        name: "nav-peek-away",
        when: &[],
        plain: "peek= top=",
    },
    Verb {
        name: "nav-peek-out",
        when: &[],
        plain: "peek= top=",
    },
    Verb {
        name: "nav-peek-shut",
        when: &[],
        plain: "peek= top=",
    },
    Verb {
        name: "nav-peek-into",
        when: &[],
        plain: "peek=branch top=",
    },
    // Clicked shut and clicked again with the hand where it was: the
    // second click opens (a press is a new ask, past the latch the first
    // click left — `SectionPeekPopup.toggleAt`).
    Verb {
        name: "nav-peek-again",
        when: &[],
        plain: "peek=branch top=",
    },
    // The folded rail's section and a standing menu: under a graph row's
    // menu it still opens at a rest and goes once the hand has left
    // (`behind`, read after the beat that closes a section left alone;
    // `opened=` is the rest's answer, or a section that never came out
    // would read as closed), and a graph row's menu raised over it takes it
    // down (`under`); the menu raised on its own row holds it with the hand
    // gone (`own`), and holds that section — TAGS, rested on under that
    // menu, is an ask kept for the menu going and never comes out
    // (`own-swap`, `opened=` read at the rest on TAGS). `shown=` is the
    // popup itself — `peek=` clears as it starts to close.
    Verb {
        name: "menu-peek",
        when: &[
            (
                Arg::Is("own"),
                "menu=true opened=true peek=branch shown=true raised=peek",
            ),
            (
                Arg::Is("own-swap"),
                "menu=true opened=false peek=branch shown=true raised=peek",
            ),
        ],
        plain: "menu=true opened=true peek= shown=false raised=graph",
    },
    // The current branch's stand-in on the top edge its row scrolled out
    // of. A row filtered away (`nav-open head:<filter>`) draws the same,
    // and `rowshown=false` beside `above=true` tells them apart. `y=0`
    // pins where the edge is: the place is bound straight off `above`, so
    // only a margin or inset given to that binding moves it. `row=` /
    // `rested=` are the repository's numbers and stay out of the claim.
    Verb {
        name: "nav-pin-edge",
        when: &[],
        plain: "nav_pin_edge pin=true above=true rowshown=false name=main y=0",
    },
    // The stand-in with no row because a fold shut over it, no hand on it
    // (the hand is `nav-open head::<row>`). `sat=` reads both ends — the
    // stand-in's own `y` against the row holding the seat — so other
    // arithmetic parts from it. `says=` is claimed per fold: folders still
    // on screen are left out of the name, the ones the fold shut are not;
    // `depth=` is that same folder's column.
    Verb {
        name: "nav-pin-seat",
        when: &[
            (
                Arg::Is("1"),
                "under=1 sat=true lit=false depth=0 says=team/backend/api/fix-auth",
            ),
            (
                Arg::Is("2"),
                "under=2 sat=true lit=false depth=1 says=backend/api/fix-auth",
            ),
            (
                Arg::Is("3"),
                "under=3 sat=true lit=false depth=2 says=api/fix-auth",
            ),
            // A row above opens and pushes the seat down; a stand-in
            // placed by counting whole rows stays behind over the opened
            // lines. `open=true` is the push, `sat=` the stand-in following.
            (Arg::Is("2:0"), "open=true under=2 sat=true"),
        ],
        // One run of the line (`pin=` sits between `under=` and these);
        // `sat=` cannot be true with nothing standing.
        plain: "sat=true lit=false",
    },
    // The left menu's rename gesture in the folded rail's section: a click
    // after the section went away and came back is an ordinary click
    // (`-away`). The run that armed nothing frames like `nav-peek`, so
    // `armed=` is the row's answer to the click and `collapsed=` / `box=`
    // what came of it.
    Verb {
        name: "nav-reclick",
        when: &[
            // A reading no one remote owns renames nothing over there: no
            // box, and the notice bar says so (`RepoPage.refuseRemoteRename`).
            (
                Arg::IsOn("remote:1:gone", "orphan"),
                "noticed=gone/main cannot be renamed away=false armed=true collapsed=true box=false",
            ),
            // So does one its remote fetches from no branch.
            (
                Arg::IsOn("remote:2:prs", "pull-refs"),
                " cannot be renamed away=false armed=true collapsed=true box=false",
            ),
        ],
        plain: "away=false armed=true collapsed=true box=true focused=true",
    },
    Verb {
        name: "nav-reclick-away",
        when: &[],
        plain: "away=true armed=false collapsed=true box=false",
    },
    // The same gesture on the open list by a hand's road: each press heard
    // by the window first, the click at the release where the row answers.
    // `pane=false`: a press on the details pane in between makes the click
    // back a first one; `armed=true box=true`: the next one names — a row
    // that did not claim its press before its release never would.
    Verb {
        name: "nav-reclick-elsewhere",
        when: &[],
        plain: "pane=false armed=true box=true",
    },
    // The same by the menu's `beginRename`: a box opens where its row is,
    // so a peeked row keeps the fold and what it was made for. `diff=`:
    // only the second verb has a file open to lose.
    Verb {
        name: "nav-peek-rename",
        when: &[],
        plain: "collapsed=true diff=false editing=branch:",
    },
    Verb {
        name: "diff-fold-by-rename",
        when: &[],
        plain: "collapsed=true diff=true editing=branch:",
    },
    // The row the box lands on, scrolled back into view (a section's last
    // rows and its first frame alike).
    Verb {
        name: "nav-rename-far",
        when: &[],
        plain: "shown=true box=true",
    },
    // The box walked away from with nothing typed, two ways — a pane with
    // no box frames like one that never opened it.
    Verb {
        name: "nav-rename-drop",
        when: &[(
            Arg::Is("fold"),
            "nav_drop how=fold collapsed=true box=false",
        )],
        plain: "nav_drop how=away collapsed=false box=false",
    },
    // The two name boxes a sidebar row opens, at the width the argument
    // dragged the pane to: the cut is the picture's; `focused=` / `shown=`
    // are not (a box nobody can type into frames like a waiting one).
    // `:away`: the row scrolled out of the view — far enough that the
    // box, drawn outside its list, hides by its own rule (`shown=false`),
    // and near enough that the delegate survives — on a list long enough
    // to scroll that row out (`--preset manytags`, the TAGS section).
    Verb {
        name: "nav-branch-box",
        when: &[(Arg::Ends(":away"), "open=true focused=true shown=false")],
        plain: "open=true focused=true shown=true",
    },
    Verb {
        name: "nav-rename-box",
        when: &[(Arg::Ends(":away"), "open=true focused=true shown=false")],
        plain: "open=true focused=true shown=true",
    },
    // A tag that was made. The write answers before the read that puts
    // the row in TAGS, so the barrier alone passes on an unchanged
    // sidebar; `at=` is the commit asked for, since a count alone passes
    // a tag left on HEAD. The plain claim spells the name, so the argument
    // is `v9.9-new` and nothing else; `total=4` is the default preset's
    // three tags and this one.
    Verb {
        name: "create-tag",
        when: &[(Arg::Ends(":box"), "create_tag box=true mode=tag")],
        plain: "create_tag tag=v9.9-new row=1 total=4 at=true",
    },
    // The field's third mode, on the same line; which mode it came up in
    // is the picture's (the empty box reads `Tag name`, in the `refTag`
    // frame).
    Verb {
        name: "nav-tag-box",
        when: &[],
        plain: "open=true focused=true shown=true",
    },
    // A jump to a match far down sends HEAD's row off, and its stand-in
    // must dim with the rows the search passed over — lit, it reads as a
    // match. `150` makes that jump on `deep` (HEAD row 0, first match row
    // 591); other runs still reach the line after the jump. No spaces in
    // the query: a registered line is replayed word by word.
    Verb {
        name: "find",
        when: &[(Arg::Is("150"), "pin=dim")],
        plain: "find_settled shift=",
    },
    // The search drawn, then scrolled: the scroll waits for the frame that
    // drew the search, or the run is `find` again. On `deep`, `5` scrolls
    // HEAD's row (no 5 in it) off the top.
    Verb {
        name: "find-scroll",
        when: &[(Arg::Is("5"), "find_scroll grabbed=true moved=true pin=dim")],
        plain: "find_scroll grabbed=true moved=true",
    },
    // A press elsewhere on the graph takes an empty box away and leaves a
    // typed one standing; the picture holds one state, and `shown=` says
    // which end of the card's fade it caught.
    Verb {
        name: "find-drop",
        when: &[(Arg::Is(""), "find_drop open=false shown=false")],
        plain: "find_drop open=true shown=true",
    },
    // The note under the find card once the typing stops: hex under the
    // hash floor has one, and so has a line nothing answers (`zzz`); a line
    // that finds something, or four hex characters, none (`head:4` types
    // HEAD's first four).
    Verb {
        name: "find-hint",
        when: &[
            (
                Arg::Is("head:4"),
                "find_hint stopped=true shown=false matches=1",
            ),
            (
                Arg::Is("zzz"),
                "find_hint stopped=true shown=true matches=0 query=zzz \
                 note=No results in the whole history",
            ),
            (
                Arg::OneOf(&["", "fix", "feat"]),
                "find_hint stopped=true shown=false",
            ),
        ],
        plain: "find_hint stopped=true shown=true",
    },
    // The note's press on a cut window (`--preset deep`, 2,000 of 2,100
    // loaded), the caret left in the box: the next step lands and the
    // search runs again — `root` names only the oldest commit, so it goes
    // there; `zzz` names none, and the note says the whole history is read.
    Verb {
        name: "find-further",
        when: &[(
            Arg::Is("zzz"),
            "focus=true truncated=false matches=0 at=0 note=No results in the whole history",
        )],
        plain: "focus=true truncated=false matches=1 at=1",
    },
    // The keystroke after the stop takes the note down, though the line is
    // still short of a hash. The run holds the typing from stopping again
    // (`FindBar.holdTyping`), so the line, read as the card stands at the
    // completion, and the picture are both of the note taken down.
    Verb {
        name: "find-hint-key",
        when: &[],
        plain: "find_hint_key before=true after=false stopped=false",
    },
    // The panel's own mark opening the find bar; the key opens the same
    // picture, so the press reaching the page from the mark is the line.
    Verb {
        name: "band-find",
        when: &[],
        plain: "band_find open=true",
    },
    Verb {
        name: "name-box-drop",
        when: &[(Arg::Has(":"), "name_drop box=true")],
        plain: "name_drop box=false",
    },
    // The folded rail's BRANCHES section held by its own row — a menu
    // raised on it, a name box open on it — and the hand then on the TAGS
    // cell: held, the section stays with the menu still standing for its
    // row (`door=kept`) or the box still open, and TAGS waits; let go
    // with the hand on TAGS, TAGS comes out at once. Nothing held, TAGS is
    // swapped in the turn the hand reaches it (`none`).
    Verb {
        name: "peek-hold",
        when: &[
            (
                Arg::Is("none"),
                "peek_hold how=none stage=swap peek=tag shown=true menu=false door=none edit=false",
            ),
            (
                Arg::Is("menu:released"),
                "peek_hold how=menu stage=released peek=tag shown=true menu=false door=gone edit=false",
            ),
            (
                Arg::Is("rename"),
                "peek_hold how=rename stage=held peek=branch shown=true menu=false door=none edit=true",
            ),
            (
                Arg::Is("rename:released"),
                "peek_hold how=rename stage=released peek=tag shown=true menu=false door=none edit=false",
            ),
        ],
        plain: "peek_hold how=menu stage=held peek=branch shown=true menu=true door=kept edit=false",
    },
];
