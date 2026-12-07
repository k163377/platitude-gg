//! Fetch refspecs, read the way git reads them to name the remote-tracking
//! ref a remote's ref is fetched into (`remote.c`'s `query_refspecs`).

/// The ref `refspecs` — one remote's `remote.<name>.fetch` values, in the
/// order git reads them — fetch `src` into: the first that takes it in, a
/// `*` on each side standing for the same run, passing over any that
/// fetches into no ref (no `:<dst>`). `None` where none takes it, or where
/// a negative one (`^<src>`) leaves it out, whatever the order.
pub(super) fn fetched_into<'a>(
    refspecs: impl Iterator<Item = &'a str> + Clone,
    src: &str,
) -> Option<String> {
    let specs = refspecs.map(|spec| spec.trim_prefix('+'));
    if specs
        .clone()
        .filter_map(|spec| spec.strip_prefix('^'))
        .any(|negative| matched(negative, src).is_some())
    {
        return None;
    }
    specs
        .filter(|spec| !spec.starts_with('^'))
        .find_map(|spec| {
            let (from, to) = spec.split_once(':')?;
            if to.is_empty() {
                return None;
            }
            match (from.contains('*'), to.split_once('*')) {
                (true, Some((head, tail))) => {
                    matched(from, src).map(|run| format!("{head}{run}{tail}"))
                }
                (false, None) => (from == src).then(|| to.to_string()),
                // A `*` on one side only, which git refuses to read.
                _ => None,
            }
        })
}

/// The ref `refspecs` fetch into `dst` from — the same reading turned
/// round, as git asks it to tell whose a remote-tracking ref is
/// (`remote.c`'s `query_refspecs` asked for a src, behind
/// `branch.c`'s `validate_remote_tracking_branch` and `setup_tracking`):
/// the first that fetches into it decides, passing over any that fetches
/// into no ref. `None` where none does, or where what any of them would
/// fetch it from is left out by a negative one
/// (`query_matches_negative_refspec`, which looks at every one that
/// takes it, not the first alone).
pub(super) fn fetched_from<'a>(
    refspecs: impl Iterator<Item = &'a str> + Clone,
    dst: &str,
) -> Option<String> {
    let specs = refspecs.map(|spec| spec.trim_prefix('+'));
    let mut positive = specs.clone().filter(|spec| !spec.starts_with('^'));
    let negative = specs.filter_map(|spec| spec.strip_prefix('^'));
    let left_out = positive
        .clone()
        .filter_map(|spec| weighed_from(spec, dst))
        .any(|src| negative.clone().any(|spec| matched(spec, &src).is_some()));
    if left_out {
        return None;
    }
    positive.find_map(|spec| {
        let (from, to) = spec.split_once(':')?;
        match (from.split_once('*'), to.contains('*')) {
            (Some((head, tail)), true) => matched(to, dst).map(|run| format!("{head}{run}{tail}")),
            (None, false) => (to == dst).then(|| from.to_string()),
            // No `:<dst>` (no `*` on the empty side either: passed over),
            // or a `*` on one side only, which git refuses to read.
            _ => None,
        }
    })
}

/// What the negative check takes `spec` to fetch `dst` from, read as git
/// reads it there: a pattern by its dst, or by its src where it has none;
/// an exact one only where its src is `dst` itself.
fn weighed_from(spec: &str, dst: &str) -> Option<String> {
    let (from, to) = match spec.split_once(':') {
        Some((from, to)) if !to.is_empty() => (from, to),
        Some((from, _)) => (from, from),
        None => (spec, spec),
    };
    match (from.split_once('*'), to.contains('*')) {
        (Some((head, tail)), true) => matched(to, dst).map(|run| format!("{head}{run}{tail}")),
        (None, _) => (from == dst).then(|| from.to_string()),
        _ => None,
    }
}

/// The run `pattern`'s one `*` stands for in `name` — the empty run where
/// `pattern` has none and is `name` itself.
fn matched<'a>(pattern: &str, name: &'a str) -> Option<&'a str> {
    match pattern.split_once('*') {
        Some((head, tail)) => name.strip_prefix(head)?.strip_suffix(tail),
        None => (pattern == name).then_some(""),
    }
}

#[cfg(test)]
mod tests {
    use super::{fetched_from, fetched_into};

    fn into(refspecs: &[&str], src: &str) -> Option<String> {
        fetched_into(refspecs.iter().copied(), src)
    }

    fn from(refspecs: &[&str], dst: &str) -> Option<String> {
        fetched_from(refspecs.iter().copied(), dst)
    }

