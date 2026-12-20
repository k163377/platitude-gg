//! The window and its strip of tabs: what it fills, the floor it stops
//! at, which tab was carried where, and the band that gives way when it
//! is crowded.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // Not judged: whether an edge lands off the screen is a question for a
    // real monitor, which the offscreen platform lacks.
    //
    // `log`: the log up in a maximised window, over a screen lower than
    // the window's floor (`--screen`) — what a maximise on a small work
    // area makes (デザイン規約 §窓の床). `under=true` is the window really
    // below its floor, or the run asks nothing. `inside=` is the panes'
    // and the log's edges read off the window: past the floor the split
    // laid the log out under the window's bottom, and a log cut there
    // frames like a short one. `order=` is which gave way: the panes under
    // their floor only once the log is down to its least.
    //
    // `narrow`: the same across a screen narrower than the floor. The
    // list folds to its rail for the room (`folded=true`) while the
    // reader's own fold stands (`kept=true`). `narrow-open`: the reader's
    // unfold asked there holds the list open (`held=true`), the middle
    // giving way. `narrow-back`: maximised from a window that squeezed the
    // list, then put back and widened — the list open again at the
    // reader's width (`width=true`), which a fold that kept the squeezed
    // width would lose; the right pane, squeezed in the maximised window
    // (`rightSqueezed=true`), back at the reader's width
    // (`rightBack=true`), and saved there at it, not at the squeezed one
    // (`rightSaved=true`). `narrow-right`: a screen a little over the floor,
    // where the right pane has given way before the list (`folded=false`).
    // `rightMin=true` on `narrow`, `narrow-open` and `narrow-right`: the
    // right pane stands at its minimum — given way before the list folds,
    // and not handed back the room a fold frees (a screen between the
    // rail's floor and the open list's, 720x700, is where that shows).
    // `headed=true` on `narrow` and `narrow-right`: at that minimum the
    // heading still reads its first word, the floor it answers.
    // `narrow-diff`: a diff opened in `narrow`'s window folds the list as
    // the diff's, not the reader's, and the right pane keeps its width
    // (`rightKept=true`) — its floor as the diff was asked
    // (`fromMin=true`), which a fold handing the room back would leave.
    // `narrow-open-diff` asks it over the list held open,
    // `narrow-right-diff` over the open list a little over the floor,
    // where the right pane stands squeezed beside it; `openBefore=` is the
    // list as the diff was asked, which a floor grown past the screen
    // folds. `fold-drag`: no screen — a window just over its floor and a
    // diff's fold, the right pane beside it under the reader's width
    // (`squeezed=true`), its bar pressed as a hand's press comes: let go
    // unmoved, the reader's width stands (`clickKept=true`); dragged to
    // the middle's floor it widens (`widened=true`) and stays there let go
    // (`kept=true`); the window narrowed to its floor then takes the pane
    // in, not the middle (`floored=true gave=true`); the diff's fold is
    // not handed to the next tab (`carried=false`) until the window has no
    // room for the list either (`roomCarried=true`), and its width goes
    // with the fold (`dropped=true`). `drag-tab`: the same drag in
    // `narrow`'s window, whose fold the next tab's page stands on too, and
    // its right pane at the width let go at (`nextTab=true`).
    Verb {
        name: "window-fill",
        when: &[
            (
                Arg::Is("log"),
                "window_fill fills=true log=true under=true inside=true order=true",
            ),
            (
                Arg::Is("narrow"),
                "window_fill fills=true narrow=true under=true inside=true folded=true kept=true \
                 held=false rightMin=true headed=true",
            ),
            (
                Arg::Is("narrow-open"),
                "window_fill fills=true narrow=true under=true inside=true folded=false kept=true \
                 held=true rightMin=true",
            ),
            (
                Arg::Is("narrow-right"),
                "window_fill fills=true narrow=true under=false inside=true folded=false kept=true \
                 held=false rightMin=true headed=true",
            ),
            (
                Arg::Is("narrow-diff"),
                "diff=true openBefore=false fromMin=true rightKept=true",
            ),
            (
                Arg::Is("narrow-open-diff"),
                "diff=true openBefore=true fromMin=true rightKept=true",
            ),
            (
                Arg::Is("narrow-right-diff"),
                "diff=true openBefore=true fromMin=true rightKept=true",
            ),
            (
                Arg::Is("fold-drag"),
                "window_fill drag=true squeezed=true clickKept=true widened=true kept=true \
                 floored=true gave=true carried=false roomCarried=true dropped=true",
            ),
            (
                Arg::Is("drag-tab"),
                "window_fill drag=true widened=true nextTab=true",
            ),
            (
                Arg::Is("narrow-back"),
                "window_fill back=true folded=true open=true width=true kept=true rightSqueezed=true \
                 rightBack=true rightSaved=true",
            ),
        ],
        plain: "window_fill fills=true",
    },
    // A window let past its floor frames like one held at it — the pane
    // that went past is outside the frame. `menu=` is the left menu read
    // off its own layout: a floor summed short stands the window on it
    // and still says `fits=true`. `blank=` is the blank page having stood:
    // a start that opens a folder builds none on the way, a window with no
    // tab stands on it. `slop=` is what the window's shape took for the
    // frame's: a lift that did not go into the size asked for would be
    // taken off every later save.
    Verb {
        name: "window-floor",
        when: &[(
            Arg::Is("blank"),
            "window_floor fits=true menu=true blank=true slop=0x0",
        )],
        plain: "window_floor fits=true menu=true blank=false slop=0x0",
    },
    // Which tab went: every demo tree is called `repo`, so the strip
    // photographs the same either way. `gone=` is the pressed tab's own
    // path, asked of the strip once it caught up with the model — it also
    // catches a report sent before any tab opened. How many are left is
    // the run's: the verb takes as many repositories as it is given.
    Verb {
        name: "middle-close",
        when: &[],
        plain: "middle_close gone=true",
    },
    // The close that arrived while git was writing, turned away and said
    // out loud. `busy=true` is the write actually in flight under the
    // photograph — the dialog could as well stand over an idle repository.
    Verb {
        name: "quit-waits",
        when: &[],
        plain: "quit_wait dialog=true window=true busy=true",
    },
    // The close held a second time, and the write the quit was asked over
    // landing anyway. `vetoes=2` is the door held a second time;
    // `escape=true` is the policy Qt itself consults — Escape walks away
    // as the dialog's `✕` does —, so this goes red if `CloseOnEscape`
    // goes. `landed=true`: the hook held the commit, the close was
    // pressed, and nothing was killed.
    Verb {
        name: "quit-locked",
        when: &[],
        plain: "quit_lock dialog=true window=true escape=true vetoes=2 landed=true",
    },
    // The close asked over a commit git has answered, its reading held by a
    // walk git says nothing in: the gate lets the window go (`ready=true`,
    // no dialog) with the reading still out (`reading=true`) — the reads
    // behind a write stop with a close, so they hold nothing open.
    Verb {
        name: "walk-silent-quit",
        when: &[],
        plain: "silent_quit ready=true dialog=false window=true busy=false reading=true",
    },
    // The band's card over a walk told silent: the one badge for the graph
    // behind the repository, with the line that names git as the reason.
    Verb {
        name: "walk-silent-card",
        when: &[],
        plain: "silent_card badge=true silent=true card=true rows=stale",
    },
    // The same close over a save the application itself asked for (the
    // identity the dialog took), held by the run until shutdown joins it.
    // `held=1` is the save standing at the hold when the close landed,
    // `vetoes=1` the gate turning it away for that save with no session
    // writing. That the exit then waited for the save is read off the
    // run's own gitconfig after the process ends
    // (`super::shim::held_save_landed`).
    Verb {
        name: "quit-save-held",
        when: &[],
        plain: "quit_save dialog=true window=true vetoes=1 busy=true held=1",
    },
    // Another worktree's uncommitted row standing this tab in that worktree.
    // Whether the strip grew a second tab (`grew=`) or the tab it had
    // moved in (`stood=`) are the two answers this verb tells apart
    // (デザイン規約 §タブの所作). `kept=`: the page that asked is the page
    // that arrived, its graph never emptied — the worktree switch swaps the
    // session under a standing page and replaces the rows in one go
    // (`Hub::restand_tab`). `drew=`: another worktree's uncommitted row
    // becomes this tree's own, so the graph is swapped, where a worktree with
    // the same picture swaps nothing (`worktree-stand`); both are read against the
    // record of the graph the new session is handed (`session::DrawnGraph`).
    // `lit=`: the graph's current row is the one the pane reads, the arrived
    // worktree's own (`RepoPage.lightOwnTree`).
    Verb {
        name: "carried-open",
        when: &[],
        plain: "carried_open tabs=1 grew=false stood=true drew=true kept=true lit=true",
    },
    // The same landing by the left menu's door: one tab before and after,
    // and the worktree the row named is the one the session opened. `log=`
    // is the second thing the page keeps — the command log is this window's
    // record, and the arrived worktree numbers its commands from one without
    // touching the rows the left worktree put there (`CommandMsg::run`).
    // `branch=`: the worktree, on no branch, took one under its folder's
    // name, as on every road there (`WorktreeBranchFlow`).
    Verb {
        name: "worktree-stand",
        when: &[],
        plain: "worktree_stand tabs=1 grew=false stood=true drew=false kept=true log=true branch=detached",
    },
    // A worktree that will not open, asked for by its row: no tab added
    // (`grew=`), the one there standing where it stood (`home=`, `kept=`),
    // the notice naming the worktree, what its folder is now and the folder
    // (`path=`), and the row wearing the `!` (`mark=`). `gone` is marked by
    // the listing before the press; `:broken` is not, and its road is let go
    // of only by the refusal (`WorktreeBranchFlow.refused`) — else the page
    // never settles. `:another` is a folder git opens, as another repository's
    // (`strip::worktree_no_more`); `hover=` is the row under the hand saying
    // the notice's own line.
    Verb {
        name: "worktree-not-opened",
        when: &[
            (
                Arg::Is("topic:broken"),
                "worktree_not_opened tabs=1 grew=false home=true kept=true tone=warning mark=bang \
                 path=true said=topic was not opened says=It is not a worktree now —",
            ),
            (
                Arg::Is("topic:another:hover"),
                "worktree_not_opened tabs=1 grew=false home=true kept=true tone=warning mark=bang \
                 hover=true path=true said=topic was not opened says=It is not a worktree now —",
            ),
        ],
        plain: "worktree_not_opened tabs=1 grew=false home=true kept=true tone=warning mark=bang \
                path=true said=gone was not opened says=The folder is gone —",
    },
    // A push still out as the tab stands in another worktree, turned down
    // after it: the page arrived at says so with the report's bar, its two
    // lines as for the push refused where it stood (`push --preset prepush`).
    Verb {
        name: "push-left",
        when: &[],
        plain: "push_left stood=true notice=true said=main was not sent to origin \
                says=The pre-push hook turned it down — see GIT COMMANDS",
    },
    // A write still out as the tab stands in another worktree, and answered
    // there: `hidden=` the deleted row off the list, whose listing has the
    // branch (`listed=`), and `drawn=` the commit only it holds off the graph
    // with it; `after=gone` the row let go of once the delete is read, the
    // commit not drawn back (`redrawn=`) — both of them back where the far
    // side keeps the branch (`delete:refused`). `back=` the commit's words put
    // back on the way home, and `after=empty` gone with its landing. `kept=`
    // the tab back over a rebase still running and past its end, on the commit
    // it came back with, no operation having stopped there (`stops=`) — and
    // where one has (`rebase:stops`), on the worktree's own row (`wip=`).
    Verb {
        name: "write-left",
        when: &[
            (
                Arg::Is("commit"),
                "write_left write=commit back=true after=empty",
            ),
            (
                Arg::Is("rebase"),
                "write_left write=rebase kept=true stops=false wip=false",
            ),
            (
                Arg::Is("rebase:stops"),
                "write_left write=rebase:stops kept=false stops=true wip=true",
            ),
            (
                Arg::Is("delete:refused"),
                "write_left write=delete:refused listed=true hidden=true drawn=false after=listed \
                 redrawn=true",
            ),
        ],
        plain: "write_left write=delete listed=true hidden=true drawn=false after=gone redrawn=false",
    },
    // A road off the window or off the tab in front asked while a push is
    // out (`git-wait`). `wait`: the dialog up, the tab that pushed still in
    // front and its push still out. `refused`: git turns the push down — the
    // dialog down, the road dropped, the page in front saying so with the
    // report's bar. `discard`: the discard pressed through — the push given
    // up and the road taken at once (the other tab in front; the tab gone).
    // `cancel`: the `✕` — the road dropped, the tab that pushed still in
    // front (the window still up) and its push still out. `:moved`: the tab
    // stood in another worktree between the push and the road, which waits
    // on that push all the same — the refusal dropping the road and told by
    // the page arrived at, the discard reaching the session left (a push
    // not given up is refused as the run ends, and sinks it).
    Verb {
        name: "git-wait",
        when: &[
            (
                Arg::Is("close:refused:moved"),
                "git_wait road=close dialog=false front=true tabs=2 window=true notice=true \
                 said=main was not sent to origin",
            ),
            (
                Arg::Is("quit:refused:moved"),
                "git_wait road=quit dialog=false front=true tabs=2 window=true notice=true \
                 said=main was not sent to origin",
            ),
            (
                Arg::Is("switch:discard:moved"),
                "git_wait road=switch dialog=false front=false tabs=2 window=true",
            ),
            (
                Arg::Is("switch:wait"),
                "git_wait road=switch dialog=true purpose=leave front=true pushing=true",
            ),
            (
                Arg::Is("close:wait"),
                "git_wait road=close dialog=true purpose=close front=true pushing=true",
            ),
            (
                Arg::Is("switch:refused"),
                "git_wait road=switch dialog=false front=true tabs=2 window=true notice=true \
                 said=main was not sent to origin",
            ),
            (
                Arg::Is("close:refused"),
                "git_wait road=close dialog=false front=true tabs=2 window=true notice=true \
                 said=main was not sent to origin",
            ),
            (
                Arg::Is("quit:refused"),
                "git_wait road=quit dialog=false front=true tabs=2 window=true notice=true \
                 said=main was not sent to origin",
            ),
            (
                Arg::Is("switch:discard"),
                "git_wait road=switch dialog=false front=false tabs=2 window=true",
            ),
            (
                Arg::Is("close:discard"),
                "git_wait road=close dialog=false front=false tabs=1 window=true",
            ),
            (
                Arg::Is("switch:cancel"),
                "git_wait road=switch dialog=false front=true tabs=2 window=true pushing=true",
            ),
            (
                Arg::Is("close:cancel"),
                "git_wait road=close dialog=false front=true tabs=2 window=true pushing=true",
            ),
            (
                Arg::Is("quit:cancel"),
                "git_wait road=quit dialog=false front=true tabs=2 window=true pushing=true",
            ),
        ],
        plain: "git_wait road=<switch|close|quit> with :wait, :refused, :discard or :cancel \
                (and :moved behind close:refused, quit:refused or switch:discard)",
    },
    // Away and back: `empty=` is the arrived worktree not wearing the words
    // typed in the one left, `back=` those words in the box again, `wip=`
    // the pane holding them being the one on screen. That no press's wait
    // is carried over from the worktree left is the tab's own
    // (`repo_tab::tests::drain_boundaries`).
    // `lit=` is the graph's current row come to the one the pane reads
    // (`RepoPage.lightOwnTree`), by each of its two halves: `hidden`, two
    // trees that draw the same rows — the status, there being no pass
    // (`drew=false`, unjudged: under load a stand's walk can beat the status
    // and send one); `dirtied`, no row drawn for the tree as its words came
    // back (`bare=true`) — the pass that draws it.
    Verb {
        name: "worktree-draft",
        when: &[
            (
                Arg::Is("hidden"),
                "worktree_draft empty=true back=true wip=true kept=true lit=true",
            ),
            (
                Arg::Is("dirtied"),
                "worktree_draft empty=true back=true wip=true kept=true lit=true bare=true",
            ),
        ],
        plain: "worktree_draft empty=true back=true wip=true kept=true",
    },
    // The worktree the tab stands in, its folder renamed: the tab stands in
    // the new folder (one tab, the page and its graph kept), the words written
    // there went with it (`Hub::carry_draft`), the box came down and the old
    // folder is listed no more. None of it is a picture's: the strip and the
    // rows draw the same for a tab that never moved but was renamed in place.
    Verb {
        name: "worktree-rename-stand",
        when: &[],
        plain: "worktree_follow stood=true tabs=1 grew=false kept=true draft=true box=false gone=true",
    },
    // The path under the hand on such a tab. `worktree=`: the words name the
    // worktree the tab stands in, not the repository it is named after — they
    // differ only on a tab that has been stood somewhere. `tip=` is the
    // hover having opened.
    Verb {
        name: "worktree-tip",
        when: &[],
        plain: "worktree_tip tip=true worktree=true native=false",
    },
    // The same landing, left and come back to. `kept=` is that worktree
    // still drawn on the tab, read off the strip because the tab left has no
    // page to ask. `front=` is which of the two landings the picture is of;
    // `stood=` the worktree come back to, which only the return can answer.
    Verb {
        name: "worktree-kept",
        when: &[(
            Arg::Has("away"),
            "worktree_kept tabs=2 kept=true front=false",
        )],
        plain: "worktree_kept tabs=2 kept=true front=true stood=true",
    },
    // What a tab switch carries and drops, in one line because neither
    // half means anything alone. `sessions=1` with two tabs open is the
    // release itself — the tab left behind holds no repository. `folded=` /
    // `log=` are the layout left on the last tab, found on the next;
    // `empty=` / `back=` / `wip=` are `worktree-draft`'s, with the page thrown
    // away and read again in between. Left under a diff's own fold (`left=`),
    // the list stands open on the next tab: only a reader's fold is carried
    // (`RepoPage.keptCollapsed`). `lit=` is the current row on the one the
    // pane reads, which a clean tree draws none of: judged where the tab come
    // back to is dirty.
    Verb {
        name: "tab-carry",
        when: &[(
            Arg::Is("diff"),
            "left=true sessions=1 folded=false log=true empty=true back=true wip=true lit=true",
        )],
        plain: "sessions=1 folded=true log=true empty=true back=true wip=true",
    },
    // The `✕` stands on the one tab under the hand and on no other, the
    // tab in front included: of the strip's eight (`verify::repos`), one
    // mark.
    Verb {
        name: "tab-mark",
        when: &[(Arg::Is("1"), "pointed=1 marks=0,1,0,0,0,0,0,0")],
        plain: "tab_marks tabs=8",
    },
    // A strip of namesakes and the path the hand asks for. `unique=`: no
    // two tabs read alike. `native=false`: a path on screen uses `/`
    // (規約 §パスの区切り), so a backslash in a name or its hover is
    // Windows spelling one its own way. `tip=` is the hover, which comes
    // out on the overlay.
    Verb {
        name: "tab-name",
        when: &[],
        plain: "unique=true native=false tip=true",
    },
    // Which tab was carried and where it rested: a check that the order
    // merely changed passes with any two tabs swapped, and a carry that
    // never took hold photographs the order it started in. `moved=` is
    // the carried tab's own path, found where it was asked for.
    Verb {
        name: "tab-drag",
        when: &[],
        plain: "tab_drag moved=true",
    },
    // The other half of the gesture: a tab never drawn away from its row
    // settles like one whose rows only jumped. `lifted=` is the offset the
    // transform carries, read off the tab itself.
    Verb {
        name: "tab-hold",
        when: &[],
        plain: "tab_hold lifted=true",
    },
    // The strip travelling under a tab held past its end: judged is that
    // the tab reached the far end of an order it could not see when the
    // hand took hold — a scrolled strip frames the same either way.
    Verb {
        name: "tab-edge",
        when: &[],
        plain: "tab_edge landed=true",
    },
    // A real font's widths going in, real tabs coming out. The widths are
    // read by eye against the verb's notes; `crushed=0` is what they
    // cannot carry — a tab is as wide as its name, so a name cut to
    // nothing leaves every number in place and looks like a short name.
    //
    // Two runs, because there are two states and no count names either.
    // The arithmetic between them is `tests/qml/tst_tabwidths.qml`'s; only
    // a window answers that this platform's font reached the state, so
    // each run says which it is in and is judged on it — a count that
    // stopped crowding the band then fails here.
    Verb {
        name: "tab-widths",
        when: &[
            (Arg::OneOf(&["", "ample"]), "tab_widths crushed=0 cut=false"),
            (Arg::Is("short"), "tab_widths crushed=0 cut=true"),
        ],
        plain: "tab_widths crushed=0",
    },
    // The stand-in for the tab in front, and the press that takes it away
    // (`tab-pin-go`), read as a pair. A front tab genuinely at the run's
    // edge frames like a stand-in for a tab nowhere on it, so `onScreen=`
    // carries both: the stand-in is wanted exactly while its row is out of
    // sight, and a pair that agrees has the rule backwards.
    //
    // `kept=true crushed=0`: the stand-in is drawn at its tab's width, so
    // what is left to get wrong is what it says in that width.
    //
    // Which edge it took is judged only where the run named the tab — the
    // first one, sent to the far end, rides the left edge. Any other
    // argument still has to have stood one up.
    Verb {
        name: "tab-pin",
        when: &[(
            Arg::OneOf(&["", "0"]),
            "tab_pin kept=true crushed=0 stood=true onScreen=false left=true",
        )],
        plain: "tab_pin kept=true crushed=0 stood=true onScreen=false",
    },
    // And the travel: `travelled=` is the strip having moved under the
    // press, `gone=` the stand-in's answer to having arrived. `crushed=0`
    // is what this picture does hold — the tab in front at the width the
    // crowded strip left it — and cannot be read for.
    Verb {
        name: "tab-pin-go",
        when: &[],
        plain: "tab_pin_go crushed=0 gone=true onScreen=true travelled=true",
    },
    // The same arrival asked for by opening a repository: the band moved,
    // the tab it moved for is whole in the run, and the stand-in stepped
    // aside.
    Verb {
        name: "tab-open-go",
        when: &[],
        plain: "tab_open_go arrived=true gone=true travelled=true",
    },
    // The reader doing the next thing after that arrival: a press anywhere
    // ends the ask, so the run narrowing under the new tab leaves the strip
    // where it was with the stand-in up. A strip that travelled after the
    // press holds the tab whole — which the reader never asked for.
    Verb {
        name: "tab-open-moved-on",
        when: &[],
        plain: "tab_open_moved_on travelled=false stood=true ask=false",
    },
    // The ☰'s card, standing. `yield=true`: the band's empty runs and the
    // window's edges are the platform's, and while the card is up they
    // have to stop being that or every press there is swallowed and the
    // card never goes down (`WindowChrome.frameYielded`).
    Verb {
        name: "app-menu",
        when: &[],
        plain: "app_menu open=true yield=true",
    },
    // The panel standing — the verb the state matrix is photographed
    // with. `settled=true` (repository landed, nothing running) is what the
    // picture needs behind it; the rest is what it cannot be read for.
    //
    // `lit=false`: no hand is on the panel.
    //
    // `boxed=true`: every button at the panel's right end is as deep as its
    // own two lines. The branch's name writes one line for a branch
    // following nothing (`worktrees`) and for a page still reading, and a
    // button held to that depth stands its word over its frame and its
    // mark under it.
    //
    // `rule=true`: the line between the three and the find stands in the
    // step between them, clear of both frames (a pixel onto either reads as
    // that frame's edge), and ends on the frames' own top and bottom,
    // folded or not.
    //
    // `track=` is where the branch's counts came out: at the `end` of an
    // upstream longer than the name and its counts (`panel` — `main` over
    // `origin/main`), or `after` the name at their own step where the
    // name's line is the longer (`longnames`).
    Verb {
        name: "ops-panel",
        when: &[
            (
                Arg::WithPreset("panel"),
                "ops_panel settled=true lit=false boxed=true rule=true track=end",
            ),
            (
                Arg::WithPreset("longnames"),
                "ops_panel settled=true lit=false boxed=true rule=true track=after",
            ),
        ],
        plain: "ops_panel settled=true lit=false boxed=true rule=true",
    },
    // The panel's own doors. The counts ride along: a card is built from
    // listings that arrive after the tab, and an empty one frames like one
    // whose rows were left out — and `open=false` is right for a repository
    // with nowhere else to stand, a preset fault that must read as one.
    //
    // `lit=true turned=true` on every door: the name the card hangs off
    // stays washed with its chevron turned down while the card stands.
    // `yield=true` is the window's frame handed back to the scene while
    // the card stands (`WindowChrome.frameYielded`) — otherwise the
    // platform takes a press on the grab runs or the edges and the card
    // stands through the click meant to close it.
    Verb {
        name: "ops-stand",
        when: &[],
        plain: "ops_door open=true tier=stand lit=true turned=true yield=true",
    },
    // …and each tier, opened the way resting on the row opens it. Which
    // card stands is judged, not that one does: a tier asked for and not
    // opened leaves the card above it on screen, alike once cropped.
    Verb {
        name: "ops-stand-repos",
        when: &[],
        plain: "ops_door open=true tier=repos lit=true turned=true yield=true",
    },
    // With a filter typed into the left menu first, the tier still opens
    // while the section lists nothing: the card is a way to move, not the
    // list being read (`NavSectionModel.worktreeCard`).
    Verb {
        name: "ops-stand-worktrees",
        when: &[(
            Arg::Is("zzz"),
            "ops_door open=true tier=worktrees lit=true turned=true yield=true folder= repos=0 listed=0 worktrees=*",
        )],
        plain: "ops_door open=true tier=worktrees lit=true turned=true yield=true",
    },
    // The branch door, which offers every local branch this repository
    // has bar the one the window is on, filed the way the left menu files
    // them (`OpsBranchMenu`).
    Verb {
        name: "ops-branch",
        when: &[],
        plain: "ops_door open=true tier=branch lit=true turned=true yield=true",
    },
    // …and a folder of it, opened the way resting on its row opens it.
    // Which folder stands is judged, for the same reason, one row per
    // folder a registered line runs; an argument with no row of its own is judged
    // on the tier alone.
    Verb {
        name: "ops-branch-folder",
        when: &[
            (
                Arg::Is("feature"),
                "ops_door open=true tier=folder lit=true turned=true yield=true folder=feature repos=*",
            ),
            (
                Arg::Is("topic"),
                "ops_door open=true tier=folder lit=true turned=true yield=true folder=topic repos=*",
            ),
        ],
        plain: "ops_door open=true tier=folder lit=true turned=true yield=true",
    },
    // A row of each card pressed, judged where the press lands — the
    // branch the panel names, the worktree the tab reads, the tab in front.
    // `landed=` is the claim: a row that closes its card and reaches
    // nothing looks the same. `card=none` is the card gone with the press.
    Verb {
        name: "ops-branch-pick",
        when: &[],
        plain: "ops_pick door=branch found=true landed=true card=none",
    },
    Verb {
        name: "ops-worktree-pick",
        when: &[],
        plain: "ops_pick door=worktree found=true landed=true card=none",
    },
    // `named=true`: the panel names the tab it moved to in the press itself,
    // before that tab has read a thing — the names were the page's answer,
    // which waited on git, and a late name looks the same in the landing.
    Verb {
        name: "ops-repo-pick",
        when: &[],
        plain: "ops_pick door=repo found=true landed=true card=none named=true",
    },
    // The mark pressed a second time: a card reopened by that press and one
    // never closed are the same photograph, so judged is the card down with
    // the frame back in the platform's hands.
    Verb {
        name: "app-menu-reclick",
        when: &[],
        plain: "app_menu open=false yield=false",
    },
    // The three states themselves. A band never crowded looks like one that
    // gave the crowd room, so the crowd is said out loud — and so is the
    // shape, which a width does not name: the same number lands in a
    // different shape on a different font. The arithmetic behind the
    // shapes is `BandStateShare`'s (`tst_bandshare.qml`); the runs here are
    // a group the band had room for and the same group narrowed by a real
    // crowd of tabs.
    //
    // The width is the run's, calibrated to the band: the strip is first
    // in the queue for what the band has (`TopBar`), so whatever else
    // stands on the row moves the width at which the group narrows.
    //
    // The claim stops before the fit: the widths showing the last shape
    // are below the floor a hand can drag the window to, and a width aimed
    // at it lands on one OS only. The folded mark is reached through the
    // floor instead — it folds the group whatever the share-out says —
    // here in red, and in yellow by `old-git-fold`. The floor itself is
    // `window-floor`'s question.
    //
    // The stages are `tst_bandshare.qml`'s table, and their reaching the
    // real group is `tst_bandgroup.qml`'s: with the group's `badgeMinW`
    // wiring pinned at 0, `tst_bandshare.qml`, these runs and
    // `old-git-fold` all stay green.
    //
    // `floor`: `fitted=true` is the group cut to its mark's cell — a folded
    // group that kept its words' width stands empty band beside the mark,
    // read as a wider grab run. `deep=true` is the mark's frame at a
    // badge's depth — the cell runs the band's depth, and a frame drawn
    // that deep lies along the band's top and bottom edges. `narrowed=`
    // is left out: the share-out under the fold is the fonts' answer, not
    // this row's.
    //
    // `shadow=true` on every row: the shape is decided on a second
    // laying-out of the band with the words kept (`TopBar`'s `bandAsked`),
    // and a cell that shadow does not mirror (the window's own buttons set
    // their width rather than asking for it) hands the words room the
    // group's cell lacks, so they run over the strip's grab run. Only a
    // band with those buttons (a Windows run) can tell.
    Verb {
        name: "badges",
        when: &[
            (
                Arg::Is("1000:6"),
                "op=true conflicts=true identity=true oldGit=false narrowed=true words=true \
                 mark=false shadow=true",
            ),
            (
                Arg::Starts("floor"),
                "words=false mark=true shadow=true tint=danger fitted=true deep=true",
            ),
        ],
        plain: "op=true conflicts=true identity=true oldGit=false narrowed=false words=true \
                mark=false shadow=true",
    },
    // The card, opened. `rows=` is which rows arrived — a card with one row
    // and one with three frame alike once cropped to the band. `level=true`
    // is every row's sentence on its badge's words' baseline, to the half
    // pixel its whole-pixel seat rounds by: centred beside the badge
    // instead, it stands off the words, 1px on the desks and 2-3px with
    // Hiragino Sans on macOS (`levelOff=` says by how much).
    //
    // One stopped operation stands for all of them: the rows are the same
    // three and only the op row's word differs, which is the model's
    // (`worktree::tests::every_operation_that_can_stand_here_…`). Which
    // shape the band took is not judged here; that is `badges`' question.
    Verb {
        name: "badges-hover",
        when: &[],
        plain: "card=true rows=op,conflicts,identity level=true",
    },
    // The same card opened from the other order: the stand-in pointer goes
    // down before the band has placed the group, so the group arrives under
    // a hand already there. A pointer that cannot move raises the beat
    // once, so the card is owed a second asking when the row answers —
    // `badges-hover` puts the pointer on a group placed long before and
    // passes either way.
    Verb {
        name: "badges-hover-early",
        when: &[],
        plain: "card=true rows=op,conflicts,identity level=true",
    },
    // The badge for a graph that is not this repository's history, and the
    // card line that parts its two states: an out-of-date graph is pixel for
    // pixel the current one, an emptied column looks like an opening, and
    // the badge alone cannot say which put it up. So the model's two are
    // read beside it, and the card is required open because that line is
    // where the difference is written. `tint=`: both states are `danger`
    // (規約 §状態); a warning badge is the rule not reaching the paint.
    Verb {
        name: "graph-stale",
        when: &[],
        plain: "graph_stale badge=true stopped=false stale=true tint=danger card=true",
    },
    Verb {
        name: "graph-stopped",
        when: &[],
        plain: "graph_stale badge=true stopped=true stale=false tint=danger card=true",
    },
    // Where the page lands when the pass it opened on carries every other
    // worktree's row and none of its own — the arrangement the run is started
    // into, since which of the walk and the first status arrives first is
    // the scheduler's.
    //
    // `early=` / `earlyWorktree=` are the page while the row was held back
    // (nothing opened, nothing stood on a worktree); `wip=` is the pass
    // carrying ours landing on this window's tree. `held=true` is the hold
    // answering for itself, so a run in the ordinary order cannot pass as
    // this one. `otherTop=true`: the held-back pass led with a neighbour
    // worktree's row, the row the misreading takes — without it a graph with
    // no row of uncommitted work on top passes without asking the question. `row=` is
    // where the landing put the reader.
    Verb {
        name: "wip-landing",
        when: &[],
        plain: "wip_landing held=true otherTop=true early=false earlyWorktree=false wip=true worktree=false row=0",
    },
    // The landing a stopped operation owes, in the same arrangement.
    // `owed=true` is the move decided and held while the row was out; the
    // press is a replay this window started from a clean tree, so the
    // conflicts it stopped in are what the landed row is made of.
    Verb {
        name: "wip-landing-stopped",
        when: &[],
        plain: "wip_stop_landing held=true otherTop=true owed=true early=false earlyWorktree=false wip=true worktree=false op=REBASING lit=0",
    },
    // Whether the tab row is the window's title bar, and the two runs of it
    // a hand can take the window by — no picture shows a grab run. On
    // Windows it is; where the system draws the title bar
    // (`--system-title-bar`, and every other system) the band has neither.
    Verb {
        name: "band",
        when: &[
            (
                Arg::SystemTitleBar,
                "band merged=false systemTitleBar=true grabRun=0 seamRun=0 buttonsX=0",
            ),
            (
                Arg::IsOnWindows(""),
                "band merged=true systemTitleBar=false grabRun=48 seamRun=4",
            ),
        ],
        plain: "band merged=false systemTitleBar=false grabRun=0 seamRun=0",
    },
    // The panel's three actions at the last cell that still has a word in
    // it: a band shot at one width says nothing about where its shape was
    // to change.
    //
    // Run where the names are long (`--preset longnames`): what the panel
    // runs short of comes off the names first, so with `repo` on `main` the
    // actions keep every word down to the window's floor. `find=true`: the
    // find's word is gone before the three give theirs up, and theirs are
    // never cut to a `…` on the way.
    //
    // `boxed=true`: the frames hold the word over the mark. Their depth
    // follows the UI face's line height, and under a face with short
    // lines (macOS) it is the floor on what a button stacks that keeps
    // the frame round both (`TopBar.actionDepth`).
    Verb {
        name: "band-actions",
        when: &[],
        plain: "band_actions fits=true folded=false deep=true boxed=true even=true find=true",
    },
    // The end of that road: the words given up for the marks at the floor
    // the window has with its left list open — the width they must be
    // done by. `deep=` is every frame still as deep as it was with its
    // word: the fold gives up the word, not the depth. `even=` is the four
    // cells at one width, the find's included — it gives its word up first
    // and keeps the three's width.
    Verb {
        name: "band-actions-fold",
        when: &[],
        plain: "band_actions fits=true folded=true deep=true boxed=true even=true find=true",
    },
    // The marks with one saying the last go failed. A `!` on a button with
    // no word has only the mark's corner to stand in, so judged is that it
    // survived the fold. The refusal is the far side's: a plain `push` into
    // a remote that moved on (`--preset longnames`, with
    // `--allow-write-failure`) — the origin has to be reachable for the go
    // to get far enough to be refused.
    Verb {
        name: "band-actions-alert",
        when: &[],
        plain: "band_actions fits=true folded=true deep=true boxed=true even=true find=true alert=true",
    },
    // The same corner on the other mark, put there by the run of failures
    // that stops the timer. Its own line because the band's `alert=` is the
    // pair or-ed together and cannot say which button carries it.
    Verb {
        name: "band-actions-stopped",
        when: &[],
        plain: "band_stopped suspended=true turned=true alert=true",
    },
    Verb {
        name: "band-actions-none",
        when: &[],
        plain: "band_actions fits=true folded=false deep=true boxed=true even=true find=false",
    },
    // The band's last badge of six. A run whose shim never reached PATH reads this
    // machine's git and wears no badge; `badge=` is the band's own reading,
    // so the whole path from `git --version` to the row is judged.
    Verb {
        name: "old-git",
        when: &[],
        plain: "old-git badge=true",
    },
    // The card it opens. `rows=` rides along unjudged: the other three rows
    // come and go with the machine (a container with no identity stands
    // one of them).
    Verb {
        name: "old-git-card",
        when: &[],
        plain: "old-git badge=true card=true",
    },
    // The band folded with nothing red standing in it: a mark that never
    // came up frames as a band with room to spare, and three dots' colour
    // is not for a cropped screenshot to settle. `tint=` names which rule
    // painted it (デザイン規約 §ウィンドウの縁「色は最も重い状態」); a red mark
    // over a lone warning is that rule failing silently. `fitted=true` and
    // `deep=true` as in `badges`' `floor`.
    Verb {
        name: "old-git-fold",
        when: &[],
        plain: "mark=true tint=warning fitted=true deep=true",
    },
    // The badge files for a missing Git LFS raise, over `--preset lfs`
    // (three such files beside a text change). `count=` is the model's —
    // the number the card's sentence says, which no picture is read for —
    // so the run judges the count git's attributes gave, not just that
    // something stood. `badge=` is the band's own reading, as `old-git`'s.
    // `floor` folds it alone: yellow, as `old-git-fold`'s.
    Verb {
        name: "no-lfs",
        when: &[(
            Arg::Starts("floor"),
            "no-lfs badge=true card=false count=3 words=false mark=true tint=warning fitted=true \
             deep=true",
        )],
        plain: "no-lfs badge=true card=false count=3 words=true mark=false",
    },
    // Its card: the one row, and its sentence's count. The other rows
    // stay down on this preset on both sides (an identity is seeded, and
    // the container's git is the minimum, not under it).
    Verb {
        name: "no-lfs-card",
        when: &[(
            Arg::Starts("floor"),
            "no-lfs badge=true card=true count=3 words=false mark=true tint=warning fitted=true \
             deep=true rows=lfs cap=*",
        )],
        plain: "no-lfs badge=true card=true count=3 words=true mark=false tint=warning \
                fitted=true deep=true rows=lfs cap=*",
    },
    // All six of the band's badges at once, over `--preset lfs-conflict`
    // (a stopped merge with one file for LFS beside it), an old git and
    // no Git LFS: the widest the band's state ever asks for. The shapes
    // and their reasons are `badges`'.
    Verb {
        name: "badges-all",
        when: &[
            (
                Arg::Is("1000:6"),
                "stale=true lfs=true op=true conflicts=true identity=true oldGit=true \
                 narrowed=true words=true mark=false shadow=true",
            ),
            (
                Arg::Starts("floor"),
                "words=false mark=true shadow=true tint=danger fitted=true deep=true",
            ),
        ],
        plain: "stale=true lfs=true op=true conflicts=true identity=true oldGit=true \
                narrowed=false words=true mark=false shadow=true",
    },
    // Its card: six rows in the band's order, the LFS one saying its one
    // file in the singular.
    Verb {
        name: "badges-all-hover",
        when: &[],
        plain: "card=true rows=op,conflicts,identity,stale,lfs,old-git level=true",
    },
    // A path the strip already holds, asked for again: from another tab,
    // the strip goes to the tab it has and makes none; with an argument, one
    // folder under another spelling is the one tab.
    Verb {
        name: "open-again",
        when: &[(Arg::Is(""), "open_again tabs=2 active=0")],
        plain: "open_again tabs=1",
    },
    // The picker is the platform's own window and stands in neither
    // photograph (`popups=0`), so the line is the whole evidence. It comes
    // up beside the repository already open (`RepoTab`'s `picker_folder_url`).
    //
    // `beside_worktree=` reads the folder without knowing the machine's paths:
    // whether the picker came up in the folder the worktree sits in. The
    // plain run stands in the repository's own worktree, where the two
    // folders are one; `worktree` stands in a linked one kept below the root
    // (`Route::NestedWorktree`), where the picker leaves the worktree's
    // folder.
    Verb {
        name: "open-picker",
        when: &[(Arg::Is("worktree"), "picker beside_worktree=false")],
        plain: "picker beside_worktree=true",
    },
    // A folder the picker handed over that git refuses, by what git made of
    // it (`kind=`): the dialog says so and the folder never becomes a tab
    // (`tabs=1` is the run's own). `Choose again…` puts the picker up in the
    // folder beside the refused one (`near` — the run makes it in a folder
    // of its own, so beside the open repository is somewhere else), `Cancel`
    // puts up nothing.
    Verb {
        name: "open-not-a-repo",
        when: &[],
        plain: "open_failed kind=plain dialog=true tabs=1",
    },
    Verb {
        name: "open-bare",
        when: &[],
        plain: "open_failed kind=bare dialog=true tabs=1",
    },
    Verb {
        name: "open-not-a-repo-retry",
        when: &[],
        plain: "open_failed kind=plain dialog=false tabs=1 active=0 picker=near",
    },
    Verb {
        name: "open-not-a-repo-cancel",
        when: &[],
        plain: "open_failed kind=plain dialog=false tabs=1 active=0 picker=none",
    },
    // The road that keeps its tab: the tab's screen says what failed, and
    // the `>_` there opens the command log over it.
    Verb {
        name: "open-fail-tab",
        when: &[],
        plain: "state=error kind=plain",
    },
    Verb {
        name: "open-fail-tab-bare",
        when: &[],
        plain: "state=error kind=bare",
    },
    Verb {
        name: "open-fail-tab-log",
        when: &[],
        plain: "state=error kind=plain commands=true",
    },
    // A configuration file git cannot open, by both roads in: the folder is a
    // repository, so a wrong kind here would put "Not a git repository" over
    // it.
    Verb {
        name: "open-unreadable",
        when: &[],
        plain: "open_failed kind=config dialog=true tabs=1",
    },
    Verb {
        name: "open-fail-tab-unreadable",
        when: &[],
        plain: "state=error kind=config",
    },
];
