//! Who a commit is by, and the boxes that say so — the identity dialog
//! and its badge, the signature, the caret in a message box, and the
//! settings card the avatar list comes down inside.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // The caret is the whole of these: a hook that never reached the box
    // leaves the resting colour, which is a real state. `lit=` is that
    // colour; `focused=` alone answers the run's own ask. The box at rest,
    // with words in it, is the other side.
    Verb {
        name: "edit-message-focus",
        when: &[],
        plain: "message_focus pane=details focused=true lit=true",
    },
    Verb {
        name: "wip-message-focus",
        when: &[],
        plain: "message_focus pane=wip focused=true lit=true",
    },
    Verb {
        name: "wip-message",
        when: &[],
        plain: "message_focus pane=wip focused=false lit=false",
    },
    // HEAD's message typed anew over a stage that takes back all HEAD
    // changed (`--preset undone`): the save is an amend, which git would
    // refuse, so it is greyed with the commit button's reason. The run
    // waits on the tip alone, so `enabled=` is what the button was.
    Verb {
        name: "edit-message-refused",
        when: &[],
        plain: "save_refused enabled=false tip=true \
                why=Amending would leave the last commit empty — what is staged undoes it",
    },
    // HEAD's message saved: the pane on the commit the save made, its boxes
    // at rest. Turned down by the repository's own hook (`hooked`), the
    // commit as it was and the boxes holding what was typed, taking keys
    // again to send it anew (`keys=true row=true`). The plain row is what a
    // save with any other words ends on.
    Verb {
        name: "reword",
        when: &[
            (
                Arg::IsOn("reworded", "hooked"),
                "message_saved subject=feat: add the app box=reworded keys=true row=true \
                 told=The commit was not made",
            ),
            (
                Arg::Is("reworded"),
                "message_saved subject=reworded box=reworded keys=true row=false told=",
            ),
        ],
        plain: "keys=true row=false told=",
    },
    // The same HEAD left and opened again: `kept=true` is git's answer
    // that the amend empties still standing as the run came back — the
    // state a binding loop on the return needs (`verify::loops` reads
    // those); `empties=true` is the answer git gave again.
    Verb {
        name: "amend-again",
        when: &[],
        plain: "amend_again kept=true in_view=true empties=true",
    },
    // A press elsewhere takes that caret back out, and the save row it put
    // up with it. `stood=true` is the caret having been in at all: a hook
    // that never reached the box would read the row down as well.
    Verb {
        name: "edit-message-away",
        when: &[],
        plain: "message_away stood=true row=false caret=false page=true",
    },
    // A dialog that stayed open because the write did not take looks
    // like one nobody answered; the `*Saved=` flags say which half landed.
    Verb {
        name: "identity",
        when: &[],
        plain: "identity state=missing dialog=true nameSaved=false emailSaved=false unsaved=false",
    },
    // The window found no identity where no repository is, the tab found
    // the one its repository includes: a commit there works, so the start
    // asks nothing and the band marks nothing. `tab=ready` is the run having
    // set up what it is about — git's answer that it can record both
    // people, apart from a read that failed (`unread`), which would ask
    // nothing and mark nothing too.
    Verb {
        name: "identity-included",
        when: &[],
        plain: "identity_included window=missing tab=ready dialog=false badge=false",
    },
    // No tab, and no identity where no repository is: nothing has said a
    // commit would fail anywhere, so the start asks nothing and the band
    // marks nothing. `window=missing` is the run having set up what it is
    // about.
    Verb {
        name: "identity-no-tab",
        when: &[],
        plain: "identity_no_tab window=missing tabs=0 dialog=false badge=false",
    },
    Verb {
        name: "identity-half",
        when: &[],
        plain: "state=ready dialog=true nameSaved=true emailSaved=false unsaved=true",
    },
    // Forced hovers: a hook that never reached its target photographs
    // the resting state. `tip=` is what stands: the identity state's
    // card (`BandStateGroup.stateCardOpen`), the signature mark's tip
    // (`TipAsk.shown`).
    Verb {
        name: "identity-tip",
        when: &[],
        plain: "identity_tip unsaved=true badge=true tip=true",
    },
    // `code=E` is the verdict no key can check, which only
    // `--preset errsig` holds: the verb fails on any other preset.
    Verb {
        name: "signature-tip",
        when: &[],
        plain: "signature_tip code=E tip=true",
    },
    // The merge editor list's loading and settled forms, each reached
    // causally, not by a millisecond window. `typing=`: the field's own
    // press brings the list down with the caret left in the box.
    Verb {
        name: "settings-tools-loading",
        when: &[],
        plain: "settled=false loading=true open=true typing=true",
    },
    Verb {
        name: "settings-tools",
        when: &[],
        plain: "settled=true loading=false open=true typing=true",
    },
    // Enter on each side of that list, in one run (デザイン規約
    // §選ぶ欄と打つ欄). `stood=`: with the list down, Enter is the list's
    // and the screen stays; `left=`: the next press, list gone, leaves.
    Verb {
        name: "settings-tools-enter",
        when: &[],
        plain: "merge_editor_enter stood=true left=true",
    },
    // Which git the app runs, and what that binary answered. The sentence
    // under the box takes a subprocess to arrive, so a run shot as the
    // path went in frames "Asking for the version…".
    //
    // No argument: box and store empty (a fresh settings directory), and
    // the git on `PATH` answered. Which version is never claimed — the
    // container runs the minimum, a desk the newest, and `--old-git` hands
    // a run an old one; every row claims its run of flags.
    //
    // `in-use` picks the git already in force, `other` the second one
    // (`--other-git`): both go in as the chooser answers
    // (`autoPickGitPath`). With the screen up the second one only waits for
    // the way out (`runs=false waits=true`; `settings-git-leave` takes it),
    // and `undo` picks it and presses `Undo`, which leaves what the bare
    // verb leaves. `undo=` is that button standing: for a box changed
    // since the screen opened, so not for `stored-missing`.
    // `undo-tip` rests the hand on it: `told=` is its tip out, ending on the
    // path it goes back to — for a box that was empty, `PATH`'s git.
    //
    // A path with nothing at its end must be refused as *missing*, not as
    // "it ran and said something else", and waits for nothing.
    //
    // Every row says `named=true native=false`: the box has a placeholder,
    // and no backslash in its value or that placeholder, on Windows too —
    // the placeholder is the OS's path, and `stored-missing` seeds the
    // file with the OS's separators. That the file keeps them through the
    // way out's write is read off the file after the run
    // (`super::super::seed::stored_path_kept`).
    Verb {
        name: "settings-git-path",
        when: &[
            (
                Arg::Is(""),
                "git_path shown= stored= named=true native=false answered=true runs=true waits=false undo=false told=false",
            ),
            (
                Arg::Is("undo"),
                "git_path shown= stored= named=true native=false answered=true runs=true waits=false undo=false told=false",
            ),
            (
                Arg::Is("in-use"),
                "named=true native=false answered=true runs=true waits=false undo=true told=false",
            ),
            (
                Arg::Is("other"),
                "named=true native=false answered=true runs=false waits=true undo=true told=false",
            ),
            (
                Arg::Is("undo-tip"),
                "named=true native=false answered=true runs=false waits=true undo=true told=true",
            ),
            (
                Arg::Is("stored-missing"),
                "named=true native=false answered=false runs=false waits=false undo=false told=false state=missing",
            ),
        ],
        plain: "named=true native=false answered=false runs=false waits=false undo=true told=false state=missing",
    },
    // The process chapter's box, typed and read back off the store. With
    // no argument the box is emptied: the default count is the machine's
    // own (a third of its threads), so the line says `default=true`.
    Verb {
        name: "settings-processes",
        // Three, which no machine defaults to (floor four, ceiling eight),
        // so `default=false` holds on every machine.
        when: &[(Arg::Is("3"), "git_processes concurrency=3 default=false")],
        plain: "default=true",
    },
    // The refresh chapter, worked and read back off the store, with what
    // the chooser shows and which boxes stand beside it (a box that is not
    // there is an absence a picture leaves to the eye). A fresh store reads
    // at the default bounds and reads the other worktrees automatically; a
    // ceiling typed under its floor comes back as the floor.
    Verb {
        name: "settings-refresh",
        when: &[
            (
                Arg::Is("2:30:auto:3:90"),
                "settings_refresh refresh=2-30 worktrees=auto worktrees_bounds=3-90 worktrees_secs=30 shown=Automatic boxes=bounds",
            ),
            (
                Arg::Is("::fixed:20"),
                "settings_refresh refresh=5-15 worktrees=fixed worktrees_bounds=5-45 worktrees_secs=20 shown=Fixed boxes=every",
            ),
            (
                Arg::Is("::off"),
                "settings_refresh refresh=5-15 worktrees=off worktrees_bounds=5-45 worktrees_secs=30 shown=Off boxes=none",
            ),
            (
                Arg::Is("20:10"),
                "settings_refresh refresh=20-20 worktrees=auto",
            ),
        ],
        plain: "settings_refresh refresh=5-15 worktrees=auto worktrees_bounds=5-45 worktrees_secs=30 shown=Automatic boxes=bounds",
    },
    // The way out over the chapter's bound boxes left unfinished, both
    // pairs set off their defaults first (7-20, 9-60): what each box held
    // is what the store keeps — an emptied box its default, a typed one
    // its number — whichever pair the close writes first.
    Verb {
        name: "settings-refresh-leave",
        when: &[(
            Arg::Is("3::7:"),
            "settings_refresh_leave refresh=3-15 worktrees=auto worktrees_bounds=7-45 worktrees_secs=30 open=false",
        )],
        plain: "settings_refresh_leave refresh=5-15 worktrees=auto worktrees_bounds=5-45 worktrees_secs=30 open=false",
    },
    // A window narrower than the screen's block, set in the middle of one
    // stage of what it gives up: the chapters' column, then the air left
    // of the rail, then the rail, then the bar's lane. Each stage's row
    // has the ones before it at their least and the ones after at full,
    // so a reversed order, a lead that falls past the `✕`'s inset, or a
    // floor the REFRESH row no longer keeps reads as another word. `at=`
    // (the window's width, which the fonts set) is left unasked. The
    // plain row names no stage and no run can say it: an argument that
    // is not a stage fails.
    Verb {
        name: "settings-narrow",
        when: &[
            (
                Arg::Is("column"),
                "settings_narrow stage=column lead=full rail=full column=between content=inside title=level",
            ),
            (
                Arg::Is("lead"),
                "settings_narrow stage=lead lead=between rail=full column=least content=inside title=level",
            ),
            (
                Arg::Is("rail"),
                "settings_narrow stage=rail lead=least rail=between column=least content=inside title=level",
            ),
            (
                Arg::Is("lane"),
                "settings_narrow stage=lane lead=least rail=least column=under content=lane title=level",
            ),
        ],
        plain: "settings_narrow stage=column|lead|rail|lane",
    },
    // The way out taken once another git is picked: the first press closes
    // the screen, the window names that git's version, and the tab in front
    // opens again, once, on it.
    Verb {
        name: "settings-git-leave",
        when: &[],
        plain: "settings_git_leave open=false reopened=1 runs=true",
    },
    // The rail between the two categories, which no other verb travels
    // (the rest name a category before the screen is up); both halves of
    // the move are in the line.
    Verb {
        name: "settings-switch",
        when: &[],
        plain: "settings_switch was_app=true app=false git=true",
    },
    // The screen's own way out, which `✕` and Escape both call: it was up,
    // and it went. `unsaved=0`: the way out stops for an unsaved identity,
    // and boxes drift from git's late, repeated answers on their own — a
    // screen that called that an edit would warn about work nobody did.
    // The argument names the category (the git one holds both such
    // chapters). `save=false`: a Save lit over untouched boxes offers to
    // hand git its own answer.
    Verb {
        name: "settings-escape",
        when: &[],
        plain: "settings_escape unsaved=0 global=false repo=false save=false was_open=true now_open=false",
    },
    // The screen's words taken from the air around them: every place in
    // the air must reach a value, one press per place.
    //
    // `all=` / `reach=` / `hand=` as in verbs.md §面の掃き. `shown=`: the
    // category off screen has its fields hidden and `SweepPad` steps over
    // them, so the wrong one sweeps an empty column — hence keyed on the
    // argument, which is the category.
    //
    // `release=` is the hand that gives the keyboard back when a press
    // lands where nothing takes it. The run (no pointer) can only say it
    // stands; `tests/qml/tst_fieldrelease.qml` asks the rest with a real
    // one.
    //
    // One row per argument, each carrying the whole line: a row wins
    // outright over `plain`, so a row holding only the half that differs
    // would stop asking for `all=`.
    Verb {
        name: "settings-sweep",
        when: &[
            (
                Arg::OneOf(&["", "app"]),
                "settings_sweep all=true caret=true hand=true cat=app shown=true release=true version=true",
            ),
            // The git category stops before `version=`: the chip belongs to
            // the app one, and here it would claim how fast `git --version`
            // came back.
            (
                Arg::Is("git"),
                "settings_sweep all=true caret=true hand=true cat=git shown=true release=true",
            ),
        ],
        plain: "settings_sweep all=true caret=true hand=true",
    },
    // The same way out over an unsaved identity: the screen stays, sends
    // the reader to the chapter and arms its `✕` — it has no foot to ask
    // in. `save=true`: the typing that stops the way out is the one that
    // lights the button the reader is sent to.
    Verb {
        name: "settings-leave",
        when: &[],
        plain: "settings_leave unsaved=1 save=true asked=true open=true",
    },
    // The git category's two groups, the tallest this screen gets. The
    // pair (with `settings-repo-pick`) splits the claim, since a row is
    // one substring. With no argument this one takes the reach (the
    // chapters' `contentHeight` reads `implicitHeight`, `SettingsDialog.qml`).
    // With an argument it switches to another repository, and the boxes
    // must follow — else the screen offers to write the wrong thing into
    // the one now named above it. `matches=` cannot say so, read off the
    // same answer the boxes are filled from, so the boxes are named: the
    // run goes from a repository with an address of its own
    // (`mailmapped-identity`) to one with the demo's.
    Verb {
        name: "settings-repo",
        when: &[(Arg::Is(""), "settings_fit reach=true")],
        plain: "repo_config rows=2 state=ready matches=true save=false open=false \
                local=Demo User|demo@example.com shown=Demo User|demo@example.com",
    },
    // This one takes the read and the list. `state=ready`: empty boxes
    // cannot tell "sets nothing of its own" from "the read never landed".
    // `rows=2`: both open repositories reached the chooser. `save=false`
    // is its own claim, not a spelling of `matches=` — this Save asks for
    // no filled boxes (emptying one takes an override out), so only the
    // touch keeps it dark.
    Verb {
        name: "settings-repo-pick",
        when: &[],
        plain: "repo_config rows=2 state=ready matches=true save=false open=true",
    },
    // The same group's line-ending chapter, picked. `were=` is what the
    // repository held before — `false`, as every demo repository is built
    // (`demo::repo`). `scope=local` is the only level: the screen writes
    // `core.autocrlf` into the picked repository alone (`LineEndingField.qml`).
    Verb {
        name: "settings-eol",
        when: &[
            (
                Arg::Is("input"),
                "line_endings scope=local state=ready were=false held=input",
            ),
            // The row that writes nothing falls back to the machine's value,
            // so the line stops before `effective=`.
            (
                Arg::Is("inherited"),
                "line_endings scope=local state=ready were=false held=",
            ),
        ],
        plain: "line_endings scope=local state=ready were=false",
    },
    // The avatar list on the settings screen. Its neighbours
    // `avatar-settings` and `avatar-row-lit` have no row: each waits on the
    // state itself. The list is a popup in overlay.png,
    // judged as `commit-menu` is. Three popups: the modal card's dimmer,
    // the card, and the list inside it — which a press outside closes, so
    // the frame is the scene's (`yield=true`).
    Verb {
        name: "avatar-combo",
        when: &[],
        plain: "overlay saved=true popups=3 yield=true",
    },
    // The row held away. The run waits for it to go; what it left behind is
    // the claim: an empty list, and the graph's rows, which wore the
    // picture, bare of it (`bared=true`).
    Verb {
        name: "avatar-remove",
        when: &[],
        plain: "avatar_card rows=0 painted=false lit=false combo=false removed=true bared=true",
    },
    // The picture filed against the details' author: a refused one still
    // completes the run, with the identicon in the picture.
    Verb {
        name: "avatar-assign",
        when: &[],
        plain: "details=true",
    },
    // A file that is no picture, handed over as the picker's answer: the
    // chapter says why under the box, and files nothing.
    Verb {
        name: "avatar-refused",
        when: &[],
        plain: "avatar_refused kind=unreadable rows=0 \
                said=This file is not a PNG or a JPEG that can be read.",
    },
    // Enter in that box opens the file picker (the app's `SettingsAppPane`),
    // the platform's own window and in neither PNG (as `open-picker`).
    // `who=` is the guard the button beside the box wears: a picker opened
    // over nobody files its answer against an empty address.
    Verb {
        name: "avatar-enter",
        when: &[],
        plain: "avatar_enter who=true picker=true",
    },
    // The badge opens the settings on the author it was pressed on: the
    // address in the box is that commit's author's, and the keyboard is on
    // `Choose avatar…`. Both stand under the view's foot, in no picture.
    Verb {
        name: "avatar-badge",
        when: &[],
        plain: "avatar_badge focused=true who=demo@example.com",
    },
    // The badge's sentence names its address, handed in late (`%1`):
    // `named=` reads the tip against the author it was opened over.
    Verb {
        name: "avatar-tip",
        when: &[],
        plain: "avatar_tip tip=true named=true",
    },
];