    /// The readings git 2.55 gives `git switch --create <b> --track <ref>`
    /// (the `branch.<b>.merge` it writes, or its refusal `starting point
    /// '<ref>' is not a branch`), one per configuration.
    #[test]
    fn a_tracking_ref_is_fetched_from_where_git_says_it_is() {
        assert_eq!(
            from(&[DEFAULT], "refs/remotes/origin/feature/x").as_deref(),
            Some("refs/heads/feature/x")
        );
        assert_eq!(
            from(&[DEFAULT], "refs/remotes/gone/main"),
            None,
            "a ref no refspec fetches into is no one's"
        );
        assert_eq!(
            from(
                &["+refs/heads/*:refs/remotes/mirror/*"],
                "refs/remotes/mirror/main"
            )
            .as_deref(),
            Some("refs/heads/main"),
            "whatever the name it is fetched into"
        );
        assert_eq!(
            from(
                &[DEFAULT, "refs/heads/main:refs/remotes/origin/trunk"],
                "refs/remotes/origin/trunk"
            )
            .as_deref(),
            Some("refs/heads/trunk"),
            "the first that fetches into it decides"
        );
        assert_eq!(
            from(
                &["refs/heads/main:refs/remotes/origin/trunk", DEFAULT],
                "refs/remotes/origin/trunk"
            )
            .as_deref(),
            Some("refs/heads/main")
        );
        assert_eq!(
            from(
                &[DEFAULT, "+refs/pull/*/head:refs/remotes/origin/pr/*"],
                "refs/remotes/origin/pr/1"
            )
            .as_deref(),
            Some("refs/heads/pr/1")
        );
        assert_eq!(
            from(
                &["+refs/pull/*/head:refs/remotes/origin/pr/*"],
                "refs/remotes/origin/pr/1"
            )
            .as_deref(),
            Some("refs/pull/1/head")
        );
        assert_eq!(
            from(&["refs/heads/main", DEFAULT], "refs/remotes/origin/main").as_deref(),
            Some("refs/heads/main"),
            "one fetching into no ref is passed over"
        );
    }

    #[test]
    fn a_tracking_ref_a_negative_refspec_leaves_out_is_no_ones() {
        assert_eq!(
            from(&[DEFAULT, "^refs/heads/wip/*"], "refs/remotes/origin/wip/x"),
            None
        );
        assert_eq!(
            from(&["^refs/heads/old", DEFAULT], "refs/remotes/origin/old"),
            None
        );
        assert_eq!(
            from(&[DEFAULT, "^refs/heads/wip/*"], "refs/remotes/origin/main").as_deref(),
            Some("refs/heads/main")
        );
    }

    const DEFAULT: &str = "+refs/heads/*:refs/remotes/origin/*";

    #[test]
    fn a_branch_goes_where_the_default_refspec_puts_it() {
        assert_eq!(
            into(&[DEFAULT], "refs/heads/feature/x").as_deref(),
            Some("refs/remotes/origin/feature/x")
        );
        assert_eq!(into(&[DEFAULT], "refs/pull/12/head"), None);
        assert_eq!(into(&[], "refs/heads/main"), None, "no refspec, no ref");
    }

    /// `gh`'s pull-request refspec beside the default, and a remote fetched
    /// into another name altogether.
    #[test]
    fn a_refspec_of_its_own_names_where_it_goes() {
        let specs = [DEFAULT, "+refs/pull/*/head:refs/remotes/origin/pr/*"];
        assert_eq!(
            into(&specs, "refs/pull/12/head").as_deref(),
            Some("refs/remotes/origin/pr/12")
        );
        assert_eq!(
            into(&["+refs/heads/*:refs/remotes/mirror/*"], "refs/heads/main").as_deref(),
            Some("refs/remotes/mirror/main")
        );
    }

    #[test]
    fn the_first_refspec_that_takes_it_in_decides() {
        assert_eq!(
            into(
                &["refs/heads/main:refs/remotes/origin/trunk", DEFAULT],
                "refs/heads/main"
            )
            .as_deref(),
            Some("refs/remotes/origin/trunk")
        );
        assert_eq!(
            into(&["refs/heads/main", DEFAULT], "refs/heads/main").as_deref(),
            Some("refs/remotes/origin/main"),
            "one fetching into no ref is passed over"
        );
    }

    #[test]
    fn a_negative_refspec_leaves_it_out_wherever_it_stands() {
        assert_eq!(
            into(&[DEFAULT, "^refs/heads/wip/*"], "refs/heads/wip/x"),
            None
        );
        assert_eq!(into(&["^refs/heads/old", DEFAULT], "refs/heads/old"), None);
        assert_eq!(
            into(&[DEFAULT, "^refs/heads/wip/*"], "refs/heads/main").as_deref(),
            Some("refs/remotes/origin/main")
        );
    }
}
