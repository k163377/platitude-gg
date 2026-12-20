use super::{checkout_names, orphan_volumes};

/// A `git worktree list --porcelain` listing: the primary checkout, a
/// seat, the measurement's detached rig and a task's fresh worktree. What
/// makes a name alive is that git names the tree, not where it stands.
const LISTING: &str = "\
worktree C:/Users/x/IdeaProjects/platitude-gg
HEAD 1111111111111111111111111111111111111111
branch refs/heads/main

worktree C:/Users/x/IdeaProjects/platitude-gg/.claude/worktrees/a
HEAD 2222222222222222222222222222222222222222
branch refs/heads/worktree-a

worktree C:/Users/x/IdeaProjects/platitude-gg/.claude/worktrees/rig
HEAD 3333333333333333333333333333333333333333
detached

worktree C:/Users/x/IdeaProjects/platitude-gg/.claude/worktrees/wizardly-ellis-7b042a
HEAD 4444444444444444444444444444444444444444
branch refs/heads/claude/competent-benz-7dd4b1
";

#[test]
fn every_tree_git_names_is_a_live_name() {
    let names = checkout_names(&crate::seats::worktree_blocks(LISTING));
    assert_eq!(
        names.iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["a", "platitude-gg", "rig", "wizardly-ellis-7b042a"]
    );
}

/// Whatever kind of tree git still names, its volumes stay. The registry
/// volume is the machine's, and anything not this project's is left too.
#[test]
fn only_the_volumes_of_a_checkout_that_is_gone_are_orphans() {
    let listed = "\
pgg-linux-target-platitude-gg
pgg-linux-demo-platitude-gg
pgg-linux-target-a
pgg-linux-demo-a
pgg-linux-target-rig
pgg-linux-demo-wizardly-ellis-7b042a
pgg-linux-target-b
pgg-linux-demo-tooltip
pgg-linux-registry
some-other-project-target-a
";
    assert_eq!(
        orphan_volumes(
            listed,
            &checkout_names(&crate::seats::worktree_blocks(LISTING))
        ),
        vec!["pgg-linux-target-b", "pgg-linux-demo-tooltip"]
    );
}
