//! The usage page's session machinery: the hook handlers.

// No `"\` continuation on the opening line (see `demo_repo`).
pub(super) const ENTRIES: &str = "  hook <event>
      Claude Code hook handler (wired from .claude/settings.json; reads
      the hook payload from stdin). Events: pre-write, post-write,
      pre-shell, pre-tool (which also guards messages to other sessions,
      the board, the wrap-up's language and chips), post-tool, stop,
      pre-worktree, post-worktree, prompt-submit (which also tells a side
      session to detach itself, and stop holds it once until it has),
      session-start (which also installs the gate's git hook),
      pre-compact, session-end. `codex-session` takes Codex's lifecycle
      payload (.codex/hooks.json) apart from Claude's handlers: its
      landing permit, the gate's git hook at SessionStart, and a refusal
      of a shell line that writes main by hand or takes its git out from
      under the gate.
";
