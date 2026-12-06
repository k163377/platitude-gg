//! `cargo xtask film <shoot|bake|changes|base|restore>`.

use crate::tree::workspace_root;

const USAGE: &str = "\
cargo xtask film <command>   (the film skill has the scene syntax)

  shoot <scene>... [--side base|seat | --candidate <a-f> --over base|seat]
        [--fresh-repo]
            Each scene on base and on the seat — or on the one side named —
            headless, into target/film/<scene>/<side>/, then baked: every
            side shot from the scene as it stands, as film.png on one clock,
            and the last frame under each caption. A scene is a path or a
            name under target/film/scenes/.
            Each side plays its own build with the film verb in, kept under
            target/sides/<side>/ and made again only when its source moved:
            base's — where this seat's branch left main — once per base, in
            this tree, set at base for the build and put back (a tree with
            changes not committed is not moved: commit first); the seat's
            once per state of the tree. A candidate is the seat's tree as it
            stands, shot under its letter and against what it names.
            --fresh-repo builds the scene's repository again rather than
            copying the one standing.
  bake <scene>
            The sides shot again as film.png on one clock (shoot bakes; this
            is for a side shot after the others).
  changes <scene> --side base|seat | --candidate <a-f> --over base|seat
            Each frame whose picture changed from the one before, with the
            box that changed.
  base      base's build alone (shoot and `verify-ui --side base` make it
            when it is not kept).
  restore   Gives back a tree a cut-off film left at base or with the film
            verb in (shoot and base do so first).
";

pub(crate) fn run(args: &[String]) -> Result<(), String> {
    let tree = workspace_root();
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("shoot") => {
            let opts = super::shoot::parse(rest)?;
            let _held = super::build::hold(&tree)?;
            super::build::restore(&tree)?;
            super::shoot::run(&tree, &opts)
        }
        Some("bake") => super::bake::run(&tree, rest),
        Some("changes") => super::changes::run(&tree, rest),
        Some("base") => {
            let _held = super::build::hold(&tree)?;
            super::build::restore(&tree)?;
            super::build::base(&tree)
        }
        Some("restore") => {
            let _held = super::build::hold(&tree)?;
            super::build::restore(&tree)
        }
        _ => {
            print!("{USAGE}");
            Err("film needs a command".into())
        }
    }
}
