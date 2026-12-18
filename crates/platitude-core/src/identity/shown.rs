//! The people a commit records as `.mailmap` spells them — how the graph
//! and the details pane show them (`%aN` / `%aE`, `parse::log`), the
//! spelling faces are drawn from and told apart by (`avatar::key`).

use super::*;

/// `people` through one `git check-mailmap`: the name and address
/// `.mailmap` gives each pair, or the pair as it is where it maps neither,
/// in the order given. Nothing to look up for one without an address, and
/// no git where none has one. When it is read again is the session's
/// (`RepoSession::read_identity_shown`).
pub async fn shown(
    executor: &GitExecutor,
    workdir: &Path,
    people: &[Identity],
    cancel: &CancellationToken,
) -> Result<Vec<Identity>, GitError> {
    let contacts: Vec<String> = people
        .iter()
        .filter_map(|person| {
            let email = person.email.as_deref()?;
            Some(match person.name.as_deref() {
                Some(name) => format!("{name} <{email}>"),
                None => format!("<{email}>"),
            })
        })
        .collect();
    if contacts.is_empty() {
        return Ok(people.to_vec());
    }
    // A name may start with a dash.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["check-mailmap", "--end-of-options"])
        .args(contacts);
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    let mut mapped = text.lines().map(parse_contact);
    people
        .iter()
        .map(|person| match person.email {
            None => Some(person.clone()),
            Some(_) => mapped.next().flatten(),
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| GitError::UnexpectedOutput {
            command: "git check-mailmap".to_string(),
            message: "a contact is not `Name <address>`".to_string(),
        })
}

/// One person as git prints one — `Name <address>`, or `<address>` where it
/// has no name (v2.43.0 `builtin/check-mailmap.c`) — up to its `>`, whatever
/// follows (the date of a `git var` ident). git keeps `<` and `>` out of
/// both halves (`ident.c` `strbuf_addstr_without_crud`).
pub(super) fn parse_contact(text: &str) -> Option<Identity> {
    let (inner, _) = text.split_once('>')?;
    let (name, email) = inner.rsplit_once('<')?;
    let non_empty = |s: &str| (!s.is_empty()).then(|| s.to_string());
    Some(Identity {
        name: non_empty(name.trim_end_matches(' ')),
        email: non_empty(email),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_reads_back_in_its_two_halves() {
        let both = parse_contact("Tanaka Yuki <yuki.tanaka@example.com>\n").expect("a contact");
        assert_eq!(both.name.as_deref(), Some("Tanaka Yuki"));
        assert_eq!(both.email.as_deref(), Some("yuki.tanaka@example.com"));
        let bare = parse_contact("<yuki@example.com>\n").expect("a contact");
        assert_eq!(bare.name, None);
        assert_eq!(bare.email.as_deref(), Some("yuki@example.com"));
        assert_eq!(parse_contact("no address\n"), None);
    }

    /// A `git var` ident: the person, then the date, which is no part of it;
    /// an empty address is none.
    #[test]
    fn an_ident_reads_back_as_its_person() {
        let person = parse_contact("A, Name <a@example.com> 1797555185 +0900\n").expect("an ident");
        assert_eq!(person.name.as_deref(), Some("A, Name"));
        assert_eq!(person.email.as_deref(), Some("a@example.com"));
        let addressless = parse_contact("U <> 1797555185 +0900\n").expect("an ident");
        assert_eq!(addressless.name.as_deref(), Some("U"));
        assert_eq!(addressless.email, None);
    }
}
