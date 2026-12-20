//! What a `linux` line asks for ahead of its command.

/// The leading options of a `linux` line, and where the command begins.
pub(super) struct Options {
    pub(super) rebuild: bool,
    pub(super) shell: bool,
    pub(super) stage: Option<String>,
    /// `--runner`: the name of a prepared copy to start the verb from
    /// ([`super::runner`]).
    pub(super) copy: Option<String>,
    /// `--container`: the gate's own container to `exec` the verb
    /// in ([`super::container::exec_in`]). Only with `--runner`.
    pub(super) container: Option<String>,
    /// `--step`: the mark a stop of this line is addressed to — on every
    /// process of the verb inside `--container`
    /// ([`super::container::stop_step`]), on the container itself where the
    /// line brings one up ([`super::own::stop`]).
    pub(super) step: Option<String>,
    pub(super) at: usize,
}

/// Options are the leading tokens only: everything from the first one
/// that is not ours belongs to the command, `--` and all.
pub(super) fn options(args: &[String]) -> Result<Options, String> {
    let mut opts = Options {
        rebuild: false,
        shell: false,
        stage: None,
        copy: None,
        container: None,
        step: None,
        at: 0,
    };
    while let Some(arg) = args.get(opts.at) {
        match arg.as_str() {
            "--rebuild" => opts.rebuild = true,
            "--shell" => opts.shell = true,
            "--runner" => {
                opts.at += 1;
                opts.copy = Some(
                    args.get(opts.at)
                        .ok_or("--runner needs the name a `linux runner <name>` prepared")?
                        .clone(),
                );
            }
            "--container" => {
                opts.at += 1;
                opts.container = Some(
                    args.get(opts.at)
                        .ok_or("--container needs the name of the gate's container")?
                        .clone(),
                );
            }
            "--step" => {
                opts.at += 1;
                opts.step = Some(
                    args.get(opts.at)
                        .ok_or("--step needs the mark this step's processes carry")?
                        .clone(),
                );
            }
            "--stage" => {
                opts.at += 1;
                let name = args.get(opts.at).ok_or("--stage needs core or app")?;
                if !matches!(name.as_str(), "core" | "app") {
                    return Err(format!("unknown stage {name:?}: core or app"));
                }
                opts.stage = Some(name.clone());
            }
            _ => break,
        }
        opts.at += 1;
    }
    let rest = &args[opts.at..];
    if !opts.shell && rest.is_empty() {
        return Err(
            "linux needs a command, e.g. `cargo xtask linux test -p platitude-core`".into(),
        );
    }
    if opts.shell && !rest.is_empty() {
        // Silently dropping the command would run bash where a check was
        // asked for.
        return Err(format!(
            "--shell takes no command (got {:?}) — drop --shell to run it, \
             or drop the command to get the shell",
            rest.join(" ")
        ));
    }
    // A container to exec into is for a prepared copy — except on `stop`,
    // which is about what is already in there — and what goes into one
    // goes in under a mark.
    let stopping = rest.first().is_some_and(|verb| verb == "stop");
    if opts.container.is_some() && opts.copy.is_none() && !stopping {
        return Err(
            "--container starts a prepared copy in the gate's container: it needs \
                    --runner <name> beside it"
                .into(),
        );
    }
    if opts.container.is_some() && opts.step.is_none() {
        return Err(
            "--container <name> needs --step <mark>: a verb in the gate's container is \
             addressed by the mark its processes carry"
                .into(),
        );
    }
    if opts.rebuild && opts.container.is_some() {
        return Err(
            "--rebuild builds an image, and --container names a container already \
                    running from one: a line cannot ask for both"
                .into(),
        );
    }
    Ok(opts)
}

#[cfg(test)]
mod tests {
    use super::options;
    use crate::linux::testkit::words;

    /// `--container` is a prepared copy's road and a marked one: a line
    /// with it and no mark, or no copy, is one nobody spelled on purpose —
    /// and so is `--rebuild` beside a container already running from an
    /// image.
    #[test]
    fn a_container_line_needs_a_copy_and_a_mark_and_nothing_to_rebuild() {
        assert!(options(&words("--container c verify-ui wip")).is_err());
        assert!(options(&words("--runner r --container c verify-ui wip")).is_err());
        // A mark alone is the container's the line brings up for itself.
        let own = options(&words("--step m clippy -p xtask")).expect("a mark and no container");
        assert_eq!(own.step.as_deref(), Some("m"));
        assert!(own.container.is_none());
        assert!(
            options(&words(
                "--rebuild --runner r --container c --step m verify-ui wip"
            ))
            .is_err()
        );
        let all = options(&words("--runner r --container c --step m verify-ui wip"))
            .expect("the copy, the container and the mark");
        assert_eq!(all.copy.as_deref(), Some("r"));
        assert_eq!(all.container.as_deref(), Some("c"));
        assert_eq!(all.step.as_deref(), Some("m"));
        assert_eq!(all.at, 6, "the command begins after the options");
        // Without a container the line is what it was.
        let copy = options(&words("--runner r verify-ui wip")).expect("a copy alone");
        assert!(copy.container.is_none() && copy.step.is_none());
        // `stop` is the one line that names a container and no copy: it is
        // about what is already in there.
        let stop = options(&words("--container c --step m stop")).expect("a stop needs no copy");
        assert_eq!(stop.container.as_deref(), Some("c"));
        assert_eq!(stop.step.as_deref(), Some("m"));
        assert!(
            options(&words("--container c stop")).is_err(),
            "a stop with no mark"
        );
        let own = options(&words("--step m stop")).expect("a stop of the step's own container");
        assert!(own.container.is_none());
    }
}
