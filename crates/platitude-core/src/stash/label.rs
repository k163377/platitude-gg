//! The label an entry is listed by: what one can be, and how one reads out of
//! the reflog subject git keeps it in.

/// Whether a string can be a stash's label. The reflog subject is free
/// text, so the only rules are the reflog's: one line (no control
/// characters), not blank.
pub fn is_valid_message(message: &str) -> bool {
    !message.trim().is_empty() && !message.chars().any(|c| c.is_control())
}

/// The label somebody gave a stash, out of its reflog subject; empty
/// where git wrote the whole subject itself.
///
/// git leaves three shapes:
/// - `WIP on <branch>: <abbrev> <subject>` — pushed with no message. It
///   names the commit the work stood on, not the work, so it answers empty.
/// - `On <branch>: <label>` — pushed with `--message`. Cut at the first
///   `": "`, since a detached HEAD puts `(no branch)` in that slot.
/// - `<label>` — put there by `stash store` ([`super::rename()`]).
///
/// Nothing marks where a prefix ends, so a label that opens like one is
/// misread: `On second thought: …` loses its first words, and one opening
/// `WIP on ` answers empty (read by the caller as unnamed). Accepted.
#[must_use]
pub fn label_in(message: &str) -> &str {
    if message.starts_with("WIP on ") {
        return "";
    }
    if let Some((_, label)) = message
        .strip_prefix("On ")
        .and_then(|rest| rest.split_once(": "))
    {
        return label;
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_one_line_with_something_on_it() {
        assert!(is_valid_message("half of the refactor"));
        assert!(is_valid_message("日本語のラベル"));
        assert!(!is_valid_message(""));
        assert!(!is_valid_message("   "));
        assert!(!is_valid_message("two\nlines"));
        assert!(!is_valid_message("tab\there"));
    }

    #[test]
    fn a_label_is_read_out_of_the_prefix_git_put_on_it() {
        assert_eq!(
            label_in("On main: half of the refactor"),
            "half of the refactor"
        );
        assert_eq!(
            label_in("On (no branch): on a detached head"),
            "on a detached head"
        );
        // Cut at the first `": "`, git's; a commit-style summary keeps its own.
        assert_eq!(
            label_in("On main: feat: write the summary"),
            "feat: write the summary"
        );
        // git's own, naming the commit rather than the work.
        assert_eq!(label_in("WIP on main: 1234567 subject"), "");
        assert_eq!(label_in("WIP on (no branch): 1234567 subject"), "");
        // `stash store` (a rename) writes no prefix.
        assert_eq!(label_in("a plain label"), "a plain label");
        assert_eq!(
            label_in("On its own with no colon"),
            "On its own with no colon"
        );
        // Accepted misreads: a label opening like git's prefix is read as one.
        assert_eq!(label_in("On second thought: revert it"), "revert it");
        assert_eq!(label_in("WIP on the parser"), "");
    }
}
