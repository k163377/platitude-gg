//! Switching the worktree to another branch: where it landed, what it carried, and
//! the bars that come down to ask before it happens.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // Where a move comes to rest, and whether the carry left an entry
    // behind; the run that stashes nothing is half of the pair.
    //
    // `log=false` is on the move lines here: a move the screen knows git
    // would refuse is never sent, so no refusal may raise the command log.
    // `log=true` is a move that went in and then failed behind itself
    // (`--preset postcheckout`), pressed under an open diff: `diff=false` is
    // the centre back on the graph, over the tree the move rewrote.
    // The carried half (`--preset switch-carry`): a tree dirty on main is
    // stashed around the move and popped after it; the pop conflicts on
    // `feature/topic-a`, so the entry stays beside the one already there
    // (`stashes=2`) and the tree holds the conflict (`conflicts=1`,
    // `session::build` on carrying).
    Verb {
        name: "switch-lands",
        when: &[
            (
                Arg::IsOn("feature/topic-a:2", "switch-carry"),
                "switch_landed branch=feature/topic-a stashes=2 wanted=2 conflicts=1 log=false diff=false",
            ),
            (
                Arg::WithPreset("postcheckout"),
                "switch_landed branch=feature/topic-a stashes=2 wanted=2 conflicts=1 log=true diff=false",
            ),
        ],
        plain: "switch_landed branch=feature/clash stashes=0 wanted=0 conflicts=0 log=false diff=false",
    },
    // Two presses, and the claim is that the second was turned away: a
    // build that sent both lands the same and adds only a refused
    // `switch --create` in a panel nobody opened. `writes=` says it from
    // the write side, one press and one answer: the tab's write answers
    // are its presses' alone, an opening's fetch answering apart
    // (`autoFetchSeq`). The line stops there: the branch is the argument's
    // local name.
    Verb {
        name: "switch-remote-twice",
        when: &[],
        plain: "switch_twice held=true writes=1",
    },
    // A press on a remote branch with no local one of its name: the branch
    // made at the row's commit and landed on (`landed=true`), set to track
    // the reading with no bar (`prs/12`, fetched from no branch, makes `12`
    // follow it). On a reading two remotes fetch into git sets it to track
    // nothing, and the bar says so, the move done (`tone=warning`) — in the
    // word the menu greys the delete over there with.
    Verb {
        name: "switch-remote",
        when: &[(
            Arg::IsOn("origin/feature/remote-only", "shared-reading"),
            "switch_remote landed=true write_notice open=true clears=true why=true tone=warning \
             log=false wrong=false said=The upstream of feature/remote-only was not set \
             place= says=origin/feature/remote-only belongs to both mirror and origin \
             — fix the remote settings",
        )],
        plain: "switch_remote landed=true write_notice open=false",
    },
    // Judged on the held pill and the absent chip: a bar with no words in
    // it frames like one with words. `says=` is the count core read, on
    // its way through to the bar — `--preset diverged`'s main holds one
    // commit origin/main does not.
    Verb {
        name: "move-ask",
        when: &[],
        plain: "move_ask hold=true code= branch=main says=main loses 1 commit.",
    },
    // The question asked with a report already standing: it waits behind
    // the report, off screen, and comes down once the report is back up.
    // `shown=notice` is the one-bar-at-a-time claim, and `then=question`
    // that the question was kept, not dropped. Two enabled
    // `StandardKey.Cancel` shortcuts in one window fire neither
    // (`tests/qml/tst_escape.qml`), so `holds=` judges that bug: `both` /
    // `none` are it, `question` is a key on a bar nobody sees. `went=`
    // cannot catch it — the run presses the body Escape runs, so a dead
    // shortcut's bar still goes up — it says one press moves one bar.
    // `waiting=question` is the fixture half: a question never raised
    // would make the rest of the line true and mean nothing.
    // `:answered`: the report raised while the question's pill is pressed
    // through waits for the presses and for the full fill's floor, then
    // stands where the question stood.
    Verb {
        name: "ask-over-notice",
        when: &[(
            Arg::Ends(":answered"),
            "ask_over_notice waits=true,true in_place=true then=notice",
        )],
        plain: "ask_over_notice shown=notice waiting=question holds=notice went=notice then=question in_place=true",
    },
    // The move's question coming back while a name box or another
    // question stands with a name typed: it waits its turn and comes down
    // once that one is closed. `kept=true` is the claim, `waiting=1` the
    // fixture half (an answer not yet heard keeps everything too), and
    // `raised=main` that the question was kept, not dropped. One line for
    // both: what stood is the argument's, not the line's.
    Verb {
        name: "question-waits",
        when: &[],
        plain: "question_waits kept=true waiting=1 raised=main",
    },
    // The same bar, swept. `words=true` is the fixture half: `all=true` off
    // a bar with nothing in it (air, no fields) is green on a screen the
    // reader never sees.
    Verb {
        name: "ask-sweep",
        when: &[],
        plain: "ask_sweep all=true caret=true hand=true words=true",
    },
    Verb {
        name: "replace-remote",
        when: &[],
        plain: "replace_ask hold=true code=",
    },
    // A hand on the pill: the tip is the only place the bar says what the
    // hold is for, and `tip=true` is it having opened.
    Verb {
        name: "replace-remote-tip",
        when: &[],
        plain: "replace_ask hold=true code= tip=true",
    },
    // The pill held to the end: the new name on the commit the old one stood
    // on, and the old one gone — a build that pushed the one and left the
    // other lands as quietly.
    Verb {
        name: "replace-remote-go",
        when: &[],
        plain: "remote_replaced old=false new=true",
    },
    // A branch made from a tag's row, switched to as it is made: `at=true`
    // is the tag's commit, and another than the one the window stood on.
    Verb {
        name: "branch-at-tag",
        when: &[(
            Arg::Is("v1.0:topic-from-tag"),
            "branch_at_tag at=true on=topic-from-tag",
        )],
        plain: "branch_at_tag at=true on=*",
    },
    // The branch half of the same question
    // (デザイン規約 §手元の改名の後のリモート). The fields are the tag
    // half's minus the two that are a tag's alone (`nav::TABLE` says what
    // each claims).
    Verb {
        name: "rename-local-upstream",
        when: &[
            (
                Arg::Ends(":replace"),
                "rename_carry kind=branch rows=3 pick=replace shown=true answerable=true \
                 hold=true neutral=false pill=Replace",
            ),
            (
                Arg::Ends(":add"),
                "rename_carry kind=branch rows=3 pick=add shown=true answerable=true hold=false \
                 neutral=true pill=Create",
            ),
            (
                Arg::Ends(":leave"),
                "rename_carry kind=branch rows=3 pick=leave shown=true answerable=true \
                 hold=false neutral=true pill=Leave",
            ),
            // The old upstream's row taken away while the bar stands: the
            // two answers left, the upstream's setting worn, and the line
            // that says why.
            (
                Arg::Ends(":gone"),
                "rename_carry kind=branch rows=2 pick=gone shown=true answerable=true hold=false \
                 neutral=true pill=Set line=true",
            ),
            // A new name the remote turns down as a folder of the old one
            // (`main/x` beside `origin/main`): the question still comes
            // down, the two answers that push listed but refused, standing
            // on the one that writes nothing, and the line saying why —
            // with the list down (`:open`) and as it opens.
            (
                Arg::Is("main/x:open"),
                "rename_carry kind=branch rows=3 pick=none shown=true answerable=true hold=false \
                 neutral=true pill=Leave refused=2 line=true open=true",
            ),
            (
                Arg::Is("main/x"),
                "rename_carry kind=branch rows=3 pick=none shown=true answerable=true hold=false \
                 neutral=true pill=Leave refused=2 line=true",
            ),
            // …and one gone before the rename (`--preset gone-out`): the
            // bar comes down on the two answers and their line from its
            // first frame.
            (
                Arg::IsOn("release-1.3", "gone-out"),
                "rename_carry kind=branch rows=2 pick=none shown=true answerable=true hold=false \
                 neutral=true pill=Set line=true",
            ),
        ],
        // `pick=none` picks nothing: the chooser opens on the answer that
        // takes nothing away, so `shown=true` and the pill is live from the
        // first frame. A branch whose first push was still out as it was
        // renamed (`:published`) says the same line: a build that takes the
        // upstream off the listing the press stood on never raises the bar,
        // and that run ends at its ceiling.
        plain: "rename_carry kind=branch rows=3 pick=none shown=true answerable=true \
                hold=false neutral=true pill=Create",
    },
    // …and a hand on the held answer's pill, the only one with a tip: it
    // says the running order.
    Verb {
        name: "rename-local-upstream-tip",
        when: &[],
        plain: "rename_carry kind=branch rows=3 pick=replace shown=true answerable=true \
                hold=true neutral=false pill=Replace tip=true",
    },
    // …and the answer given. Not `replace`: the renamed branch is the
    // working tree's, whose upstream is the remote's own HEAD, which git
    // refuses to delete — that write is `replace-remote-go`'s. An argument
    // naming no answer takes `add`.
    Verb {
        name: "rename-local-upstream-go",
        when: &[
            (
                Arg::Ends(":leave"),
                "rename_carry kind=branch rows=3 pick=leave shown=true answerable=true hold=false \
                 neutral=true pill=Leave",
            ),
            // …and what `Set` wrote: the upstream on the new name, nothing
            // sent.
            (
                Arg::Ends(":gone"),
                "rename_carry kind=branch rows=2 pick=gone shown=true answerable=true hold=false \
                 neutral=true pill=Set line=true upstream=origin/main-renamed sent=false",
            ),
        ],
        plain: "rename_carry kind=branch rows=3 pick=add shown=true answerable=true hold=false \
                neutral=true pill=Create",
    },
    // Where the move ended is a claim: the run that answered the question
    // has to have landed elsewhere, the one that only raised it nowhere.
    //
    // The shape of the question is the other. A stopped cherry-pick is put
    // down with `--quit` and its tree stashed, so nothing is destroyed and
    // the pill is a click; a stopped rebase has to be aborted (its `--quit`
    // detaches HEAD and orphans the copies it made), so it keeps the hold.
    // `branch=` is empty on purpose: a rebase runs on a detached HEAD.
    Verb {
        name: "switch-stopped",
        when: &[(
            Arg::Starts("main"),
            "switch_stopped code=rebase --abort accept= hold=true bang=false op=rebase branch= log=false",
        )],
        plain: "switch_stopped code=stash accept= hold=false bang=false op=cherry-pick branch=main log=false",
    },
    // One clause fewer: no operation to put down, only the unmerged index
    // the reader's own `--quit` left. The empty `op=` says so — the bar
    // frames like `switch-stopped`'s.
    //
    // `main` is the branch already out: the press moves nothing, so it is
    // turned away before the question (`pressed=false`) and no question was
    // raised (`code=` empty, `bar=false` — both set as a question is asked,
    // in the press's own turn) — a build that asks raises a bar whose answer
    // sends nothing at all.
    Verb {
        name: "switch-conflicted",
        when: &[(
            Arg::Starts("main"),
            "switch_stopped code= accept= hold=false bang=false op= branch=main log=false pressed=false bar=false",
        )],
        plain: "switch_stopped code=stash accept= hold=false bang=false op= branch=main log=false",
    },
    // The one nothing here can clear, so not a question: the press stands
    // the tab in the worktree that has the branch. `bar=false` catches a
    // question bar raised instead — a run that only waited for the worktree
    // would sit out its ceiling saying nothing about why. `:busy` is the
    // same press while this window's commit is out (`out=true`, held by the
    // preset's hook to the run's end), and the press back on the branch that
    // commit runs on (`back=true`, `home=true`): neither writes where it is
    // made and no commit puts a worktree on another branch, so the left
    // menu's `Open` row stays pressable (`live=true`, `back_live=true`) and
    // the press goes. A build whose doors hold one ends where it stood, the
    // press turned away. `lit=`: back on the words of that commit, the
    // graph's current row is the one the pane reads, the tree's own
    // (`RepoPage.lightOwnTree`).
    Verb {
        name: "switch-held",
        when: &[(
            Arg::Ends(":busy"),
            "switch_held stood=true bar=false went=true live=true back=true \
             back_live=true home=true out=true lit=true",
        )],
        plain: "switch_held stood=true bar=false went=true",
    },
    // The mark ahead of the row saying the press raises a question — read
    // from the report, since it is 16px in a full window. The argument
    // names which half of the pair the run is.
    Verb {
        name: "switch-mark",
        when: &[(
            Arg::Ends(":asks"),
            "switch_mark offered=true asks=true want=asks indent=true",
        )],
        plain: "switch_mark offered=true asks=false want=plain indent=*",
    },
    Verb {
        name: "switch-stopped-go",
        when: &[],
        plain: "switch_stopped_landed branch=feature/clash op= conflicts=0 stashes=1 wanted=1 log=false",
    },
    // The same landing, from an unmerged index instead of an operation:
    // not a character apart from `switch-stopped-go`'s, so the proof is
    // the pair's. `switch-conflicted` (no `-go`) claims the empty `op=` as
    // the bar stands, and a run on the wrong preset fails there. `--preset
    // cherry-pick-quit` is the one shape with no operation standing (the
    // reader's own `--quit` left the index); `conflict-staged` cannot
    // stand for it.
    Verb {
        name: "switch-conflicted-go",
        when: &[],
        plain: "switch_stopped_landed branch=feature/clash op= conflicts=0 stashes=1 wanted=1 log=false",
    },
    // The question a press on a remote branch raised over a stopped merge,
    // the reading turned under it — its remote's refspecs taken away from
    // outside, read back as no one's (`owning=nobody`) —, and the pill
    // pressed: the merge put down (`op=`) and the move the press named
    // made, onto `release` (`branch=release`, the question down): the name
    // git gives the reading holds whoever owns it. A build that named a
    // reading no remote owns by its whole name lands on `origin/release`,
    // made then.
    Verb {
        name: "switch-remote-turned",
        when: &[],
        plain: "switch_turned bar=false owning=nobody op= branch=release write_notice open=false",
    },
    // The way cleared under the standing question from this window: the
    // bar stands and asks the plain switch, its line naming what went.
    // `:abort --preset rebase-conflict` empties the tree, so the page lands
    // on HEAD by itself first — a landing that took the question down
    // reads `bar=false`, and one that left the stash words reads
    // `code=stash`. `:resolve --preset cherry-pick-quit` keeps the
    // uncommitted row and has no operation to name.
    Verb {
        name: "switch-cleared",
        when: &[(
            Arg::IsOn("main:abort", "rebase-conflict"),
            "switch_cleared bar=true code=switch neutral=true hold=false op= detail=The rebase has ended.",
        )],
        plain: "switch_cleared bar=true code=switch neutral=true hold=false op= detail=No conflicts are left.",
    },
];
