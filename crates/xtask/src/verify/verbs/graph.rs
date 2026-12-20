//! The graph's rows and the columns they sit in: the cards a row opens,
//! where it divides, the floors a drag stops at, and the end of what was
//! loaded.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    Verb {
        name: "details-failure",
        when: &[],
        plain: "details_failure loading=false said=Reading the commit failed",
    },
    // The perf driver's display contract, judged on its own lines and the
    // picture; the timings are `cargo xtask perf`'s (the cases it measures
    // are listed as 性能.md §ケース says). `--preset perf` is `deep` with a
    // changed file on top: `deep`'s empty commits fail the diff request.
    // `--preset perf-sequence` adds two revisions of a coloured Kotlin
    // file for `colour` / `diff-scroll` / `sequence` (two commits, twice).
    // `font-walk` is the calibration run's shape: offscreen the FreeType
    // database holds no fonts, so what the walk costs is read off
    // `cargo xtask perf`'s `font walk` line, never off a verify run.
    Verb {
        name: "perf",
        when: &[
            (Arg::Is("colour"), "perf_colour_frame elapsed_ms=*"),
            (
                Arg::Is("diff-scroll"),
                "perf_diff_scroll_frame visible=true",
            ),
            (Arg::Is("sequence"), "perf_operations count=4"),
            (
                Arg::Is("scroll-none"),
                "perf_complete selection=none details=false diff=false graph=true scrolled=true",
            ),
            (
                Arg::Is("none"),
                "perf_complete selection=none details=false diff=false graph=true scrolled=false",
            ),
            (
                Arg::Is("details"),
                "perf_complete selection=first details=true diff=false graph=true scrolled=false",
            ),
            (
                Arg::Is("diff"),
                "perf_complete selection=first details=true diff=true graph=false scrolled=false",
            ),
            // The last of the calibration run's three lines, said only
            // once the walk before it settled.
            (Arg::Is("font-walk"), "perf_font_walk_settled clock_ms=*"),
        ],
        plain: "perf_complete selection=first details=true diff=true graph=true scrolled=true",
    },
    // Committing what is staged over a tree that keeps the rest — the one
    // shape where the uncommitted row survives its own commit. `moved=` is
    // HEAD; `wipRow=true` is the row drawn again above where it went (a
    // graph walked a second time would be missing it from that frame).
    //
    // `during` is the write out and the picture not yet moved: the run's
    // git holds the commit until the app is on its way out
    // (`verify::run::slow_git_for`), so the line and the picture read the
    // same moment.
    Verb {
        name: "wip-commit-half",
        when: &[(
            Arg::Is("during"),
            "wip_half stage=during busy=true moved=false",
        )],
        plain: "wip_half stage=after busy=false moved=true wipRow=true",
    },
    // The card in overlay.png is the whole picture. `popups=` is the
    // window overlay's count when the mirror was refreshed for the shot,
    // so a blank overlay.png can only mean nothing was open — otherwise a
    // mirror refreshed over an empty overlay passes. Any verb whose
    // subject is a menu, dialog or tooltip can be judged this way.
    // `reset-menu` counts two: the submenu is a popup of its own.
    // `yield=true`: the window's frame is the scene's while the menu
    // stands (`WindowChrome.frameYielded`) — otherwise the platform takes
    // a press on the band's grab runs or the edges, and the menu stands
    // through the click meant to close it.
    // Under a stopped merge (`--preset others-merging`) the row the menu
    // stands on — `feature/clash`'s — keeps its eight history rows greyed
    // with the operation's reason: `Create branch here…`, cherry-pick,
    // revert, squash, drop, `rebase --interactive`, merge and rebase
    // (`greyed=`), and the reset card its three (`reset_greyed=`), its
    // title greying with them (`reset-menu` on the same preset). Which rows
    // grey and why is the menu type's (`menu/tests/lines.rs`), what the
    // rows read of it `tests/qml/tst_commitrowmenu.qml`'s; these two runs
    // are pictures.
    // The history rows read how the branch HEAD is on has the row's commit,
    // off the commits read for the graph (`merge_why=` / `rebase_why=` /
    // `pick_why=`, `GraphModel.commitStand`): on `--preset tags` the row
    // under HEAD is down a straight line — merge and rebase grey, saying the
    // branch has it, and the cherry-pick stays live, what git makes of it
    // being in the lines since —, while squash and drop on the row itself say
    // it is pushed; on `--preset rewrite-merge` `side` is past the merge,
    // where the rebase lays the branch again and stays live;
    // `feature/topic-a` and `origin/feature/remote-only` are off it.
    // `rebase_warning=` the warning a live rebase wears, read off the row as
    // drawn — the page's wiring included: topic's range holds pushed commits,
    // remote-only's HEAD's own alone.
    Verb {
        name: "commit-menu",
        when: &[
            (
                Arg::WithPreset("others-merging"),
                "greyed=8 reset_rows=3 reset_greyed=3",
            ),
            (
                Arg::WithPreset("tags"),
                "merge_why=in-history rebase_why=in-history pick_why= rebase_warning=false",
            ),
            (
                Arg::IsOn("side", "rewrite-merge"),
                "merge_why=in-history rebase_why= pick_why= rebase_warning=false",
            ),
            (
                Arg::Is("feature/topic-a"),
                "merge_why= rebase_why= pick_why= rebase_warning=true",
            ),
            (
                Arg::Is("origin/feature/remote-only"),
                "merge_why= rebase_why= pick_why= rebase_warning=false",
            ),
        ],
        plain: "overlay saved=true popups=1 yield=true",
    },
    Verb {
        name: "reset-menu",
        when: &[],
        plain: "overlay saved=true popups=2 yield=true",
    },
    // The menu's two nested cards (デザイン規約 §メニュー の入れ子),
    // judged as above. `branch-card` also proves a graph row offers what
    // its chip offers — the upstream rows of the branch the tree is on,
    // which its row is aimed at; an empty card takes its row with it,
    // leaving one popup.
    Verb {
        name: "branch-card",
        when: &[],
        plain: "overlay saved=true popups=2 yield=true",
    },
    Verb {
        name: "tag-card",
        when: &[],
        plain: "overlay saved=true popups=2 yield=true",
    },
    // The graph row's menu raised while a commit is still out (デザイン規約
    // §メニュー). A row that went is a row nobody can tell from one the
    // commit never had, so `same=` holds the count to the one the same row
    // gave with nothing running; `held=` is how many of them grey — every
    // one while the commit runs, none once it has landed, the menu still up.
    // Raised on the second stash as the first is popped — its graph row or
    // its left menu row — the menu stands again on that entry, by its
    // commit, one place up once the pop is read. Raised mid-rebase (`replay`), it
    // answers the commit's line: the rows stand on the tree as it was
    // asked, not on the rewrite's detached HEAD — and the branch they name
    // is the one the rebase holds while HEAD is on none, `named=main`.
    // Stood again on the replay stopped part-way (`replay-stop`, and the
    // left menu's `base` row in `replay-stop-ref`), the rows that move the
    // branch the stopped rebase holds stay, greyed for the operation — a
    // reason of their own, which `held=` leaves out (`nothing` where no row
    // is left to hold) —, still naming that branch: `stopped=` names them,
    // so one left live drops out of it, and none stands so while the replay
    // still runs (`replay`). Raised on
    // a worktree's conflicted file while the merge editor has it
    // (`conflict`), the conflict rows name the merge's two sides in the
    // colours they wear with nothing running — `main` the branch stood on.
    // Raised while a merge's commit is held by a hook (`merge`), MERGE_HEAD
    // standing and the tree read as MERGING, the rows still wait for the
    // command running: `why=wait`, not an operation stopped. Raised on
    // `origin/main` — its graph row's chip (`fetch`) or its left menu row
    // (`fetch-ref`) — as this window's fetch is asked, and that fetch moves
    // it, the menu stays up on where it is now (§hover「外乱で閉じない」),
    // its `push --delete` still leased to where it stood and greyed. The
    // chip's menu is HEAD's row's, whose cherry-pick, merge and rebase grey
    // for HEAD's own commit (`menu::line`'s `SameCommit`) and are no rows
    // the wait holds. The left menu opens on `origin/main` while it still
    // stands on HEAD's commit, so its merge and rebase stand greyed the same
    // way and go live once the fetch moves it; the cards it carries hold
    // the rest, so fewer rows wait than on the chip's menu. Raised on
    // `origin/feature/topic-a` while the delete of another remote branch,
    // `origin/feature/remote-only`, is out (`push`), no row waits: none of
    // them reads what that delete changes (`held=none`). Its own branch's
    // `push --delete` pressed on that menu behind the first (`push-twice`)
    // queues as the second write out, and both go, one after the other,
    // once git is let go: `queued=2`, each `gone`, the menu down with its
    // press and nothing running. Raised on `origin/main`'s left menu row
    // while `git remote add` is out (`remote`), the rows that read whose
    // the reading is wait — `pull` and `push --delete` —, and `switch`
    // (made at the commit the row shows) and `Create branch here…` stand:
    // `held=2/4`. A build whose `switch` waits for the remotes too reads
    // `held=3/4`.
    Verb {
        name: "menu-wait",
        when: &[
            (
                Arg::Is("remote"),
                "menu_wait stage=during same=true held=2/4 open=true",
            ),
            (
                Arg::Is("fetch"),
                "menu_wait stage=after same=true held=1/8 open=true waited=true moved=true withdrawn=push--delete",
            ),
            (
                Arg::Is("fetch-ref"),
                "menu_wait stage=after same=true held=1/6 open=true waited=true moved=true withdrawn=push--delete",
            ),
            (
                Arg::Is("merge"),
                "menu_wait stage=during same=true held=all open=true why=wait",
            ),
            (
                Arg::Is("push"),
                "menu_wait stage=during same=true held=none open=true",
            ),
            (
                Arg::Is("push-twice"),
                "menu_wait_twice held=none queued=2 first=gone second=gone open=false busy=0",
            ),
            (
                Arg::Is("conflict"),
                "menu_wait stage=during same=true held=all open=true ours=main theirs=feature/clash lit=ours",
            ),
            (
                Arg::OneOf(&["stash", "stash-ref"]),
                "menu_wait stage=after same=true held=none open=true was=1 at=0",
            ),
            (
                Arg::Is("replay"),
                "menu_wait stage=during same=true held=all open=true named=main stopped=none",
            ),
            (
                Arg::Is("replay-stop"),
                "menu_wait stage=after same=true held=nothing open=true named=main \
                 stopped=Createbranchhere…,cherry-pick,revert,squash,drop,rebase--interactive,merge,rebase",
            ),
            (
                Arg::Is("replay-stop-ref"),
                "menu_wait stage=after same=true held=none open=true named=main \
                 stopped=Createbranchhere…,merge,rebase",
            ),
            (
                Arg::Is("after"),
                "menu_wait stage=after same=true held=none open=true",
            ),
        ],
        plain: "menu_wait stage=during same=true held=all open=true",
    },
    // A menu raised with nothing running, and the repository changed under
    // it from outside (デザイン規約 §メニュー「今の内容」): the menu stays up
    // and stands on the tree as it is, keeping the rows it went up with
    // (`same=true`). The branch renamed, its rows say the new name; HEAD
    // taken off its branch, the rows that name it grey where they stand and
    // say to open the menu again; a tracked file written, the `--hard` row's
    // warning says it and the card grows to hold it whole, as one opened on
    // that tree stands. The rename made by the window's own write instead
    // (`written`), the menu stands on what it left once it has ended. What
    // reaches over there stays on what the menu went up with: a remote
    // branch moved (`remote-moved`, `far-moved`) or the upstream pointed
    // elsewhere (`upstream-moved`), the menu stays up and those rows grey,
    // naming the reading they showed (`kept=`). The branch the menu stands
    // on renamed outside (`renamed`, `renamed-ref`), the menu follows it to
    // its new name (`aimed=`) rather than close, the left menu's door with
    // it (`door=`). The upstream taken off
    // (`upstream-unset`), the BRANCH card's `Unset upstream` row — no chip
    // to fall back on — greys and keeps its words without the name. The
    // worktree whose WORKTREES row raised the menu taken off its branch
    // (`worktree-moved`), only the rows on that worktree stay live
    // (`live=`, `card=`): every other row was the branch's, which the row
    // no longer has out. That worktree removed (`worktree-removed`), no
    // row does: the branch is still there, but what was clicked is gone.
    // A branch the rules hide moved outside (`hidden-moved`), no row of the
    // graph changes, and the menu still follows what only that branch
    // reaches: its `rebase` warned, and no longer does (`warning=`). A file
    // row's menu follows the lists it was raised on (`staged`): one of its
    // two files staged outside, it stands on the one left (`counts=`); both,
    // it closes.
    Verb {
        name: "menu-follow",
        when: &[
            (
                Arg::Is("detach"),
                "menu_follow form=detach open=true same=true \
                 withdrawn=squash,drop,rebase--interactive,merge,rebase named= tip=again",
            ),
            (
                Arg::Is("detach-ref"),
                "menu_follow form=detach-ref open=true same=true withdrawn=merge,rebase named= tip=again",
            ),
            (
                Arg::Is("dirty"),
                "menu_follow form=dirty open=true same=true withdrawn=none named=main warning=true width=grew",
            ),
            (
                Arg::Is("written"),
                "menu_follow form=written open=true same=true withdrawn=none named=trunk",
            ),
            (
                Arg::Is("remote-moved"),
                "menu_follow form=remote-moved open=true same=true withdrawn=push--delete named=main tip=again",
            ),
            (
                Arg::Is("far-moved"),
                "menu_follow form=far-moved open=true same=true withdrawn=push,push--delete,Deleteboth \
                 named=main tip=again kept=origin/feature/mine",
            ),
            (
                Arg::Is("upstream-moved"),
                "menu_follow form=upstream-moved open=true same=true withdrawn=push,push--delete,Deleteboth \
                 named=main tip=again kept=origin/feature/mine",
            ),
            (
                Arg::Is("renamed"),
                "menu_follow form=renamed open=true same=true withdrawn=none named=main aimed=base-two",
            ),
            (
                Arg::Is("renamed-ref"),
                "menu_follow form=renamed-ref open=true same=true withdrawn=none named=main aimed=base-two door=true",
            ),
            (
                Arg::Is("upstream-unset"),
                "menu_follow form=upstream-unset open=true same=true withdrawn=Unsetupstream named=main tip=again",
            ),
            (
                Arg::Is("worktree-moved"),
                "menu_follow form=worktree-moved open=true same=true \
                 withdrawn=Createbranchhere…,switch,merge,rebase,push,branch-D named=main tip=again \
                 live=WORKTREE card=worktreeremove,Hidetopic \
                 links=false",
            ),
            (
                Arg::Is("hidden-moved"),
                "menu_follow form=hidden-moved open=true same=true withdrawn=none \
                 named=main warning=true,false",
            ),
            (
                Arg::Is("worktree-removed"),
                "menu_follow form=worktree-removed open=true same=true \
                 withdrawn=Createbranchhere…,switch,merge,rebase,push,branch-D named=main tip=again \
                 live=none card=none links=false",
            ),
            (
                Arg::Is("identity"),
                "menu_follow form=identity open=true same=true withdrawn=none named=main \
                 pick=live,no-identity",
            ),
            (
                Arg::Is("staged"),
                "menu_follow form=staged open=false same=true withdrawn=none counts=2,1",
            ),
        ],
        plain: "menu_follow form=rename open=true same=true withdrawn=none named=trunk",
    },
    // A commit whose graph walk git says nothing in. Inside the silence
    // budget the menu still waits on the reading behind the commit
    // (`held=all`, `reading=true`); past it the walk is told silent, the
    // reading answers without it and the menu stands live over the old
    // graph with the band's mark up (`after`); and a git that answers after
    // all lands the walk and takes the mark down (`landed`). `running=false`
    // throughout: the walk is a read nobody asked for, so the log shows no
    // row for it.
    Verb {
        name: "walk-silent",
        when: &[
            (
                Arg::Is("after"),
                "walk_silent menu=true held=none why=false busy=0 reading=false running=false \
                 silent=true stale=true",
            ),
            (
                Arg::Is("landed"),
                "walk_silent menu=true held=none why=false busy=0 reading=false running=false \
                 silent=false stale=false",
            ),
        ],
        plain: "walk_silent menu=true held=all why=true busy=0 reading=true running=false \
                silent=false stale=false",
    },
    // The delete that menu offers on its first level, run to git's answer.
    // The menu stays up for a refusal (the plain delete's `onHeld` in
    // `BranchDeleteRow`), so what is judged is the menu going once none
    // came — `was=true` that it stood at the press; `code=` tells a
    // landing (still `branch --delete`) from a refusal (turned
    // `branch -D`).
    Verb {
        name: "delete-branch-chip",
        when: &[],
        plain: "chip_delete branch=base row=-1 code=branch --delete was=true menu=false",
    },
    // The card a chip unfolds into must cover the chip. It sits at the
    // chip's near edge with rows measured to their names, so a chip with
    // a `+N` and a fan is wider and its end shows past the card by a few
    // pixels. `covers=` reads the two boxes, the chip as it stands once
    // its sheets are down.
    Verb {
        name: "ref-list",
        when: &[],
        plain: "covers=true",
    },
    // The same card after a fetch, where a tag's readings are known. A
    // tag standing apart from the right reading opens on the line saying
    // so (`RowHoverHost.mateOf`) — `apart=` names which records, `says=`
    // the words, naming who decides. Row 0 of `tags` holds the copy here
    // of `v1.5`, moved off origin's commit; row 1 holds origin's own
    // reading of it, which is never apart, beside `v1.0`, which agrees.
    // `<row>:<tag>` reads that one tag's line (`tagremotes`, origin silent
    // on the `v3` names): on HEAD's row the copy here of `v3.1-moved`, off
    // the commit fork and mirror agree on, and mirror's reading of
    // `v3.2-split`; a row down, the copy here of `v3.2-split` — fork and
    // mirror disagree, so every reading says so.
    Verb {
        name: "fetch-ref-list",
        when: &[
            (
                Arg::Is("0:v3.1-moved"),
                "row=0 tag=v3.1-moved held=true says=Differs from fork, mirror",
            ),
            (
                Arg::Is("0:v3.2-split"),
                "row=0 tag=v3.2-split held=true says=Remotes disagree",
            ),
            (
                Arg::Is("1:v3.2-split"),
                "row=1 tag=v3.2-split held=true says=Remotes disagree",
            ),
            (Arg::Is("0"), "row=0 apart=v1.5 says=Differs from origin"),
            (Arg::Is("1"), "row=1 apart= says="),
        ],
        plain: "fetch_ref_list row=*",
    },
    // The same card from the stand-in for a HEAD scrolled off, which asks
    // for it itself: `on=` is the card landing on the stand-in's chip, not
    // a row's — the one that takes its sheets down and keeps its ground lit.
    Verb {
        name: "graph-head-list",
        // `click` presses the card's first row = the stand-in's press: its
        // row comes on screen and is read, card and stand-in gone, and the
        // rows under the hand are told the gesture is not theirs (a
        // double-click's second press lands there). `held=`: the row that
        // came under the still hand opens nothing on its chip.
        when: &[(
            Arg::Is("click"),
            "list=false landed=true pin=false hushed=true held=true",
        )],
        plain: "shown=true list=true on=true covers=true",
    },
    // The pointer resting on one of that card's rows. `nowhere=` pins the
    // aim to a row with nowhere to go: the others differ by name colour
    // too, and the one-shade wash is all that row has.
    Verb {
        name: "ref-list-lit",
        when: &[],
        plain: "list=true lit=true nowhere=true",
    },
    // A held click in that list moves the choice alone: the commit read
    // stays, two rows draw themselves chosen, and the card stays up.
    Verb {
        name: "ref-list-choose",
        when: &[],
        plain: "chosen=2 lit=2 read=true list=true",
    },
    // The name a row of that list opens under itself, pressed: the card
    // goes, the graph lights that name's commit, and the rows under the
    // card are told the gesture is not theirs (a double-click's second
    // press lands on them).
    Verb {
        name: "ref-list-follow",
        when: &[],
        plain: "followed=true list=false landed=true hushed=true",
    },
    // And the pointer resting on it: the band is drawn under that line,
    // read off the chip, with the card still up.
    Verb {
        name: "ref-list-follow-lit",
        when: &[],
        plain: "list=true aimed=true",
    },
    // A double-click on a row of that list naming a branch another
    // worktree has out: the tab stands in that worktree, as the graph
    // row's own double-click does. `list=false` is the half a row turning
    // the press away fails on, since the card stays up.
    Verb {
        name: "ref-list-held",
        when: &[],
        plain: "ref_list_held stood=true list=false",
    },
    // A double-click on a worktree with no branch whose name a branch
    // already has (`--preset worktree-taken`) — its row in that list, or
    // the graph row whose name it is: the card goes and the bar over the
    // graph asks for another name — not the row's own name box —, its box
    // holding the worktree's folder name selected whole and turned down,
    // the pill shut, the bar keeping its accent, and its two lines saying
    // the worktree has no branch and asking for the name. `marks=` is the
    // mark ahead of that worktree's name: the house for the repository's
    // own, reached from a linked one (`--preset worktree-loose`).
    Verb {
        name: "worktree-branch",
        when: &[(
            Arg::WithPreset("worktree-loose"),
            "list=false ask=true typing=true box=false held=true selected=true refused=true \
             answerable=false neutral=true marks=home heading=trunk has no branch \
             line=Enter a name for the branch to use in trunk.",
        )],
        plain: "list=false ask=true typing=true box=false held=true selected=true refused=true \
                answerable=false neutral=true marks=tree heading=spike has no branch \
                line=Enter a name for the branch to use in spike.",
    },
    // …and the branch it clashed with deleted from outside while the
    // question stands: the box comes off its refusal and the pill opens,
    // nothing typed.
    Verb {
        name: "worktree-branch-cleared",
        when: &[],
        plain: "list=false ask=true typing=true box=false held=true selected=true refused=false \
                answerable=true neutral=true marks=tree heading=spike has no branch \
                line=Enter a name for the branch to use in spike.",
    },
    // …or the worktree switched to a branch of its own outside: the
    // heading names that branch, and the box stays as it was, still asking
    // for a new branch's name.
    Verb {
        name: "worktree-branch-branched",
        when: &[],
        plain: "list=false ask=true typing=true box=false held=true selected=true refused=true \
                answerable=false neutral=true marks=tree,branch heading=spike is on spike-own \
                line=Enter a name for the branch to use in spike.",
    },
    // …or the worktree removed outside: the question is put away and the
    // notice says so, in `warning`.
    Verb {
        name: "worktree-branch-gone",
        when: &[],
        plain: "worktree_branch_gone ask=false write_notice open=true clears=true why=true tone=warning \
                log=false wrong=false said=spike is gone mark=true place= \
                says=Create the worktree again if you still need it.",
    },
    // …and the move: the double-click itself where the name is free, or
    // the name typed into that question and entered — the tab stands in
    // that worktree, on the branch named, the question down. `:busy` is the
    // press under this window's held commit, a new branch's door here
    // waiting for it (`waits=true`): the branch is the other worktree's, so
    // the box takes the name. Two rows are two presses in one turn
    // (`asks=2`), the second landing: the first one's stand goes before it
    // and leaves it owed.
    Verb {
        name: "worktree-branch-go",
        when: &[
            (
                Arg::Ends(":busy"),
                "worktree_branch_went asks=1 waits=true stood=true named=true ask=false blocked=false",
            ),
            (
                Arg::Has(","),
                "worktree_branch_went asks=2 waits=false stood=true named=true ask=false blocked=false",
            ),
        ],
        plain: "worktree_branch_went asks=1 waits=false stood=true named=true ask=false blocked=false",
    },
    // The same unasked under the held commit, then a press back on the
    // worktree left, whose door the commit holds, and a road on to the third
    // in that turn: the press is spent on the way (`owed=false`), the
    // worktree passed by on no branch (`made=false`).
    Verb {
        name: "worktree-branch-spent",
        when: &[],
        plain: "worktree_branch_spent waits=true stood=true owed=false made=false ask=false",
    },
    // …but a worktree an operation stopped in — a rebase keeping its branch
    // (`--preset worktree-places`), a cherry-pick on no branch whose folder's
    // name is taken (`--preset worktree-picking`) — is only entered: the tab
    // stands there, the operation read in and its ways out in front, nothing
    // asked and no branch made.
    Verb {
        name: "worktree-branch-stopped",
        when: &[],
        plain: "worktree_branch_went asks=1 waits=false stood=true named=false ask=false blocked=true wip=true \
                branch= where=*",
    },
    // A double-click on a row that leads to no branch: the bar over the
    // graph asks for the name of a branch to make there and switch to, no
    // name box open on the row, its box empty and the pill shut until a
    // name is typed, the bar in its accent and the row pressed marked, the
    // heading naming that commit by its id (the heading last: the id is
    // the fixture's).
    Verb {
        name: "commit-branch",
        when: &[],
        plain: "ask=true typing=true box=false typed= refused=false tip=false why= answerable=false neutral=true \
                marked=true named=true line=Enter a name for the branch. \
                heading=Switch to a new branch at *",
    },
    // …and a name typed into it and entered: the question as the Enter
    // found it, then HEAD on that commit, on the branch named, the
    // question down.
    Verb {
        name: "commit-branch-go",
        when: &[(
            Arg::Is("2=from-readme"),
            "commit_branch_went ask=false at=true branch=from-readme",
        )],
        plain: "commit_branch_went ask=false at=true branch=*",
    },
    // …and a name the box turns down (`main`, a branch already there): the
    // frame says so and the tooltip says why, the pill shut.
    Verb {
        name: "commit-branch-refused",
        when: &[],
        plain: "ask=true typing=true box=false typed=main refused=true tip=true \
                why=Branch already exists answerable=false neutral=true",
    },
    // Naming a branch off the top row, claimed for the barrier every write
    // verb passes through (`AutoActDriver.writeBarrier`): whether it waited
    // on its own write. `mine=false` is a barrier that went back to
    // counting writes — a count also moves for the opening and interval
    // fetches, so a run could pass on somebody else's answer and photograph
    // the page before its own write ran. `settled=`: everything that write
    // invalidated was read again and published before drawing.
    Verb {
        name: "name-branch",
        when: &[],
        plain: "write_barrier mine=true settled=true",
    },
    // The pointer resting on the note a cut message puts out. The rule
    // under the words takes the words' colour, so `lit=` alone passes;
    // `word=` pins the step — this note alone rests at `textMuted`, where
    // following the words moves half the step it makes elsewhere. The hex
    // is `textSecondary`'s value; move the token and this line moves too.
    Verb {
        name: "card-note-lit",
        when: &[],
        plain: "card_note lit=true word=#94a3b8",
    },
    // The card stays away while a menu is up: `menu=true` says there was
    // something for it to be behind. Paired with `row-card`, which proves
    // the same input opens it.
    Verb {
        name: "menu-hover",
        when: &[],
        plain: "menu_hover menu=true card=false",
    },
    // The chip's stacked list and a standing menu: a graph row's keeps it
    // from coming out (`behind`) and takes one already out down (`under`);
    // the menu raised on its own row holds it once the hand has left the
    // chip (`own`, read after the list's beat — `list-menu` reads at once,
    // while the chip still asks for it), and keeps it from the hand on
    // another chip (`swap`: the list is the menu's, `kept=`). `behind` is
    // paired with `ref-list`, which proves the same ask opens it.
    Verb {
        name: "menu-list",
        when: &[
            (Arg::Is("own"), "menu=true list=true raised=refList"),
            (
                Arg::Is("swap"),
                "menu=true list=true raised=refList kept=true",
            ),
        ],
        plain: "menu=true list=false raised=graph",
    },
    // The card of a row's message. `lit=`: the card takes the pointer off
    // the row as the hand walks in, and a row gone dark leaves nothing on
    // screen saying which commit the message is of.
    Verb {
        name: "row-card",
        when: &[],
        plain: "row_card open=true lit=true",
    },
    // HEAD's row card taken down by a menu raised on its row (a blocker:
    // a dismissal) under a hand that never left: nothing comes back while
    // it stays; a tremor is the hand's own move, lifting the latch, and the
    // card comes back after the rest — not in the tremor's own turn.
    Verb {
        name: "card-latch",
        when: &[
            (
                Arg::Is("card"),
                "card_latch stage=card card=true menu=false latched=false",
            ),
            (
                Arg::Is("menu"),
                "card_latch stage=menu card=false menu=true latched=true",
            ),
            (
                Arg::Is("dismissed"),
                "card_latch stage=dismissed card=false menu=false latched=true",
            ),
        ],
        plain: "card_latch stage=back card=true menu=false latched=false tremor_card=false",
    },
    // HEAD's row card with the hand inside it, and the row rewritten in
    // place under it by the commit the run makes: the card's commit is a
    // row down, the reread no reader's doing, and the card stays
    // (デザイン規約 §hover のツールチップ「外乱では閉じない」).
    Verb {
        name: "card-rewrite",
        when: &[(
            Arg::Is("inside"),
            "card_rewrite stage=inside card=true moved=false",
        )],
        plain: "card_rewrite stage=rewritten card=true moved=true",
    },
    // The hand walks into that card and back to its row, and the card
    // stays (`HoverSeat.point`).
    // `held=` is the claim: the hold is back in the same turn as the
    // return, the only way it beats `hoverKeepMs`. `moved=` is a guard for
    // a seat worked out from something a run can move: today the seat
    // comes off `MouseArea.mouseX`, which a headless run cannot write
    // (verify-ui §hover の絵の撮り方), so the card cannot slide here.
    Verb {
        name: "row-card-return",
        when: &[],
        plain: "row_card_return held=true open=true moved=false oid=true",
    },
    // The note under a cut message, pressed. `picked=` is the claim: the
    // press lands on the commit the card was of, whatever row the page
    // had before.
    Verb {
        name: "card-message",
        when: &[],
        plain: "card_message open=false picked=true mark=true shown=true",
    },
    // The same walk carried on to Escape. `took=`: the mark going is this
    // page's doing only if this page answered the key.
    Verb {
        name: "card-message-esc",
        when: &[],
        plain: "card_message_esc mark=false took=true picked=true",
    },
    // The card's words taken from the air around them — padding band,
    // line step, room beside a short line (規約 §hover のツールチップ).
    // This card has several lines and a badge row; a one-sentence card
    // proves only the padding. `all=` as in verbs.md §面の掃き; `open=`
    // fails a card that never came up.
    Verb {
        name: "card-sweep",
        when: &[],
        plain: "card_sweep all=true caret=true hand=true open=true",
    },
    // Where a graph row divides into the chip's half and the commit's.
    // The run carries the point asked with the card that came out and is
    // judged on the two agreeing, and on the other card being shut.
    Verb {
        name: "row-part",
        when: &[],
        plain: "agrees=true",
    },
    // The chip's list once the hand has left the stretch of the chip
    // column its card leaves bare: for no row (`off` — the list goes),
    // back within the beat (`back` — held, not laid out again), or onto
    // another row's chip column (its number — the list stands there).
    // `covered=false` holds the run to that stretch: a card over the
    // point takes the hand itself and says nothing about the row.
    Verb {
        name: "ref-list-leave",
        when: &[
            (
                Arg::Ends(":off"),
                "ref_list_leave to=off covered=false list=false",
            ),
            (
                Arg::Ends(":back"),
                "ref_list_leave to=back covered=false list=true on=true same=true",
            ),
            (
                Arg::Ends(":menu"),
                "ref_list_leave to=menu covered=false list=true on=true",
            ),
        ],
        plain: "covered=false list=true on=true",
    },
    // `list-menu` (below) names one of the stacked names: the row's menu
    // aimed at the name under the press. `list=`: the card pressed on
    // still stands under the menu. `branch=` / `tag=`: which card the
    // naming brought up — the stacked list's tag row must swap them over.
    //
    // The chip's own entrance raises the row's menu aimed at that name —
    // no second menu on the chip's side (デザイン規約 §グラフ行の右クリック);
    // `ref=false` is the ref menu staying away. A window checks the aim:
    // the press reaches `CommitMenuState.standRow` with the chip's name
    // and the tree's branch (the drawing is `tst_commitrowmenu.qml`, the
    // answer core's `menu::lines`). The two lines are the two aims — a name
    // the tree is not on, and the one it is; neither stands for the
    // other — one alone passes a press that always hands the same name.
    // A run naming no branch aims at an empty name, which the graph never
    // draws, and shows nothing `chip-menu feature/topic-a` does not.
    Verb {
        name: "chip-menu",
        when: &[],
        plain: "chip_menu ref=false commit=true switch=true",
    },
    Verb {
        name: "chip-menu-current",
        when: &[],
        plain: "chip_menu ref=false commit=true switch=false",
    },
    Verb {
        name: "list-menu",
        // On `worktrees` only rows naming a worktree are pressed — row 1
        // stacks a branch another worktree holds (`1:0`) over a worktree
        // with no branch (`1:1`), and both bring up the WORKTREE card. A line
        // pressing that preset's tag (row 3) needs a row of its own above
        // this one.
        when: &[
            (
                Arg::WithPreset("worktrees"),
                "list_menu list=true menu=true worktree=true",
            ),
            (
                Arg::Is("1:1"),
                "list_menu list=true menu=true worktree=false branch=false tag=true",
            ),
        ],
        plain: "list_menu list=true menu=true",
    },
    // Several commits held at once, by Ctrl and by Shift. The completion
    // owns the tally (the run finishes only once the page holds as many
    // as it pressed and that many rows are lit); this line is the rest: a
    // held press moves the choice alone, and three lit rows say nothing
    // of which one the right pane describes. `spare=0`: the list stands
    // as tall as it holds, its own top margin counted — counted from the
    // rows alone it scrolls two pixels to reach nothing.
    // `:committed`, a commit made outside under the choice: the pass that
    // draws it leaves the graph's current row on the one pressed last
    // (`current=true`) and the choice whole (`chosen=3`), and the arrow
    // goes on from there (`stepped=true`).
    Verb {
        name: "graph-choose",
        when: &[(
            Arg::Ends(":committed"),
            "chosen_committed current=true chosen=3 stepped=true",
        )],
        plain: "read=true wip=false spare=0",
    },
    // `:saved`, a range measured from the working tree's own row and a file
    // saved outside under it: the right pane is on the choice
    // (`wip=false`) and one of its commits is being read (`read=true`), so
    // the status leaves the graph's current row on the one pressed
    // (`current=true`); the next Shift press measures from the tree's row
    // again, every commit down to it (`of=5`) held and lit.
    // `:across`, a range measured from a worktree's row in mid-graph, and
    // the Shift presses after it on both its sides: each holds the commits
    // between that row and the press and nothing of the side it came from
    // (`across=2 again=2 of=2`), past the press that leaves one commit
    // held too (`beside=1`). A Ctrl click that leaves one held
    // (`left=1`) is measured from all the same: a Shift press on that one
    // takes the row let go back in (`back=2`).
    // `:jumped`, a jump under a range and a Shift press past it: the range
    // is measured from the commit jumped to, not from the row the first one
    // was (`jumped=3 of=3`). After a jump to a commit the graph draws no
    // row for, the press takes its own row alone and reads it (`alone=1`).
    Verb {
        name: "graph-choose-range",
        when: &[
            (
                Arg::Ends(":saved"),
                "chosen_saved wip=false read=true current=true chosen=5 lit=5 of=5",
            ),
            (
                Arg::Ends(":across"),
                "chosen_across across=2 beside=1 again=2 left=1 back=2 lit=2 of=2",
            ),
            (
                Arg::Ends(":jumped"),
                "chosen_jumped jumped=3 of=3 alone=1 lit=1 read=true",
            ),
        ],
        plain: "read=true wip=false spare=0",
    },
    // The list's row cuts its summary to a line; the card its rest opens
    // holds nothing back and offers no way out of itself. `lit=` is the
    // band the row keeps under the card, which takes the pointer off it.
    // At the window's wall the card does stop — past it, it would cover
    // the pane it came from — so `7:8:11` drops `held=` and keeps the rest.
    Verb {
        name: "graph-choose-said",
        when: &[(Arg::Is("7:8:11"), "open=true door=false lit=true")],
        plain: "open=true door=false lit=true held=false",
    },
    // The row's words, reached from every corner of its air. `hand=` as in
    // verbs.md §面の掃き.
    Verb {
        name: "graph-choose-sweep",
        when: &[],
        plain: "all=true caret=true hand=true",
    },
    // A row of the merged file list opens each chosen commit's own patch
    // of that file, one band after another: `bands=2` because two of the
    // three touched it, where a diff across the span would be one block
    // carrying the work of a commit not chosen.
    // On `modes` the three chosen commits all touch `hook.sh`, two of them
    // its mode alone or beside a line: each band says its own mode change
    // (the app's `DiffLineCell`). The bands run oldest first, so the first
    // is the one that made it executable.
    Verb {
        name: "graph-choose-diff",
        when: &[(
            Arg::WithPreset("modes"),
            "bands=3 chosen=3 path=hook.sh modes=2 \
             mode=File mode changed · 100644 (not executable) → 100755 (executable)",
        )],
        plain: "bands=2 chosen=3",
    },
    // Toggling a row out of the choice and back quickly is two presses at
    // one spot, which the area hands over as a double-click, modifier and
    // all (the app's `presses::double`) — and the plain double-click is `switch`.
    // `led=false` is the row's own answer (the write lands ticks later);
    // `movable=true` keeps it from being vacuous; `naming=false`: the
    // spaced second click opens a name box, and building a choice is not
    // naming.
    Verb {
        name: "graph-choose-dbl",
        when: &[],
        plain: "led=false movable=true naming=false",
    },
    // A commit taken back out of the held list. Of two presses on a row
    // only the second is the drop hand's: `takes=false kept=3` is the plain
    // one left to the hands under it, whose click moves the graph and
    // nothing held (a smaller choice would mean a plain click dropped).
    // `hand=true`: the run enters the row's function, so an area taken
    // out, disabled or shrunk would still pass.
    Verb {
        name: "graph-choose-drop",
        when: &[],
        plain: "takes=false kept=3 dropped=true hand=true chosen=2 lit=2",
    },
    // A plain click on a held commit finds it on the graph: from out of
    // sight (`away=true`) it dashes there (`dashed=true`, the rows answering
    // for where it lands while it flies: `aimed=true`) and lands in the
    // middle (`first=center`), and a second click with it on screen moves
    // nothing (`second=in`). What is held, the row the arrows step from and
    // the commit being read stay. `hands=true`: the run enters the hands'
    // functions, so a pad that stopped tapping or an area gone would still
    // pass.
    Verb {
        name: "graph-choose-show",
        when: &[],
        plain: "away=true dashed=true aimed=true first=center second=in chosen=3 current=true read=true \
                hands=true",
    },
    // The same click with the stacked diff over the graph: the diff that
    // stood (`open=true`) closes and the graph comes back with the row on
    // it, the choice and the commit being read as they were.
    Verb {
        name: "graph-choose-show-diff",
        when: &[],
        plain: "open=true closed=true graph=true shown=true chosen=3 read=true",
    },
    // The rename gesture's two clicks, at the row and (`graph-reclick-list`)
    // at the card its chip unfolds into. `armed=` and `box=` are read as
    // one because the box is what the wait turns into. `list=false`: the
    // card stood on the column the box opens in, and left up covers it.
    Verb {
        name: "graph-reclick",
        when: &[
            // The chip of a reading no one remote owns renames nothing over
            // there: no box, and the notice bar says so
            // (`RepoPage.refuseRemoteRename`).
            (
                Arg::IsOn("4", "orphan"),
                "noticed=gone/main cannot be renamed armed=true box=false",
            ),
        ],
        plain: "armed=true box=true",
    },
    // Carried through to git. The name lands whichever way the box
    // opened, so the write says nothing about the gesture: the same two.
    Verb {
        name: "graph-rename",
        when: &[],
        plain: "armed=true box=true",
    },
    // The same box, read for where it stands and what takes the presses
    // around it. A rename ends where the chip ended with its head inside
    // the column (`right`; a column-wide box says `full`), keeps its head
    // at the column's once it outgrows the column (`head`), and stops at
    // the row's far edge less the cards' cap (`capped`). `hits=` asks the
    // row's area and the lane strip about a press left of the box, on it
    // and past it; `rest_left=` is what a rest beside it opens. A box
    // opened on the name holds it selected, one holding what was typed
    // does not. `longnames`' branch is longer than the column; a name
    // holding `past-the-reach` is typed long enough to pass the pane; `/0`
    // squeezes the lanes so their strip stands over the box's far part.
    Verb {
        name: "graph-rename-fit",
        when: &[
            (
                Arg::Has("past-the-reach"),
                "armed=true box=true mode=rename hits=row/box/row rest_left=none stands=capped selected=false",
            ),
            (
                Arg::Has(":/0:"),
                "armed=true box=true mode=rename hits=row/box/row rest_left=none stands=head selected=false \
                 strip=true",
            ),
            (
                Arg::WithPreset("longnames"),
                "armed=true box=true mode=rename hits=row/box/row rest_left=none stands=head selected=true",
            ),
            (
                Arg::Is("0"),
                "armed=true box=true mode=rename hits=row/box/row rest_left=none stands=right selected=true",
            ),
        ],
        plain: "armed=true box=true mode=rename hits=row/box/row rest_left=none",
    },
    Verb {
        name: "graph-reclick-list",
        when: &[],
        plain: "armed=true box=true list=false",
    },
    // The same clicks through the strip over the lane column, up wherever
    // the lanes overflow it; a strip keeping its presses kills the gesture
    // between the two dividers. `strip=` says it was up — with the lanes
    // inside their column there is nothing to prove.
    Verb {
        name: "graph-reclick-lanes",
        when: &[],
        plain: "strip=true armed=true box=true",
    },
    // The same clicks with the pointer rested on the chip, so the card's
    // rest runs under the wait. The screen holds still in that beat:
    // `list=` and `card=` say nothing opened before the box.
    Verb {
        name: "graph-reclick-still",
        when: &[],
        plain: "armed=true box=true list=false card=false",
    },
    // The mark the chip wears while the second click waits out its
    // window. The run holds the wait past its window
    // (`ReclickGesture.holdWait`), so the line and the picture are both of
    // the wait; `mark=` is the chip's own answer.
    Verb {
        name: "graph-reclick-mark",
        when: &[],
        plain: "armed=true mark=true box=false",
    },
    // Every way out of the name box, one route per run. `armed=false`: a
    // wait left running after the box is walked away from reopens it a
    // window later.
    Verb {
        name: "rename-box-out",
        when: &[
            // The one route the box survives: something has been typed
            // into it, and a press elsewhere is not worth losing that.
            (Arg::Is("typed-away"), "box=true armed=false"),
        ],
        plain: "box=false armed=false",
    },
    // The two clicks at one spot but on two surfaces: the row, then the
    // card its chip opened into on the rest between. With a memory per
    // surface the second click reads as a first and the gesture does
    // nothing.
    Verb {
        name: "graph-reclick-across",
        when: &[],
        plain: "armed=true box=true list=false",
    },
    // Something between the two clicks: a press on the details pane through
    // the window's own watcher (`pane=`), then a step down the history and
    // back (`step=`). Both false: back on the row, one click is a first
    // one; `armed=true box=true`: the next one names, so the gesture is alive.
    Verb {
        name: "graph-reclick-elsewhere",
        when: &[],
        plain: "pane=false step=false armed=true box=true",
    },
    // The history scrolled away under the wait. The clicked row is pooled
    // by the scroll, so a wait carried by the row goes down with it; the
    // box that opens has to be brought back into sight (`shown=true`) — a
    // name changing off screen is one nobody agreed to.
    Verb {
        name: "graph-reclick-scrolled",
        when: &[],
        plain: "armed=true box=true list=false card=false mode=rename kind=branch typed=main branch=main shown=true",
    },
    // The graph column pulled past its floor must clamp on it exactly: the
    // message tick against lane 0's co-author badge without touching it
    // (GraphPane.graphColWMin). The number is the token arithmetic — it
    // moves only when those tokens do.
    Verb {
        name: "graph-min",
        when: &[],
        plain: "graph_min w=21 min=21",
    },
    // A drag carried past one of a divider's bounds. `line=` rides with
    // the refusal: the boundary still moves the other way, and one that
    // withdrew its line answers a different question (`graph-divider`'s
    // squeezed half). `line=` is whichever divider has the hand, so one
    // line serves every argument.
    Verb {
        name: "divider-refuse",
        when: &[],
        plain: "divider_refuse refuses=true line=true",
    },
    // A double-click on a boundary: the boundary laid out where the run
    // works the rule out for itself — a first launch's size scaled to the
    // window, held to the floor. Widths are no proof on their own: the
    // floors and the chips are measured off the OS's fonts.
    Verb {
        name: "divider-double",
        when: &[],
        plain: "fits=true",
    },
    // The pointer resting on the graph divider: every highlight ground on
    // screen (the selection's, and the pointer's wash on the row under the
    // hand) draws the line again over itself. `grounds=2` is the run
    // standing the hand off the selected row, `ruled=2` both drawing the
    // line — a line drawn nowhere reads 0. `pin` is the same over HEAD's
    // stand-in wearing the selection, `pin-lit` wearing the pointer's wash.
    Verb {
        name: "graph-divider",
        when: &[
            (
                Arg::Is("pin"),
                "graph_divider_pin shown=true ruled=true line=true picked=true",
            ),
            (
                Arg::Is("pin-lit"),
                "graph_divider_pin shown=true ruled=true line=true picked=false lit=true",
            ),
        ],
        plain: "grounds=2 ruled=2",
    },
    // The end of what was loaded differs from the end of history by one
    // footer line. `shown=` is the footer's own visible, next to the
    // model's answer — only neighbours are caught in one substring.
    Verb {
        name: "graph-tail",
        when: &[],
        plain: "graph_tail truncated=true shown=true",
    },
    // The press on that footer. `waiting=` is the ring, gone before the
    // shot. `restarted=` / `held=`: the rows arrived under the ones being
    // read — restarting the stream lands the same count. The preset's
    // 2100 commits end within one step of 500 past a window of 2000, so
    // `truncated=false`.
    Verb {
        name: "graph-tail-more",
        when: &[],
        plain: "graph_tail_more taken=true waiting=true restarted=false held=true truncated=false",
    },
    // The dotted edges under the uncommitted row, in the tokens the
    // delegate paints from (uppercase = dashed). Under `--preset
    // conflict` a merge stands, so the row leashes HEAD and the side
    // being brought in: two lanes, both dotted.
    Verb {
        name: "wip-lanes",
        when: &[],
        plain: "wip_lanes geometry=O0.0;O1.1",
    },
    // The lanes' sideways bar: out while the hand is in the pane, gone
    // when it leaves, at full ink only once the lanes have been sent
    // (`GraphLaneBar.qml`). `overflow=` beside
    // them tells lanes that already fit (bar rightly absent, nothing
    // proven) from the half where it went away.
    Verb {
        name: "graph-bar",
        when: &[],
        plain: "graph_bar shown=true ink=1",
    },
    Verb {
        name: "graph-bar-away",
        when: &[],
        plain: "graph_bar shown=false",
    },
    // A commit clicked, stepped onto or jumped to whose node lies past the
    // lane column's edge dashes the lanes to it: lane 0 back to rest, the
    // farthest lane out to the end. `*_was=false` says each one had a node
    // to bring on, `*_dashes=true` that its landing was drawn, not jumped; the
    // argument (`lanes`, `keys`, `right`, `menukey`, `jump`, `chosen`,
    // `find`) only changes which input lands on the row.
    Verb {
        name: "graph-node-reveal",
        when: &[],
        plain: "near_was=false near_dashes=true near_shown=true near_x=0 \
                far_was=false far_dashes=true far_shown=true at_end=true",
    },
    // Which column the middle click landed in: lanes carried sideways,
    // or (`message`) left where they were. The argument picks the half.
    Verb {
        name: "middle-scroll",
        when: &[(Arg::Is("message"), "middle_scroll lanes=false x=0")],
        plain: "middle_scroll lanes=true",
    },
    // How the gesture ends: a drift that stays against one that ends with
    // the hand, and a hand still inside the dead zone against one that
    // never asked. The argument picks the half.
    Verb {
        name: "middle-scroll-exit",
        when: &[(
            Arg::Is("click"),
            "middle_scroll_exit case=click travelled=false scrolling=true sent=false",
        )],
        plain: "middle_scroll_exit case=held travelled=true scrolling=false sent=true",
    },
    // A chip's list with the hand inside it (or still on the chip), and
    // what it stands for changed by one of the tab's own writes landing —
    // no reader's doing (デザイン規約 §hover のツールチップ「外乱では閉じない」).
    // A row rewritten to the commit the run makes, or amended, leaves the
    // list's commit without its names or out of the graph, and the
    // stand-in standing for HEAD's new commit is another chip: the list
    // goes. A branch made on HEAD — the hand inside the list or on the
    // chip — or one made while a menu held the ask back, has it say the
    // names as they are now (`names=1` more).
    Verb {
        name: "list-reread",
        when: &[
            (
                Arg::OneOf(&["row:commit", "row:amend"]),
                "list=false names=- moved=true",
            ),
            (Arg::Is("pin:amend"), "stage=after list=false names=-"),
        ],
        plain: "stage=after list=true names=1 moved=false",
    },
    // A read under the left menu's open row, the hand in its lines: a tag
    // written in between the top of the list and the row is taken back by
    // the scroll — the row stays under the hand, open; a branch written in
    // above a list too short to scroll moves the row down as the read's,
    // and it stays open, the hand held; its own branch deleted takes the
    // lines with it (デザイン規約 §hover のツールチップ「外乱では閉じない」).
    Verb {
        name: "nav-reread",
        when: &[
            (
                Arg::Is("short"),
                "nav_reread how=short open=true kept=false still=true",
            ),
            (Arg::Is("gone"), "nav_reread how=gone open=false"),
        ],
        plain: "nav_reread how=above open=true kept=true still=false",
    },
    // A stash pushed from outside moves every entry a place down: the
    // click's mark, the details pane's band, the open row, the menu's door
    // and what the menu acts on (`menu`), and the name box (`box`) stay on
    // the entry clicked — each said as the message of the entry it names.
    Verb {
        name: "stash-reread",
        when: &[(
            Arg::Is("box"),
            "stash_reread form=box listed=4 name=On main: second angle \
             active=On main: second angle band=On main: second angle \
             box=On main: second angle boxed=On main: second angle",
        )],
        plain: "stash_reread form=menu listed=4 name=On main: second angle \
                active=On main: second angle band=On main: second angle \
                open=On main: second angle door=On main: second angle \
                menu=On main: second angle",
    },
    // A name box standing while a git outside changes what its row stands on:
    // the left menu's comes down with the row, whatever kind it is, and the
    // graph's stands — half typed, the keyboard in it — as the page follows
    // the emptied tree to HEAD, and comes down with its commit. `asks=true`:
    // the questions git's answers raise have room again
    // (`RepoPage.askRoom`).
    Verb {
        name: "box-reread",
        when: &[(
            Arg::Is("graph"),
            "box_reread where=graph stood=true typed=half-typed left= asks=true",
        )],
        plain: "box_reread where=nav left= asks=true",
    },
    // A discard the log reads in at its top under the hand on an entry's open
    // row: the row stays open on its entry where the read put it, the hand
    // held until it moves.
    Verb {
        name: "recover-reread",
        when: &[],
        plain: "recover_reread open=true still=true at=2->3",
    },
    // The diff read again under the hand on a changed line: a line written
    // in above it is taken back by the scroll — the same line stays under
    // the hand; the line itself put back takes its row away, and the row
    // that comes under the hand comes as the read's.
    Verb {
        name: "diff-reread",
        when: &[(
            Arg::Is("gone"),
            "diff_reread how=gone kept=false same=false still=true",
        )],
        plain: "diff_reread how=above kept=true same=true still=false",
    },
];
