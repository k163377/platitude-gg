//! The usage page's `verify-ui` section: the options, and a paragraph for
//! each verb not judged the ordinary way (its screenshot, and git having
//! refused nothing).

// No `"\` continuation on the opening line (see `demo_repo`).
pub(super) const VERBS: &str = "  verify-ui <verb> [arg] [options]
      perf none|details|diff|scroll|scroll-none|font-walk --preset perf (and
      perf colour|diff-scroll|sequence --preset perf-sequence) checks the
      performance driver's visible state; offscreen timings are not
      benchmarks.
      Build the app (release), run it headless (offscreen QPA) against a
      repository, fire _PGG_AUTO_ACT=<verb> / _PGG_AUTO_ACT_ARG=<arg>, and
      judge the run by its 'screenshot saved=true' stderr line and by
      whether git refused any of the writes it made.
      The verb `solo` is run with this process holding the config
      directory's lock, so the app it starts is a second instance; that
      run is judged on reporting that it was turned away as well.
      The verb `details-fit` is judged on its own report too: a details
      pane whose column runs off the right of the window frames exactly
      like one that fits, so the picture cannot answer it. So is
      `window-fill`: a maximised window fills the screen, leaving no
      desktop beside it for an unpainted edge to show against. Its `log`
      form opens the command log first, wants a `--screen` lower than
      the window's floor, is photographed maximised, and is judged on
      the panes and the log both standing inside the window. `narrow`
      does the same across a `--screen` narrower than the floor, judged
      on the list folding to its rail; `narrow-open` then asks the list
      open, and `narrow-back` puts the window back and judges the list
      open again at the width it had, and the right pane back at the
      reader's width and saved at it. `narrow-right` stands it a little
      over the floor, judged on the right pane giving way before the
      list folds; `narrow`, `narrow-open` and `narrow-right` also judge
      the right pane at its minimum, and `narrow-diff` opens a diff in
      `narrow`'s window and judges the right pane unmoved —
      `narrow-open-diff` over the list held open, `narrow-right-diff`
      over the open list a little over the floor. `fold-drag` wants no
      screen: a window just over its floor and a diff's fold, judged on
      the right pane's bar pressed there — let go unmoved, dragged, and
      the window narrowed under it. And so is
      `commands-clear`, where the panel the reader emptied goes down with
      the press and what is judged is what it left behind: a window with
      no panel in it, and a quiet mark in a corner of the band. Its
      neighbour `commands-copy` is judged on its report for the opposite
      reason: Ctrl+C changes nothing on screen at all, so what left for
      the clipboard is read back and counted against the rows.
      `details-grow` and `wip-grow` (each with a `-squeeze` twin) pull the
      description box's grip past everything and are judged the same way,
      on what sits under the box still being inside the pane. The details
      argument is the row, and the row with a short message — where the
      grip is not offered — is the other half of that pair; the commit
      editor's argument is the description to type, and a long one is
      written for it when the run brings none, since that box starts
      empty.
      options:
        --repo <dir>      run against this repository
        --preset <name>   or against a fresh demo repo (default: basic)
                          Both repeat: one tab per repository, in order.
        --no-build        reuse the existing release binary
        --select          also set _PGG_AUTO_SELECT=1
        --system-title-bar
                          also set _PGG_SYSTEM_TITLE_BAR=1: the window shape
                          mac and Linux come up in, asked for from a
                          machine that folds the band into the title bar
        --watchdog-ms <n> the backstop under a run whose completion never
                          arrives, and only that — the shot is chosen by
                          the completion itself (default 600000).
                          Lower it only to diagnose the wait itself
        --app-env KEY=VALUE
                          set on the app alone, not on this runner's git
                          (repeatable): GIT_TEST_ASSUME_DIFFERENT_OWNER=1
                          makes open-fail-tab show the untrusted folder
        --fault-hang <station>
                          hold the app at that station for good, by the
                          word the trail names it with: starting,
                          event-loop, left-event-loop, settings-flush,
                          tabs-closing, writes-joining, runtime-stopping,
                          hub-down, qt-tearing-down, exiting. A run that
                          cannot pass; what
                          `wedge-check` drives.
        --fault-no-deadline
                          start it with no deadline thread, so it leaves
                          no wedge.txt however it is stopped — the shape a
                          run held past `exiting` has anyway, since the
                          exit ends every other thread before the loaded
                          libraries are given their detach. With
                          `--fault-hang`, the run is reaped the moment the
                          trail says it reached that station (the verdict
                          reads HELD AT); the ceiling is only the backstop
                          behind that
        --fault-hold-act  swallow the verb's completion, so the act runs,
                          the loop goes on turning and only the ceiling
                          ends the run. The third shape `wedge-check`
                          drives, and the one a short ceiling cannot make
                          on its own: a ceiling that outruns a completion
                          here loses to it on a busier machine
        --fault-owed-at-shot <artifact>-<before|during|shown>[-<read>]
                          have that picture's readings of the page say a
                          read is on its way — at its first reading
                          (before the grab), at the one its grab answers in,
                          or never — with a mark drawn into the content
                          while the injected read stands. It goes by
                          `fault`, or by the name given after before or
                          during: one of the page's own (`records`) is
                          waited out only as the page's read of that name.
                          What `shot-check` drives: the picture must be
                          taken again from its source, without the mark
        --fault-stall-look
                          stall the runner's own look at a run it reaps:
                          the thread listing is a process that never
                          answers, ended at a short ceiling of its own.
                          The fourth shape `wedge-check` drives — the
                          diagnostic ran out of time and the app was still
                          reaped and reported
        --fault-hold-records
                          hold the command log's records back from the
                          write's first asked command, and let them
                          through once a wait stands on them alone — or,
                          where nothing waited, at the completion. What
                          `records-check` drives: the completion has to
                          wait for its write's records in the log
        --side base|seat  whose build takes the picture (default: seat):
                          base plays the build kept for where this seat's
                          branch left main (`film base` makes it when it
                          is not kept), and its verbs are base's own. The
                          side goes beside the pictures as side.txt, which
                          names the board's columns
        --candidate <a-f> --over base|seat
                          the seat's tree shaped as a candidate, named by
                          its letter and by what it stands against. A side
                          that is not the seat writes nothing to the verb
                          registry
        --shot-dir <dir>  screenshot directory (default: the primary
                          checkout's target/tmp, kept)
        --config-dir <d>  settings.toml / state.toml directory. Fresh per
                          run by default; name one to carry what a run
                          wrote into the next one.
        --restore         open the tabs the config directory remembers
                          as the run's repositories
        --allow-write-failure
                          a write git refused is what this verb shows, so
                          it does not sink the run (delete-branch-refused,
                          delete-branch-go — whose first `--delete` is the
                          one git turns down —, commands-fail,
                          commands-fail-shut, commands-clear, fetch-fail,
                          fetch-recover, fetch-recover-held, fetch-resume,
                          push-retry, push-left, remote-refused,
                          git-wait <road>:wait|refused|cancel,
                          close:refused:moved and quit:refused:moved,
                          tag-refused,
                          push-outdated,
                          commit-refused, notice-over-diff, stale-part —
                          which refuses a write of its own, without git —,
                          stage-refused, rename-taken, fold-first-commit,
                          drop-last-commit, carried-apply-refused,
                          band-actions-alert, band-actions-stopped,
                          commands-escape, fetch-hover 1|3, fetch-tip-link,
                          worktree-new-refused, recover-open 20,restore
                          --preset discards — the fetch after a removed
                          remote comes back, whose repository has gone —,
                          push --preset unreachable, publish-new-go given
                          a URL nothing can reach — that preset cannot
                          stand in for it, since a branch already pushed
                          with an upstream has no first push left to
                          publish —, and the plain verbs over a preset
                          git's run turns them down on (push, force-push,
                          drop-commit-go, squash, rename-stash,
                          worktree-add, stage-line, commit-refused,
                          push-tag over prepush, push-branch-go over
                          prepush-others, nonff, toolarge,
                          checkedout, prerebase, plan-unsigned,
                          plan-untracked, stash-lock, stash-droplock,
                          postcheckout, unsigned, hooked-auto,
                          prepush-config,
                          stage-lock, plan-lock, squash-hooked,
                          carried-lock, reftable-lock, reftable-droplock,
                          remote-lock, tag-hidden), and stash-apply-row /
                          stash-pop-row refused over stash-over-work,
                          which the app turns down before git runs. A
                          replay that stops part-way is not among them:
                          git left it standing, which is a landing.
        --old-git <ver>   run the app against a git that answers --version
                          with <ver> and passes everything else to the real
                          one, so an installation older than the supported
                          minimum can be photographed working. Implied by
                          the verbs old-git, old-git-card, old-git-fold and
                          badges-all(-hover).
        --no-lfs          run the app against a git that answers `git lfs`
                          as one without Git LFS does and passes everything
                          else to the real one — a desk's Git for Windows
                          carries LFS. Implied by no-lfs, no-lfs-card and
                          badges-all(-hover); goes with --old-git.
        --no-identity     start the app with no identity in its global git
                          configuration (user.useConfigOnly alone), as the
                          identity verbs do: for a repository that brings
                          its own, or gets one set from outside.
        --included-identity
                          the same, with an identity the global
                          configuration includes for the run's repositories
                          (includeIf \"gitdir:\"), whose own is taken out of a
                          fixture built for the run: one git finds only
                          inside the repository. Implied by the verb
                          identity-included.
        --slow-git <sub>:<ms>[:quiet][:head=<word>][:until=<station>]
                          run the app against a git that answers the one
                          subcommand <sub> <ms> later and passes everything
                          to the real one: the order a slow read gives by
                          chance, made the run's own (status:1500:quiet —
                          `quiet` leaves a status read while a rebase is
                          under way at its own speed; head=<word> answers
                          late only while HEAD's subject holds <word>;
                          until=<station> lets go once the app's trail
                          names <station> or the run's driver has left its
                          let-go mark, <ms> being the ceiling).
                          <sub> may go on with the words that follow it
                          (`rev-list -1:30000` holds that form alone).
                          <sub> `walk` is the graph's walk alone
                          (walk:3600000:head=silent — the opening's walks
                          land, the ones behind a commit whose subject says
                          `silent` say nothing). <sub> `version` is the
                          version ask alone (`git --version`, which has no
                          subcommand). A diagnostic, not a
                          registered line (反映前テストの機械化.md
                          §検証時点) — except as verbs imply it: walk-silent,
                          walk-silent-quit and walk-silent-card that walk;
                          walk-silent landed the same, let go once the run
                          has seen it silent
                          (walk:3600000:head=silent:until=writes-joining);
                          stage-held and stage-held-amend their add,
                          force-push-hold its push, menu-wait push and
                          push-twice their push --delete and
                          wip-commit-half during its commit and
                          gate-checking its version ask, held until
                          the app is on its way out
                          (add:3600000:until=writes-joining).
        --other-git <ver> stand a second git beside the pictures, answering
                          <ver>, and tell the app where it is — a git that
                          answers and is *not* the one the run is on, for
                          the settings screen's git chapter to put in
                          force, which no path names on both a desk and a
                          container. Takes the
                          place of --old-git and --no-lfs, and
                          the runs about it (settings-git-leave,
                          settings-git-path other / undo /
                          undo-tip) imply one.
        --screen <W>x<H>  stand the offscreen platform's one screen at this
                          size instead of its 800x800: a work area under
                          the window's floor, which a maximise lays the
                          window into (window-fill log --screen 960x420)
      The open-refused verbs (open-not-a-repo, open-bare, the -retry /
      -cancel ways out, and open-fail-tab for the road that keeps its
      tab) make their own folder when no argument names one: what they
      are about is a folder no repository can be. open-unreadable and
      open-fail-tab-unreadable make a repository whose own configuration
      git cannot open.
      The verb `tab-widths` makes its own repositories too, named at a
      spread of lengths, because a strip of equally-named tabs cannot
      show which of them gave way and which were left at their own
      width. Its argument names the state to reach — `ample` (the
      default: a run the names all fit in) or `short` (one they have to
      be cut for) — and the run is judged on having reached it, since
      how many tabs that takes is the window's furniture and the
      platform's font talking, not a number anyone can write down. A
      bare count (1..=16) still builds that many, for choosing the two
      again on a band nobody has measured; it claims only that no name
      was crushed.
      `tab-mark` opens the same strip and puts the pointer on the tab its
      argument names (default 1), which is the only way a headless run
      reaches the `✕`, shown under the hand alone.
      `tab-drag` opens four of them and carries one across the strip,
      which is the other gesture no headless run has a pointer for. Its
      argument is `<from>:<to>` (default `3:1`), the two places by the
      order the tabs came up in. `tab-hold` opens the same four and takes
      one up without setting it down (argument: which tab, default 0),
      because a tab drawn away from its own row is what the settled strip
      cannot show. `tab-edge` opens twelve, puts the window down on its
      floor so the strip has to overflow, and holds a tab past the end of
      it until the strip has travelled the whole way.
      `tab-pin` and `tab-pin-go` put the window on the same floor with
      the same twelve tabs and are read as a pair: the first sends the
      strip to the end furthest from the tab in front and photographs the
      stand-in that rides the edge that tab went out of, the second
      presses that stand-in and waits out the travel it starts. Their
      argument is which tab is in front (default 0, which puts the
      stand-in on the left edge). Twelve because the
      run has to exist at all on both machines — eight tabs stand at
      whatever the run divides into and fill the wider Linux band
      exactly, leaving nothing to travel in.
      `tab-open-go` stages that same strip and then opens a thirteenth
      repository into it, which is the other road the band travels by: a
      repository asked for is one the reader means to see, so the strip
      goes to the seat it lands in. It builds that repository itself when
      no argument names one — the twelve handed to the run are opened at
      startup, and a tab already in the strip cannot arrive in it.
      `tab-open-moved-on` is that arrival and then a press anywhere, the
      window widened and given its width back: the ask is over with the
      press, so the strip stays and the stand-in comes up for the tab the
      narrower run cuts.
      `badges`, `badges-hover` and `badges-hover-early` take a window
      width — a number, or `floor` — and may take a strip off that same
      ladder after it, as `<width>:<tabs>`. The band's shortfall is
      shared between the tab strip and the state group, so where the
      group gives its words up moves with how many tabs stand beside it;
      a run against one repository reaches the floor a hand can drag to
      with the words still on. The `--preset` goes on the tab in front,
      which is the only one the band shows a state for, so only one may
      be named. The last of the three differs from the second in one
      thing: it puts its stand-in pointer down before the band has
      placed the group, which is the order the card is only reached in
      by being asked for a second time.
      `tab-name` opens a strip of a different shape: four repositories
      called `repo` — two of them under a parent they also share — and
      one nobody shares at all, which is what a name that has to grow to
      tell itself apart needs standing beside it. It points at the tab
      its argument names (default 0) and reads the hover as well.
      `identity` and `identity-half` are read as a pair, and are the only
      verbs whose write would land outside a demo repository. Every run is
      started on a git configuration of its own (GIT_CONFIG_GLOBAL in the
      shot directory, a working directory of its own where git finds no
      repository to read it in) and never sees the one on this machine;
      what these two seed into it is the state the screen begins from,
      which for everyone else is a fixture identity that keeps the screen
      from opening at all. The argument is what to type, as
      `<name>|<email>`. `identity` fills the screen and leaves it;
      `identity-half` saves against a seed whose user.email holds two
      values, which git refuses to overwrite with one — so the name lands
      and the address does not, the same way a lost configuration lock
      leaves it. Both are judged on their own report:
      a screen still standing because the save did not take frames exactly
      like one nobody has answered yet.

";
