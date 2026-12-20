//! The verbs about remotes: where a push goes, the mark that decides it,
//! and the forms that set one.
//!
//! Almost none of them can be judged from the picture: a mark, a
//! destination and a row that should have gone are each a few pixels or
//! none at all.

use super::{Arg, Verb};

pub(super) const TABLE: &[Verb] = &[
    // Cloning: three verbs, one road stopped at three places. `folder=`:
    // the box opens with a destination already in it, or it would refuse
    // its own accept button with nothing to say why.
    Verb {
        name: "clone-dialog",
        when: &[],
        plain: "clone dialog=true said=false cloning=false grew=false folder=true",
    },
    // The clone that landed: box down, git done and silent, and the strip
    // gained its tab.
    Verb {
        name: "clone-go",
        when: &[],
        plain: "clone dialog=false said=false cloning=false grew=true",
    },
    // Refused (the destination is the source's own folder): the box stays
    // up quoting git, and no tab.
    Verb {
        name: "clone-refused",
        when: &[],
        plain: "clone dialog=true said=true cloning=false grew=false",
    },
    // The `+` on a REMOTES band gone unavailable around it: a `+` wired to
    // nothing frames like one that opened the form. `folded` reaches the
    // dialog from the rail's cell and must leave the fold standing; the
    // plain run alone passes with that door dead, so the two are a pair.
    Verb {
        name: "nav-add-remote",
        when: &[(
            Arg::Is("folded"),
            "nav_add_remote dialog=true collapsed=true",
        )],
        plain: "nav_add_remote dialog=true",
    },
    // The tag menu's push row, whose chip, hold and colour come off what a
    // remote was last heard to carry; a held one with an empty lease goes
    // out plain, and git refuses the name (`remote::push_tag`). `:drift`
    // waits: the readings come from `ls-remote --tags` after the fetch, so
    // stopping at the fetch photographs the plain row. The pair: plain
    // alone passes an implementation that never reads the remotes, drift
    // alone one that always forces. `v1 --preset tag-hidden` has no line
    // here: origin hides its `v1` from reads, so the look after git's
    // `already exists` finds no tag over there, nothing is reported and the
    // failure stays git's with the log open — the picture judges it.
    Verb {
        name: "push-tag",
        when: &[(
            Arg::Ends(":drift"),
            "push=true code=push --force held=true lease=*",
        )],
        plain: "push=true code=push held=false lease=",
    },
    // The menu's push row, beside `pull`, on a branch the worktree is not
    // on, in the toolbar's forms off that branch's own counts (`--preset
    // others-behind`: `feature/mine` ahead, `feature/split` both ways,
    // `release` behind, `scratch` never sent, `stacked` measured against
    // `main` here, whose row is out and says why under the pointer) — and
    // none on the one it is on, whose door is the toolbar's button. The
    // chip's entrance carries the same row, so the same words; none of it
    // is in the picture but the words.
    Verb {
        name: "push-branch-menu",
        when: &[
            (
                Arg::Ends("feature/mine"),
                "offered=true state=ready code=push held=false blocked=false tip=false \
                 words=to origin/feature/mine",
            ),
            (
                Arg::Ends("feature/split"),
                "offered=true state=diverged code=push --force held=true blocked=false \
                 tip=false words=to origin/feature/split",
            ),
            (
                Arg::Ends("release"),
                "offered=true state=behind code=push --force held=true blocked=false",
            ),
            (
                Arg::Ends("scratch"),
                "offered=true state=publish code=push held=false blocked=false tip=false \
                 words=to…",
            ),
            (
                Arg::Ends("stacked"),
                "offered=true state=stays-here code=push held=false blocked=true tip=true words=to… \
                 says=Cannot push — its upstream is not supported",
            ),
            // `main` beside the worktree's `topic`, marked to this repository
            // (`--preset localbase-dotmark`): out in the same words as `stacked`.
            (
                Arg::WithPreset("localbase-dotmark"),
                "offered=true state=stays-here code=push held=false blocked=true tip=true words=to… \
                 says=Cannot push — its upstream is not supported",
            ),
            // A branch its remote has all of (`--preset github`'s
            // `feature/login`): out where it goes, in the toolbar's words.
            (
                Arg::WithPreset("github"),
                "offered=true state=clean code=push held=false blocked=true tip=true \
                 words=to origin/feature/login says=Nothing to push — origin/feature/login is up to date",
            ),
            (Arg::Ends("main"), "offered=false state="),
        ],
        plain: "push_branch_menu where=*",
    },
    // The question a never-sent branch's row raises names that branch, not
    // the worktree's (`local=` against `head=`).
    Verb {
        name: "push-branch-ask",
        when: &[],
        plain: "push_branch_ask local=scratch head=main remote=origin branch=scratch far=free",
    },
    // Pressed through — held where the far side has commits the branch
    // lacks, the question answered where it was never sent — and judged on
    // the branch's own row: level with where it went, the worktree's
    // branch where it was. Under a hook that turns the push down
    // (`--preset prepush-others`) the run's own answer is the refusal, and
    // the row stays as it was: the one line whose `refused=` is true.
    Verb {
        name: "push-branch-go",
        when: &[(
            Arg::IsOn("feature/mine", "prepush-others"),
            "push_branch_landed refused=true state=ready head=main",
        )],
        plain: "push_branch_landed refused=false state=clean head=main",
    },
    // A branch's deletes that reach the remote, judged on which of the two
    // sides still lists it: the pair leaves neither, the remote reading
    // alone and the remote branch's own row leave the local one.
    Verb {
        name: "delete-both-go",
        when: &[],
        plain: "ref_listed here=false there=false",
    },
    Verb {
        name: "delete-upstream-go",
        when: &[],
        plain: "ref_listed here=true there=false",
    },
    Verb {
        name: "delete-remote-go",
        when: &[(
            Arg::Is("origin/feature/topic-a"),
            "ref_listed here=true there=false",
        )],
        plain: "there=false",
    },
    // The two that take a tag off a remote, judged on the sidebar
    // afterwards: the rebuild answers after the write, so the barrier
    // alone photographs the deleted row. `was=` / `sides=` are the name's
    // reading either side of the press, not a count — the remote half of a
    // name held on both sides takes no row away.
    Verb {
        name: "delete-remote-tag",
        when: &[(
            Arg::Starts("v0.9-theirs"),
            "tag_gone tag=v0.9-theirs was=remote sides= row=-1",
        )],
        plain: "was=both sides=here",
    },
    Verb {
        name: "delete-tag-both",
        when: &[],
        plain: "was=both sides= row=-1",
    },
    // The three deletes a tag's name can want; `sides=` is the reading
    // they come off, so a wrong row and a wrong reading fail apart. Which
    // rows a side offers is core's
    // (`menu::tests::lines::each_tag_row_needs_the_side_it_names`) and the card's
    // use of it `tests/qml/tst_tagcard.qml`'s; these claim the two parts of
    // the record the menu reads (`NavSectionModel.cardOf`): `:remote` that
    // the sides arrived (unread answers `here`, one row instead of three),
    // `:drift` that the lease did. No run for a name on one side only: core
    // and the card test already decide those.
    Verb {
        name: "tag-menu",
        when: &[
            // Every remote read first. Fork and mirror carry the name and
            // origin does not: no remote can be picked unasked, so the row
            // stands out and names who has it (`tag_reach`, the line after
            // `tag_menu`).
            (
                Arg::Is("v3.0-pair:read"),
                "tag_reach reach= offered=true blocked=true push=to origin del=v3.0-pair \
                 why=Several remotes have it: fork, mirror",
            ),
            // Only fork carries it: fork is reached, and the row says so.
            (
                Arg::Is("v0.9-theirs:read"),
                "tag_reach reach=fork offered=true blocked=false push=to origin \
                 del=v0.9-theirs from fork why=",
            ),
            // The greyed `push --delete` row's reason, forced out: the
            // sentence every copy of a name standing apart says, naming
            // the remote the row would reach (`Words.differsFrom`).
            (
                Arg::Ends(":drift:tip"),
                "delete_blocked code=push --delete tip=true aside=true holder= reason=Differs from origin",
            ),
            // One reading, both halves in one line: the push row's second
            // form, and the two rows reaching the remote name greyed
            // (デザイン規約 §左メニューの所作 の削除の表).
            (
                Arg::Ends(":drift"),
                "blocked=remote,both tag_here=true push=true code=push --force held=true lease=*",
            ),
            (
                Arg::Ends(":remote"),
                "sides=both local_del=true remote_del=true both_del=true blocked=none",
            ),
        ],
        plain: "sides=here local_del=true remote_del=false both_del=false blocked=none",
    },
    // The graph row's menu on a tag's chip that draws one remote's reading
    // (`v3.2-split` on HEAD's row is mirror's, the copy here standing a row
    // down): that remote is named on its own, so the card pushes to it and
    // deletes from it (`CommitMenuState.standRow` → `tagAimAt`).
    Verb {
        name: "tag-chip-menu",
        when: &[(
            Arg::Is("v3.2-split@0"),
            "tag_reach reach=mirror offered=true blocked=false push=to mirror \
             del=v3.2-split from mirror why=",
        )],
        plain: "tag_reach reach=*",
    },
    // The far side keeping a branch: `said=` is the sentence built from
    // what core classified (remote, branch, a deletion), `says=` the line
    // naming who said no — a hook over there — and sending the reader to
    // the log for its words (デザイン規約 §答えの要らない報せ).
    // `log=false`: the panel did not come up over the same news;
    // `wrong=false`: the corner's mark is not calling it an error.
    // `tone=danger` is a press turned down and over.
    Verb {
        name: "remote-refused",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                said=origin would not delete main place=GIT COMMANDS \
                says=A rule on origin turned it down — see GIT COMMANDS",
    },
    // The same refusal over a tag: a `push_tag` / `delete_remote_tag`
    // returning a plain failure would put the log up over news the branch
    // reports quietly. `said=` naming the tag is the claim.
    Verb {
        name: "tag-refused",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                said=origin would not delete v1.0 place=GIT COMMANDS \
                says=A rule on origin turned it down — see GIT COMMANDS",
    },
    // A push git will not send. The session fetches on it, so it is a
    // report like the others; `why=true` is our own line, saying what the
    // remote turned out to be.
    Verb {
        name: "push-outdated",
        when: &[],
        plain: "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                said=main was not sent to origin place= says=origin has commits that this push would drop.",
    },
    // The toolbar's push, and over the presets that turn it down only once
    // git runs: the bar's second line says who did and sends the reader to
    // the log (`place=`), where their words are (デザイン規約
    // §答えの要らない報せ). Bare, the write's own boundary.
    Verb {
        name: "push",
        when: &[
            (
                Arg::WithPreset("prepush"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=main was not sent to origin place=GIT COMMANDS \
                 says=The pre-push hook turned it down — see GIT COMMANDS",
            ),
            (
                Arg::WithPreset("toolarge"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=origin would not update main place=GIT COMMANDS \
                 says=The push is larger than origin accepts — see GIT COMMANDS",
            ),
            (
                Arg::WithPreset("checkedout"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=origin would not update main place=GIT COMMANDS \
                 says=origin has main checked out in a working tree of its own — see GIT COMMANDS",
            ),
            // A pre-push hook set in configuration (git 2.54+, the host's
            // line alone: verb-tiers.txt), turning the push down.
            (
                Arg::WithPreset("prepush-config"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=main was not sent to origin place=GIT COMMANDS \
                 says=The pre-push hook turned it down — see GIT COMMANDS",
            ),
            // Another git over there holding the ref's lock, in the words
            // its git hedges it with.
            (
                Arg::WithPreset("remote-lock"),
                "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
                 said=origin would not update main place=GIT COMMANDS \
                 says=Another git process seems to be running on origin — see GIT COMMANDS",
            ),
        ],
        plain: "write_barrier mine=true",
    },
    // The overwrite onto a remote that takes no rewrite: its own rule, not
    // a remote this end found out of date (no fetch follows).
    Verb {
        name: "force-push",
        when: &[(
            Arg::WithPreset("nonff"),
            "write_notice open=true clears=true why=true tone=danger log=false wrong=false \
             said=origin would not update main place=GIT COMMANDS \
             says=origin does not take pushes that rewrite its history — see GIT COMMANDS",
        )],
        plain: "write_barrier mine=true",
    },
    // A push refused (`--preset diverged`: the remote moved on), then the
    // overwrite: the button's `!` goes only with a push that landed.
    Verb {
        name: "push-retry",
        when: &[],
        plain: "push_retry cleared=true",
    },
    // Which remote a push goes to: `local=true` is the repository's own
    // config holding the mark. The run ends once `checkout.defaultRemote`
    // names the remote too (the two keys arrive in one snapshot), which is
    // `origin=` on the line.
    Verb {
        name: "push-default",
        when: &[],
        plain: "push_default local=true",
    },
    // Where the toolbar says the push is going (the button's tooltip).
    // `--preset forkmark`: the branch tracks `origin` and its own mark
    // sends pushes to `fork`, which git weighs first (git-config(5)) — a
    // label from `remote.pushDefault` and the upstream says `origin/main`
    // here. `state=elsewhere`: the fork holds nothing yet, so nothing here
    // tracks the branch over there. `--preset forkdiverged`: it does, and
    // the fork's own counts decide — `ready` against origin, `diverged`
    // against the fork. With neither mark set the upstream is the
    // destination.
    Verb {
        name: "push-target",
        when: &[
            (
                Arg::Is("forkmark"),
                "push_target label=fork/main state=elsewhere branch_mark=fork",
            ),
            (
                Arg::WithPreset("forkdiverged"),
                "push_target label=fork/main state=diverged branch_mark=fork",
            ),
            // Measured against the branch here called `origin/base`: the
            // mark sends it to origin/topic, level with it — not to
            // origin's `base`, which the status's name for it reads like.
            (
                Arg::WithPreset("localbase-marked"),
                "push_target label=origin/topic state=clean branch_mark=origin",
            ),
            // Tracking origin's own `base` beside the branch here that took
            // the short name: named as the send names it, not as git
            // status shortens it (`remotes/origin/base`).
            (
                Arg::WithPreset("localbase-beside"),
                "push_target label=origin/base state=ready branch_mark= repo_mark=origin \
                 tracks=origin/base",
            ),
        ],
        plain: "push_target label=origin/main state=ready branch_mark=",
    },
    // A hand on that button: `tip=true` the words up (`tipDelayMs` waited
    // out), `mode=` which sentence (`ready` what a push sends, `diverged`
    // what the overwrite drops), and the counts it says, per fixture —
    // `forkdiverged`'s are the fork's, where origin's read `ahead=1
    // behind=0`.
    Verb {
        name: "push-hover",
        when: &[
            (
                Arg::WithPreset("diverged"),
                "push_hover tip=true mode=diverged ahead=1 behind=1",
            ),
            (
                Arg::WithPreset("forkdiverged"),
                "push_hover tip=true mode=diverged ahead=1 behind=1",
            ),
            // Measured against a branch here, marked to no remote — or marked
            // to this repository itself: out, and the tip says why.
            (
                Arg::WithPreset("localbase"),
                "push_hover tip=true mode=stays-here",
            ),
            (
                Arg::WithPreset("localbase-dotmark"),
                "push_hover tip=true mode=stays-here",
            ),
        ],
        plain: "push_hover tip=true mode=ready ahead=1 behind=0",
    },
    // A remote's own menu: `greyed=` because the marked remote's mark row
    // stands greyed, which its picture alone tells from a live one only by
    // shade; `open=true` since an unopened menu photographs as the sidebar.
    // `rows=4`: the URL, the mark, `remote remove` and `Hide`.
    Verb {
        name: "remote-menu",
        when: &[(
            Arg::Ends(":marked"),
            "remote_menu open=true rows=4 greyed=1",
        )],
        plain: "remote_menu open=true rows=4 greyed=0",
    },
    // A remote taken away from its own menu: `gone=` the name left the
    // configured remotes, `rows=0` none of its rows is listed behind the
    // write, and the row pressed was the plain delete (`presses=2`) — what
    // a picture of a sidebar cannot tell from a remote folded away.
    Verb {
        name: "remove-remote",
        when: &[],
        plain: "remove_remote gone=true rows=0 presses=2",
    },
    // The form, and whether its box came up in the state the
    // repository is actually in.
    Verb {
        name: "remote-url",
        when: &[(Arg::Ends(":marked"), "remote_url dialog=true box=true")],
        plain: "remote_url dialog=true box=false",
    },
    // The surface a first push raises, read in the turn of the press: the
    // question alone where there is a remote to send to.
    Verb {
        name: "publish",
        when: &[
            // No remote yet: the press opens the remote dialog by itself, on
            // the name `origin`.
            (
                Arg::WithPreset("noremote"),
                "publish state=publish dialog=true name=origin",
            ),
            // An ask of the far side that failed, said as no answer of its:
            // what the line under the question becomes once it is back.
            (
                Arg::WithPreset("publish-unreachable"),
                "publish asked state=unreachable says=Asking origin failed — it may already have that branch.",
            ),
        ],
        plain: "publish state=publish dialog=false",
    },
    // The first push against the three shapes a name on the far side can
    // wear, read as a set (any one alone passes an implementation that
    // always says the same): `taken` refused (pill held, leased against
    // the far side), `carried` lands and moves somebody else's branch on,
    // `outsider` the name is there but its commit is not in this
    // repository. An opening fetch would bring that commit in and turn
    // `outsider` into `refused`; `verify::seed` holds it off and this row
    // says so (seeded, REMOTES lists three of origin's branches — `main`,
    // `taken`, `carried` — where a fetched window lists four). The picture
    // tells none of the three apart. `plain` claims only that the check
    // answered, so an argument nobody measured stays green.
    Verb {
        name: "publish-taken",
        when: &[
            (
                Arg::Is("outsider"),
                "publish settled far=unknown code=push hold=false alert=true lease=false theirs=0",
            ),
            (
                Arg::Is("carried"),
                "publish settled far=fast-forward code=push hold=false alert=false lease=false \
                 theirs=0",
            ),
            (
                Arg::OneOf(&["", "taken"]),
                "publish settled far=refused code=push -f hold=true alert=false lease=true \
                 theirs=1",
            ),
        ],
        plain: "publish settled far=*",
    },
    // The refusal with a hand on its pill, whose tip alone says what the
    // overwrite drops; `far=` / `theirs=` pin the fixture behind the count.
    Verb {
        name: "publish-tip",
        when: &[(
            Arg::OneOf(&["", "taken"]),
            "publish_tip tip=true far=refused theirs=1",
        )],
        plain: "publish_tip tip=true far=*",
    },
    // The answer given; the line goes out in the turn of the press. With
    // no argument the branch is one no remote holds, so `far=free` pins
    // the fixture (the gone bar looks the same either way); other branches
    // claim only that a classification arrived. git cannot send `outsider`,
    // so that run fails on `write failed`.
    Verb {
        name: "publish-go",
        when: &[(
            Arg::Is(""),
            "publish answering far=free unsure=false answerable=true",
        )],
        plain: "publish answering far=*",
    },
    // The remote named in the dialog, then the same question over it, asked
    // of a URL nothing answers at: the bar says it could not ask
    // (`unsure=true`) and takes the answer all the same. A remote that
    // answers holds nothing yet (`far=free`, a run made by hand).
    Verb {
        name: "publish-new-go",
        when: &[(
            Arg::Has("pgg-nowhere"),
            "publish answering far=unreachable unsure=true answerable=true",
        )],
        plain: "publish answering far=free unsure=false answerable=true",
    },
    // The destination list with the mark in it: `marked=` is the field the
    // rows read. The plain `publish-remotes` run is the unmarked half.
    Verb {
        name: "publish-remotes-marked",
        when: &[],
        plain: "publish_remotes open=true marked=true",
    },
    // What the bar wears on its way out after the ✕: the shot comes once
    // it has gone, so an empty band in the wrong colour frames like one
    // that kept its question. Read in the turn of the press — `shut=false`
    // says the bar was still up. `neutral=` (the accent: it asks where a
    // branch goes) and `code=push` come off the flow's bindings; both fall
    // off a bar re-dressed at the press, and so do the words.
    Verb {
        name: "publish-dismiss",
        when: &[],
        plain: "ask_dismissed shut=false words=true detail=true code=push neutral=true",
    },
    // The question of what a branch is measured against: `there=` is
    // whether the typed name is one this repository holds. `:missing`
    // types a name no demo repository carries, answerable all the same —
    // the next push makes it (`UpstreamFlow.targetIsThere`).
    // The pair: plain alone passes an implementation that reads nothing,
    // `:missing` alone one that never looks at the refs. A bare `:` empties
    // the name: on a branch with an upstream the question turns into taking
    // it off, held as the plain delete's two presses; on one without
    // (`scratch`, as it opens and emptied) it stays the `Set` question — the
    // pair again, against a bar that turns everywhere and one that never does.
    // The `scratch` pair also reads the bar's line: emptied, it asks for a
    // name; opened, it names the branch the name makes.
    Verb {
        name: "set-upstream",
        when: &[
            (Arg::Ends(":missing"), "there=false answerable=true"),
            (
                Arg::Is("scratch"),
                "name=scratch there=false answerable=true unsetting=false pill=Set presses=0 \
                 says=origin/scratch has not been fetched here; a push sends this branch there.",
            ),
            (
                Arg::Is("scratch:"),
                "name= there=false answerable=false unsetting=false pill=Set presses=0 \
                 says=Enter the upstream.",
            ),
            (
                Arg::Ends(":"),
                "name= there=false answerable=true unsetting=true pill=Unset presses=2",
            ),
        ],
        plain: "there=true answerable=true unsetting=false pill=Set presses=0",
    },
    // The BRANCH card's row that takes an upstream off, through each door
    // (`chip:` is the graph row's), on a gone one (`--preset gone`), on a
    // branch here (`stacked` tracks `main`, `remote = .` — the listing
    // names it apart from a reading), and where there is none (`scratch`):
    // the seat is core's answer, the words (no chip) name the upstream, and
    // the gesture is the plain delete's.
    Verb {
        name: "unset-upstream",
        when: &[
            (Arg::Is("scratch"), "unset_upstream where=row offered=false"),
            (
                Arg::Is("stacked"),
                "unset_upstream where=row offered=true code= presses=2 plain=true \
                 words=Unset upstream main",
            ),
            (
                Arg::Starts("chip:"),
                "unset_upstream where=chip offered=true code= presses=2 plain=true \
                 words=Unset upstream origin/*",
            ),
        ],
        plain: "unset_upstream where=row offered=true code= presses=2 plain=true \
                words=Unset upstream origin/*",
    },
    // Pressed through: the listing the write's refresh publishes names no
    // upstream for the branch, listed or gone.
    Verb {
        name: "unset-upstream-go",
        when: &[],
        plain: "unset_upstream_landed refused=false upstream=",
    },
    // The name box's list: the box opens one only when it has rows
    // (`AppCombo.hasList`), so `open=true` is the list plumbed. What is in
    // it is the picture's (overlay.png), with `rows=` to count by.
    Verb {
        name: "set-upstream-list",
        when: &[],
        plain: "open=true",
    },
    // Answered, and judged before the press: the write barrier says the
    // config landed, and this says the question was answerable when it
    // was answered.
    Verb {
        name: "set-upstream-go",
        when: &[(
            Arg::Ends(":"),
            "answerable=true unsetting=true pill=Unset presses=2",
        )],
        plain: "there=true answerable=true unsetting=false pill=Set presses=0",
    },
    // The first push's question answered from its name box instead of the
    // pill (デザイン規約 §立っている質問は 1 か所で聞く), on `publish-go`'s
    // line; the write barrier says the key reached the pill's run. Not for
    // a held question (`taken`): a keystroke is not a hold, so that run
    // waits out the watchdog by rule.
    Verb {
        name: "publish-enter",
        when: &[],
        plain: "publish answering far=free unsure=false answerable=true",
    },
    // The same from the name box: the run raises the box's own `accepted`
    // and nothing else, so the write barrier is the claim — a build where
    // Enter reaches nothing waits out the watchdog.
    Verb {
        name: "set-upstream-enter",
        when: &[],
        plain: "there=true answerable=true",
    },
    // The toolbar with an upstream the far side has not got yet
    // (`tracked=false`): the press reopens the destination question, and
    // what is read is that it opened on the name the branch was just
    // pointed at, not the guess.
    Verb {
        name: "publish-upstream",
        when: &[(
            Arg::Is(""),
            "publish upstream=origin/brand-new tracked=false state=publish \
             remote=origin branch=brand-new",
        )],
        plain: "tracked=false state=publish",
    },
    // The `pull` row on the current branch, on its upstream, on a branch
    // the worktree is not on (`--preset others-behind`'s `release`) and on
    // that branch's upstream (`origin/release`), on a remote read only by
    // branches of other names (`--preset upstream-shapes`' `origin/base`,
    // read by `topic-a` and `topic-b`, its line naming `topic-a`), and on a
    // remote nothing here tracks, which must not carry it (a pull there
    // would move a branch the row does not stand for). `into=`: every
    // offered row names the branch that moves — `main` on its upstream's
    // row, `release` on its, `topic-a` on `origin/base`'s. `runs=` tells
    // `git pull` from the fast-forward, which the picture cannot.
    Verb {
        name: "pull-menu",
        when: &[
            (
                Arg::Is(""),
                "pull_menu open=true kind=branch pull=true code=pull sentence=true runs=here \
                 into=main",
            ),
            (
                Arg::Is("origin/main"),
                "pull_menu open=true kind=remote pull=true code=pull sentence=true runs=here \
                 into=main",
            ),
            (
                Arg::Is("release"),
                "pull_menu open=true kind=branch pull=true code=pull sentence=true runs=aside \
                 into=release",
            ),
            (
                Arg::IsOn("origin/release", "others-behind"),
                "pull_menu open=true kind=remote pull=true code=pull sentence=true runs=aside \
                 into=release",
            ),
            (
                Arg::IsOn("origin/base", "upstream-shapes"),
                "pull_menu open=true kind=remote pull=true code=pull sentence=true runs=aside \
                 into=topic-a",
            ),
        ],
        plain: "pull_menu open=true kind=remote pull=false",
    },
    // The same row where git would turn the press down: both sides of the
    // tree moved (`--preset diverged`; bringing them together is a choice,
    // so the same with `pull.rebase` set), a branch aside with
    // commits of its own (`--preset others-behind`'s `feature/mine`), or
    // one another worktree has out (`--preset tracked-elsewhere`'s
    // `feature/topic-a`). The row is out and its tooltip says where to go.
    // The sidebar's row and the graph chip's get the answer from the same
    // place, but a run through one says nothing about the other. Under a
    // stopped merge (`--preset others-merging`) every row is out with the
    // one sentence, `git pull`'s and the fast-forward's alike.
    Verb {
        name: "pull-blocked",
        when: &[
            (
                Arg::WithPreset("others-merging"),
                "offered=true blocked=true tip=true says=Finish merging first",
            ),
            (
                Arg::Is("chip"),
                "pull_blocked where=chip offered=true blocked=true tip=true \
                 says=The branches have diverged, so pick the remote branch and rebase onto it",
            ),
            (
                Arg::Is("feature/mine"),
                "pull_blocked where=row offered=true blocked=true tip=true \
                 says=Cannot fast-forward — it has commits not on origin/feature/mine",
            ),
            // Both entrances, on the one fixture whose branch has an
            // upstream and a worktree holding it (`--preset
            // tracked-elsewhere`): without the upstream the product offers
            // no pull at all, so the row's form over another preset waits
            // out its ceiling.
            (
                Arg::Is("chip:feature/topic-a"),
                "pull_blocked where=chip offered=true blocked=true tip=true \
                 says=Checked out in another worktree — topic",
            ),
            (
                Arg::Is("feature/topic-a"),
                "pull_blocked where=row offered=true blocked=true tip=true \
                 says=Checked out in another worktree — topic",
            ),
        ],
        plain: "pull_blocked where=row offered=true blocked=true tip=true \
                says=The branches have diverged, so pick the remote branch and rebase onto it",
    },
    // Any row a stopped operation greys, its reason under the pointer:
    // out for core's `standing`, saying to finish the operation first —
    // under the stopped merge (`--preset others-merging`) by its name, off
    // whichever menu the door opens. The run is the picture of the row's
    // own seat, a card's row with its card open.
    //
    // …and a remote row's own `push --delete`, on a reading no one remote
    // owns (`unowned`) and on one its remote fetches from no branch
    // (`branchless`): the row lead's `owning` reached the menu
    // (`menu::Why::branch_there`). On a reading two remotes fetch into
    // (`--preset shared-reading`) it greys in a word of its own.
    Verb {
        name: "greyed-tip",
        when: &[
            (
                Arg::IsOn(
                    "remote:delete-remote-branch:origin/feature/remote-only",
                    "shared-reading",
                ),
                "greyed_tip where=remote row=delete-remote-branch card=false blocked=true \
                 why=shared tip=true says=origin/feature/remote-only belongs to both mirror \
                 and origin — fix the remote settings",
            ),
            (
                Arg::IsOn("remote:delete-remote-branch:gone/main", "orphan"),
                "greyed_tip where=remote row=delete-remote-branch card=false blocked=true \
                 why=unowned tip=true \
                 says=gone/main belongs to no remote in this repository",
            ),
            // A local branch's delete over there greys by whose its upstream
            // is: `review` tracks `prs/12` (`RefMenuFacts.overThere`).
            (
                Arg::IsOn("ref:delete-remote-branch:review", "pull-refs"),
                "greyed_tip where=ref row=delete-remote-branch card=false blocked=true \
                 why=branchless tip=true \
                 says=prs/12 comes from refs/pull/12/head on origin, not from a branch",
            ),
            (
                Arg::IsOn("remote:delete-remote-branch:prs/12", "pull-refs"),
                "greyed_tip where=remote row=delete-remote-branch card=false blocked=true \
                 why=branchless tip=true \
                 says=prs/12 comes from refs/pull/12/head on origin, not from a branch",
            ),
            (
                Arg::WithPreset("others-merging"),
                "blocked=true why=standing tip=true says=Finish merging first",
            ),
        ],
        plain: "blocked=true why=standing tip=true says=Finish *",
    },
];
