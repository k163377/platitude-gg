//! How much an always-loaded document may hold.

/// The caps of the always-loaded documents (CLAUDE.md
/// §規約の置き場所と本ファイルの運用).
const CLAUDE_CAP: usize = 12 * 1024;
const RULE_CAP: usize = 8 * 1024;

/// The cap a document carries, if any. Takes a hook payload's path
/// (absolute, forward slashes) or one relative to the root.
fn cap_of(path: &str) -> Option<usize> {
    if path == "CLAUDE.md" || path.ends_with("/CLAUDE.md") {
        Some(CLAUDE_CAP)
    } else if path.ends_with(".md")
        && (path.starts_with(".claude/rules/") || path.contains("/.claude/rules/"))
    {
        Some(RULE_CAP)
    } else {
        None
    }
}

pub(crate) fn oversize(path: &str, bytes: usize) -> Option<String> {
    let cap = cap_of(path)?;
    (bytes > cap).then(|| {
        format!(
            "OVER-CAP: {bytes} bytes against a cap of {cap} — this document is read again by \
             every call after it, so cut what it says: what concerns one part goes into a \
             comment at that part, what binds several parts and a name can find goes to \
             .claude/rules-refs, and only what applies whatever file is touched stays \
             (CLAUDE.md 規約の置き場所)"
        )
    })
}

#[cfg(test)]
mod tests {
    /// In both spellings: a hook's absolute path and the check's relative one.
    #[test]
    fn the_caps_sit_on_the_always_loaded_documents() {
        use super::{CLAUDE_CAP, RULE_CAP, cap_of, oversize};
        assert_eq!(cap_of("C:/p/CLAUDE.md"), Some(CLAUDE_CAP));
        assert_eq!(cap_of("CLAUDE.md"), Some(CLAUDE_CAP));
        assert_eq!(cap_of("/p/.claude/rules/app-ui.md"), Some(RULE_CAP));
        assert_eq!(cap_of(".claude/rules/core.md"), Some(RULE_CAP));
        assert_eq!(cap_of("/p/.claude/rules-refs/app-ui.md"), None);
        assert_eq!(cap_of(".claude/rules-refs/core.md"), None);
        assert_eq!(cap_of("internal-docs/デザイン規約.md"), None);
        assert_eq!(cap_of("/p/.claude/rules/notes.txt"), None);
        assert!(oversize(".claude/rules/core.md", RULE_CAP).is_none());
        let over = oversize(".claude/rules/core.md", RULE_CAP + 1).unwrap();
        assert!(over.starts_with("OVER-CAP: "), "{over}");
        assert!(over.contains("rules-refs"), "{over}");
        assert!(oversize("internal-docs/x.md", usize::MAX).is_none());
    }
}
