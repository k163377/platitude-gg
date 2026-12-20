//! The usage page's `demo-repo` section: a line for every preset
//! `demo/presets.rs` builds, added with the preset.

// No `"\` continuation on the opening line: it swallows the next line's
// leading whitespace, and every line of this page is indented.
pub(super) const PRESETS: &str = "  demo-repo <preset> [--at <dir>]
      Build a throwaway repository (isolated from your git config) and
      print its path. Presets:
        basic     branches + remote (ahead) + tags + stash + dirty WIP
        nested    branch names three folders deep, the current branch at
                  the bottom of them: where the stand-in for it sits when
                  a fold at any level closes over its row (nav-open head)
        dirty     every WIP bucket: staged, unstaged, untracked, renamed
        embedded  two repositories of their own in the working tree, one
                  with a commit and one without — the entries git answers
                  with as `vendor/nest/` and will not open
        gitlink   a repository committed inside this one (no .gitmodules)
                  whose own history has moved on: the Subproject commit
                  diff, which no line of can be staged on its own
                  (diff-file vendor/nest)
        modes     scripts committed executable whose copies are not:
                  tool.sh changed its mode alone, build.sh its mode and
                  two lines, flip.sh its mode and every line's ending
                  (diff-file tool.sh, stage-hunk build.sh, diff-file flip.sh)
        eol       all four line-ending cases, in a directory of LF files
        clashing  two branches that will not merge cleanly, unmerged yet
                  (also the pick that will not copy cleanly)
        revert-clashes  a commit whose undoing collides with the branch
                  that carried on past it, not yet reverted
        conflict  a merge stopped on conflicts (MERGE_HEAD present)
        conflict-typed   the same, with the file typed over: no markers
                  left in the tree, still unmerged in the index
        conflict-staged  and staged: nothing waiting on a decision, the
                  merge still standing, the commit button live
        conflict-ours    the same merge kept as ours and staged: status
                  empty, merge still standing, a merge still to write —
                  the one clean tree with an uncommitted row over it
        rebase-clashes   the same two branches with the rebase not run
        rebase-conflict  a rebase stopped on conflicts, 1 of 2 steps
        rebase-staged    the same rebase, conflict resolved and staged
        rebase-empty     a rebase stopped on a commit that came out empty
        switch-carry     a move that carries a dirty tree and cannot put it
                  back: the pop conflicts, so its stash stays beside the
                  one on main (switch-lands feature/topic-a:2)
        cherry-pick-conflict  a cherry-pick stopped on a conflict
        cherry-pick-quit  the same, let go of with --quit: no operation
                  standing, the same files still unmerged
        lfs       *.psd / *.mp4 tracked in Git LFS, three such files
                  pending beside a text change (no-lfs --no-lfs counts 3)
        lfs-conflict  the stopped merge of conflict with one file for LFS
                  added beside it: every badge the page can raise
        conflict-kinds   four kinds of conflict in one stopped merge
        drop-collides    a drop that replays clean and collides restoring
        drop-stops       a drop that stops part-way, over a dirty tree
        stashes   three stashes, one with untracked files
        stash-over-work  a stash whose three files hold unstaged work on
                  the lines it changes: the apply or pop would conflict
                  over it and is turned down, nothing written
        stash-left-out  a stash holding untracked app.txt and notes.txt,
                  and a notes.txt of other content here: the apply or
                  pop lands but for notes.txt, left out and told
        stash-conflicts  a stash whose three files a commit made since
                  changes on the same lines, the tree clean: the pop
                  lands on conflicts and keeps the entry
        detached  HEAD detached at a tag
        discards  one entry of every kind the discard log reads, under
                  forty commits of later work (recover): the moves the
                  reflogs keep — a rebase, a reset that threw work away
                  too, an amend, a branch set back by hand, a detached HEAD
                  left behind, two branches one rebase moved together — and
                  Platitude GG's own record of the rest — a branch deleted
                  here and on origin, a remote's branch deleted and one
                  pushed over, a tag deleted here, on origin, on both at once
                  and pushed over, a worktree removed, a stash dropped
                  and one popped, untracked files deleted, files discarded
        rewrite-merge  a merge inside the stretch a rewrite of the tip
                  would replay: the plan turned down before it opens
        octopus   a merge of eight parents on a merge of two, HEAD on the
                  eight: the details pane's parent line cut to what fits
                  (details-parents)
        octopus-mates  merges that credit co-authors — two parents with one
                  and with three, four with one, eight with three (HEAD),
                  and under them thirteen crediting twelve by a long name:
                  the date line's names beside the parent line
        one-commit  one commit on the branch and one beside it nobody
                  took: the fold and the drop with nowhere to go, and the
                  commit the branch cannot see (fold-first-commit,
                  drop-last-commit, plan-off-branch row:0)
        shallow   a --depth 2 clone: the commit under the oldest row it
                  holds was never fetched, so a rewrite reaching down to
                  it is turned down
        behind    remote has commits fetch would bring in
        diverged  the same, fetched, with a commit of our own on top
        others-behind  branches beside the checked-out one, fetched:
                  release behind origin, feature/mine ahead, feature/split
                  both, scratch tracking nothing, stacked tracking main
                  here — the pull and push of a branch the tree is not on
                  (pull-menu release, pull-blocked feature/mine,
                  pull-branch-go release, push-branch-menu stacked)
        outrun    the same, NOT fetched, with a commit of our own on top:
                  a plain push git will not send until the remote has been
                  read again (push-outdated)
        others-merging  others-behind with a merge into main stopped on
                  conflicts: the pull, merge, rebase and create-here rows
                  there and greyed while it stands (pull-blocked,
                  pull-blocked release, integrate-menu release, commit-menu,
                  reset-menu)
        unpublished  a branch never sent anywhere, two remotes, one taken name
        gone      a branch whose upstream the far side deleted: git answers
                  [gone] for it, and the row has a remote branch to name
                  with nothing behind it (nav-open)
        gone-out  the same, with that branch checked out: its rename asks
                  about an upstream that was gone before it
                  (rename-local-upstream release-1.3)
        orphan    basic, with a reading refs/remotes/gone/main no remote
                  fetches into: only its delete over there greys, and a
                  press makes main's question or a branch at its commit
                  (move-ask gone/main, graph-reclick 4)
        pull-refs  basic, with origin's refs/pull/12/head fetched into
                  refs/remotes/prs/12 by a refspec of its own: the row's
                  move stands and only its delete over there greys, as
                  the deletes over there of review, which tracks it, do
                  (switch-remote prs/12,
                  greyed-tip remote:delete-remote-branch:prs/12,
                  greyed-tip ref:delete-remote-branch:review)
        shared-reading  basic, with a remote mirror on origin's URL whose
                  fetch refspec writes origin's readings too: two remotes
                  fetch into each, so only its delete over there greys, and
                  a press makes a branch at its commit with no upstream
                  (switch-remote origin/feature/remote-only,
                  greyed-tip remote:delete-remote-branch:origin/feature/remote-only)
        forkmark  a fork checkout: fetches from origin, and the branch's
                  own mark sends every push of it to the fork instead
        forkdiverged  the same, with the fork's main fetched and holding a
                  commit of its own: ahead of origin, diverged from the
                  fork the push goes to (push-target, force-push)
        localbase  HEAD on topic, measured against the branch here called
                  origin/base beside origin's own base, nothing marking a
                  remote: the push is out and says why (push-hover)
        localbase-marked  the same, topic's own mark on origin, which
                  holds topic level with it: the push goes to origin/topic,
                  with nothing to send (push-target)
        localbase-dotmark  the same, topic and main both marked to `.`
                  (this repository): both pushes are out, as their upstream
                  is not supported (push-hover, push-branch-menu main)
        localbase-beside  the same, HEAD on beside, which tracks origin's
                  own base, origin marked: git status calls that upstream
                  remotes/origin/base, the toolbar origin/base (push-target)
        upstream-shapes  every shape a remote branch folds into the chip of
                  a branch naming it as its upstream by, each case on rows
                  of its own whose subjects name it (1 the top row): one branch
                  under its name or another, level or apart; two, level or
                  apart, one or neither under its name — case 5 is main
                  behind origin/main and a worktree's branch started from
                  it, level with it — and, case 9, a branch on the row of
                  the branch here it is measured against (ref-list <row>,
                  nav-open remote:<row>)
        protected an origin that keeps what it holds: every push to it is
                  turned away the way a forge turns one away from a
                  protected branch, and it holds a tag as well
                  (remote-refused, tag-refused)
        reflock   basic, with a lock on refs/heads/held as another git
                  would hold it mid-write: the rename git turns down for a
                  reason no name box can see (rename-taken held)
        ampnames  basic, HEAD on a branch r&d made at main: an & in the
                  name every other row's menu says, which Qt reads as an
                  access key's mark in a control's words
                  (amp-key d:nav:branch:main)
        marker    HEAD made empty on purpose (--allow-empty) over a clean
                  tree: the amend that rewrites its message alone
                  (amend <message>)
        undone    HEAD's one change taken back in the index: an amend
                  now would leave HEAD changing nothing (amend-tip)
        hooked    a pre-commit hook that says no, over something staged
                  for it to say it about (commit-refused, notice-over-diff)
        hooked-auto  the same under core.commentChar=auto, whose warning
                  and hints git 2.55 writes ahead of every refusal
                  (commit-refused)
        unsigned  something staged, and signing on with a key that is not
                  there (commit-refused)
        prepush   a commit to push and a pre-push hook here that says no
        prepush-held  the same hook holding the push until the run lets it
                  go, a linked worktree beside (push-left, git-wait)
        prepush-others  others-behind under the same hook: the push of a
                  branch the tree is not on turned down (push-branch-go
                  feature/mine)
        nonff     diverged, onto an origin that takes no rewrite
                  (receive.denyNonFastForwards — force-push)
        toolarge  a commit to push and an origin that unpacks no more than
                  ten bytes (receive.maxInputSize — push)
        checkedout  an origin with a working tree of its own and main
                  checked out in it (push)
        prerebase  plan, with a pre-rebase hook that says no
                  (drop-commit-go row:1)
        plan-unsigned  plan, with signing on and a key that is not there:
                  the commit a drop remakes cannot be signed
                  (drop-commit-go row:1)
        stash-lock  stashes, with another git holding the stash's lock
                  (rename-stash)
        stash-droplock  stashes, where the stash's log is locked as a new
                  entry goes in: a rename's old entry cannot be dropped
                  (rename-stash)
        postcheckout  basic, with a post-checkout hook that fails: a
                  worktree git makes is kept, its hook's failure the answer
                  (worktree-add branch:feature/topic-a), and so a move
                  lands (switch-lands feature/topic-a:2:docs/guide.md)
        prepush-config  a commit to push and a pre-push hook the config
                  names (hook.<name>.event — git 2.54+) that says no (push)
        stage-lock  dirty, with another git holding the index's lock
                  (stage-line b.txt)
        plan-lock  plan, with another git holding CHERRY_PICK_HEAD's lock:
                  the commit a drop remakes stops on it (drop-commit-go row:1)
        plan-untracked  a straight run whose second-newest commit took a
                  file away that stands untracked now: a drop of it would
                  check that file out over the copy (drop-commit-go row:2 —
                  the untracked file puts the worktree's row first)
        squash-hooked  plan, with a prepare-commit-msg hook that says no:
                  the commit a fold remakes is turned down (squash row:1)
        carried-lock  carried, with another git holding this worktree's
                  index lock (carried-apply-refused topic)
        reftable-lock  basic in the reftable ref store (git 2.48+), its one
                  lock taken (rename-taken renamed)
        reftable-droplock  stashes in the reftable ref store (git 2.48+),
                  its lock taken as a new entry goes in (rename-stash
                  renamed — the old entry's drop names no lock)
        remote-lock  a commit to push, origin's main lock taken over there
                  (push)
        tag-hidden  v1 moved here, origin hiding its own v1 from reads but
                  not from a push (push-tag v1)
        publish-unreachable  unpublished, origin nowhere to be reached
                  (publish)
        slowhook  a pre-commit hook that holds the commit until the run
                  lets it go (two seconds when opened by hand), over
                  something staged — a write provably in flight (quit-waits,
                  quit-locked, menu-wait, commit-typing)
        slowhook-beside  slowhook with a linked worktree beside, and an origin
                  with feature/far and feature/kept, each a commit past
                  main: pushes are held the same way, and origin turns the
                  second branch's delete down (write-left, switch-held)
        slowmerge  main and side each a commit ahead, and a
                  prepare-commit-msg hook that holds the merge commit with
                  MERGE_HEAD standing (menu-wait merge)
        noremote  commits and no remote at all: the first push writes one down
        unreachable  a tracked origin on a host no name answers to — no
                  network is asked, the ssh is a stub: a failure that may
                  pass, so a run of failed fetches stops the timer at the
                  third (fetch-fail, fetch-resume), and a push is turned
                  down by nothing being there at all (push)
        remote-gone  a tracked origin whose URL names a directory with no
                  repository: what no retry mends, so the first failed
                  fetch stops the timer (fetch-fail 1:stops)
        github    origin and upstream named by GitHub URLs, git sent to the
                  bare repositories beside the worktree instead: a tag on
                  both, a fix on upstream alone, a branch on origin alone,
                  and main on neither (github-card, github-choice,
                  diff-github, github-ref, github-remote, github-file)
        plan      a straight run of five commits, origin holding all but the
                  newest and a branch on the base: what the interactive-
                  rebase plan opens over (rebase-plan, rebase-plan-run,
                  rebase-edit-stop, plan-fold-carry)
        mergetools  a dozen merge editors written into the repository's
                  own config: more than the chooser's card shows at once,
                  whatever the machine has installed (settings-hand tools)
        signed    ssh-signed commits: verified, unjudgeable, unsigned
        errsig    an embedded OpenPGP signature no key can verify: the E
                  verdict (signature-tip passes only on this preset)
        co-authors  one, three and no co-authors, signed and not
        authorship  every way an author and a committer can be two
        mailmapped  HEAD by somebody else under an address .mailmap spells
                  otherwise, name and all (amend-author)
        mailmapped-self
                  HEAD by the identity under an old address .mailmap folds
                  into its own (amend-author)
        mailmapped-identity
                  the identity configured under an old address .mailmap
                  folds into the one HEAD was written under (amend-author)
        tags      a tag in every state a remote can put it in (fetch first)
        tagremotes
                  the same states across three remotes: one name carried by
                  two, one they disagree about, one only a fork has, and
                  three origin says nothing of — carried by fork and mirror
                  alone, agreed on off the copy here, disagreed about
                  (nav-open-tag, tag-line-menu, tag-chip-menu; fetch first)
        manytags  basic, with more tags than any pane can show at once
        tagonly   a commit no branch reaches, held by v1.1-kept alone, with
                  v1.0 on the trunk beside it: the only shape where taking
                  the tags out of the graph takes a row with them
                  (nav-eye tag:head)
        stack     every colour a chip column stacks, three rows a shape
        stack-max detached HEAD on the deepest row there is: all six,
                  three rows of them and the marker on the newest
        deep      more commits than the graph loads at once: the window
                  cut, which nothing shorter can show (graph-tail)
        deep-detached
                  deep, standing 800 commits down it: the only shape in
                  which the graph's HEAD stand-in rides the bottom edge,
                  and the only one where it is detached (graph-head-below)
        deep-parked
                  deep, with `parked` forked below the window's cut and
                  left there: the only branch whose tip the commits read
                  for the graph cannot answer for, so its delete row's
                  early answer can only come from git
                  (delete-branch-early-far)
        perf      deep with a changed file on top: the perf scenario's diff
        perf-sequence
                  deep with two revisions of a coloured file on top: the
                  perf sequence's diffs (perf colour|diff-scroll|sequence)
        discards-deep
                  deep-parked with `parked` deleted onto Platitude GG's
                  record: the only discard log entry past the graph's
                  window, which waits for the graph to walk to it
                  (recover-open far)
        discards-ceilings
                  a discard log whose entries reach what the band can hold:
                  long names, a long stash message and path, many files,
                  another worktree's entry, eight and thirty branches moved
                  by one rebase (recover-open, numbered in
                  xtask::demo::discards)
        replay    12 commits on main and one on base that the fork never
                  saw, and a hook that holds a rebase after its first step
                  until the run lets it go or the app is on its way out:
                  the only shape where a rebase stands, so the screen has
                  one to be photographed during (replay-running)
        replay-beside
                  replay with a linked worktree beside, on a branch where
                  main is (write-left rebase)
        replay-stop
                  replay with a base that adds step 8's file otherwise:
                  the rebase is held after its first step, then once let
                  go stops on that conflict with HEAD detached (menu-wait
                  replay-stop)
        replay-stop-beside
                  replay-stop with the worktree of replay-beside
                  (write-left rebase:stops)
        edges     every string at both ends of what git allows, in Japanese
        long      a message, a commit and a working tree that all run past
                  the pane they are shown in (80 files, 60-odd unstaged)
        spread    41 commits of three files each: the one shape where a
                  choice of commits overflows in both directions at once,
                  since deep writes the same blob every time and long puts
                  its 80 files in a single commit (graph-choose-range)
        longpaths one committed-then-changed file under a path wider than
                  any pane: both paths views elide it, and both tree
                  views elide its folder chain (path-tip [..-tree])
        manyhunks one unstaged file with 20 hunks in it: more diff than
                  window, which is the only shape that has a reading
                  place to keep through a rebuild (keep-place)
        gaps      one unstaged .rs file changed in two places far apart:
                  a gap over, between and after its hunks, each holding
                  more than one press opens (gap-up, gap-down)
        digits    four unstaged .rs files whose diffs' line numbers run 1,
                  2, 3 and 4 digits wide (src/d1.rs .. src/d4.rs), each
                  with gaps: the gutter and its gap openers at every width
                  (diff-file src/d3.rs)
        coloured  one unstaged .rs file of 1,200 lines: the only shape in
                  which the colours arrive after the rows and rewrite
                  every one of them, so the only one that says what that
                  rewrite costs the reader (colour-place src/steps.rs)
        widechars two unstaged files of lines a display column is not one
                  advance of the mono font in: full-width glyphs, which
                  say whether the row's wash sits on its own characters
                  (diff-file columns.txt) and whether the diff stops
                  sending where the longest of them ends (code-send
                  columns.txt); and a tab, real trailing spaces, a
                  combining mark and an astral glyph, which say where a
                  row's line ends and the blank right of it starts
                  (diff-blank marks.txt)
        widelate  three unstaged files about where a diff's width comes
                  from: one whose widest line by column count is not the
                  one drawn furthest and sits at its foot (code-grow
                  late.txt), one with a very wide line added at its head
                  for a partial write to take away (code-shrink top.txt),
                  and a narrower one beside them to read next (code-swap
                  late.txt)
        widelines one unstaged file whose lines run far past the pane:
                  the only shape with anywhere sideways to go, so the
                  only one the diff's own bar comes out on (code-send)
        worktrees six linked worktrees, one in each state git can
                  report: ordinary, detached, locked with a reason,
                  locked without one, one whose folder is gone, and one
                  whose folder and branch both run past the pane
        carried   other worktrees holding uncommitted work, so the
                  rows they draw have something to say: one standing
                  where this window stands (its row goes above the stash
                  on the same commit, holding an untracked file), one on
                  a branch further down holding a staged edit, and one
                  clean (no row at all)
        carried-many  carried, with forty more untracked files in the
                  worktree standing where this window stands: the one shape
                  the pane reading another worktree scrolls in (middle-hand
                  carried)
        carried-conflicted  carried, with a merge stopped on conflicts in
                  the worktree standing where this window stands: its work
                  is there to read and greyed to apply (carried-menu here)
        carried-clashing  the same worktrees over a clean tree, and a branch
                  whose one commit lands on the line this one just moved:
                  the replay stops on conflicts (wip-landing-stopped)
        worktree-detached  one linked worktree, detached, with a commit made
                  in it: the one shape where a worktree stands
                  somewhere no branch, tag or remote reaches (nav-jump)
        worktree-picking  one linked worktree, detached, with a cherry-pick
                  stopped in it on a conflict: no branch to land back on,
                  no switch git takes while the pick stands, and its
                  folder's name (picking) a branch already has
                  (worktree-branch-stopped)
        worktree-loose  every worktree detached, the window in a linked one:
                  the repository's own beside it (trunk), its folder's name
                  a branch already has, and idle, whose name is free — over
                  something staged, whose commit a pre-commit hook holds
                  until the run lets it go (worktree-branch,
                  worktree-branch-go <row>=<name>:busy,
                  worktree-branch-spent)
        worktree-taken  one linked worktree, detached, whose folder's name
                  (spike) a branch already has, beside a window on a
                  branch: the double-click on that worktree asks for
                  another name (worktree-branch)
        nested-worktree  one linked worktree kept in a folder of its own below
                  the root (worktrees/nested): the one shape where the
                  folder above the worktree and the folder above the
                  repository are not the same folder (open-picker worktree)
        tracked-elsewhere  a branch that reads a remote and is checked
                  out in another worktree, one commit past that reading: the
                  one shape where a REMOTES row opens on all three of
                  its lines (nav-open)
        worktree-places  where new worktrees would go, three of them in
                  the way before the press: feature/blocked's folder
                  holds a file, git still lists a worktree at fix/listed's,
                  and fix/rebasing is held by a worktree stopped part-way
                  through a rebase (listed detached); feature/free's is
                  free — as is the folder of one branch named too long
                  for the menu row to hold (worktree-add-menu, worktree-box;
                  the rebasing worktree is entered by worktree-branch-stopped)
        longnames every name the operation panel writes, long enough to
                  be cut — a branch ahead and behind its upstream, and a
                  worktree with a folder of its own (ops-panel <width>,
                  band-actions)
        panel     the operation panel's cards with something in every
                  column: a folder of two branches (topic/), one alone,
                  one parted from its upstream both ways, two held by
                  other worktrees (one of them locked), and main two ahead
                  of origin/main (ops-branch, ops-branch-pick,
                  ops-stand-worktrees)
        pictures  a picture in every bucket the diff pane previews from:
                  a logo changed in the tree (art/logo.png), a vector
                  mark changed beside it (art/mark.svg — rows and
                  pictures at once), an icon staged and never committed
                  (art/icon.png — no HEAD side), an old mark deleted from
                  the index (art/old.png — no index side), and a photo
                  nobody has added (art/photo.png) (preview,
                  preview-unstaged, preview-staged, preview-close)
        bigpicture  one picture past what a data URL could carry
                  (big.png, 3000 square), changed by the newest commit
                  and changed again in the tree: both sides decode at
                  once whichever diff is opened, which is the memory the
                  preview costs and hands back (preview-close, and
                  perf --file big.png --attribute)
        empty     `git init` and nothing else

";
