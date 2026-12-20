//! What a change to one file owes, off the tree as it stands: agent
//! controls owe their tests without owing runs of the app, and a file of
//! methods owes what calls them.

use std::path::PathBuf;

use super::steps::select;
use super::{Ask, Lines, Reading, Step, Tiers};
use crate::gate::graph::{self, Graph};
use crate::gate::lines::Shown;
use crate::gate::shown::Composition;

/// This tree, read as a plan reads it.
struct Tree {
    dir: PathBuf,
    g: Graph,
    lines: Lines,
    shown: Shown,
    tiers: Tiers,
}

impl Tree {
    fn read() -> Self {
        let dir = crate::tree::workspace_root();
        let lines = Lines::load(&dir).expect("registered lines");
        Self {
            g: graph::build(&dir).expect("the current source graph"),
            shown: lines.shown(&Composition::read(&dir).expect("composition")),
            lines,
            tiers: Tiers::load(&dir).expect("line tiers"),
            dir,
        }
    }

    /// The steps a change to `file` alone owes before a merge, its reach
    /// read as `os` compiles it.
    fn owed(&self, file: &str, os: &str) -> Vec<Step> {
        let read = Reading {
            dir: &self.dir,
            lines: &self.lines,
            added: &[],
            shown: &self.shown,
            tiers: &self.tiers,
            everything: false,
            whole_tier: false,
        };
        let ask = Ask {
            main_ref: "main",
            host_only: false,
            related: false,
            whole: false,
            fresh: false,
            extra_verbs: &[],
        };
        let changed = vec![file.to_string()];
        let reach = self.g.reach_on(&changed, os);
        select(&self.g, &read, &reach, &changed, &ask).0
    }
}

#[test]
fn agent_controls_owe_tests_but_no_app_runs() {
    let tree = Tree::read();
    // Split paths keep these test subjects out of the graph's literal reads.
    let src = format!("crates/{}/src", "xtask");
    for file in [
        format!("{src}/hook/codex.rs"),
        format!("{src}/hook/codex_land.rs"),
        format!("{src}/hook/language.rs"),
        format!("{}/{}", ".codex", "hooks.json"),
        format!("{}/{}", ".claude", "settings.json"),
    ] {
        for os in ["windows", "linux"] {
            let steps = tree.owed(&file, os);
            let app: Vec<_> = steps
                .iter()
                .filter(|s| s.builds_app)
                .map(|s| &s.id)
                .collect();
            assert!(app.is_empty(), "{file} on {os}: {app:?}");
            if file.ends_with(".rs") {
                assert!(
                    steps.iter().any(|s| s.id.starts_with("test xtask")),
                    "{file} on {os}: {steps:?}"
                );
            }
        }
    }
    // The same selector still owes app runs when its driver changes.
    let steps = tree.owed(&format!("{src}/verify/options.rs"), std::env::consts::OS);
    assert!(steps.iter().any(|s| s.builds_app));
}

/// No caller of a method names the file its `impl` stands in. A core file
/// holding methods of the session alone still owes the integration tests
/// and the app's that call them, and an app file holding a model's presses
/// alone the runs that press them.
#[test]
fn a_file_of_methods_owes_the_tests_and_the_runs_that_call_them() {
    let tree = Tree::read();
    let session = format!("crates/{}/src/session/heap.rs", "platitude-core");
    let presses = format!(
        "crates/{}/src/models/repo_tab/ops_stage.rs",
        "platitude-app"
    );
    for os in ["windows", "linux"] {
        let owed = tree.owed(&session, os);
        for (tests, module) in [
            ("test it ", "session_integration::"),
            ("test platitude-app ", "models::repo_tab::tests::presses::"),
        ] {
            // Unfiltered, or the module among its filters.
            let runs = owed.iter().any(|step| {
                step.id.starts_with(tests)
                    && (step.id.contains("(all)") || step.command.iter().any(|word| word == module))
            });
            assert!(runs, "{tests}{module} on {os}: {:?}", ids(&owed));
        }
        let owed = tree.owed(&presses, os);
        assert!(
            owed.iter().any(|step| step.id.starts_with("verify ")),
            "{presses} on {os}: {:?}",
            ids(&owed)
        );
    }
}

fn ids(steps: &[Step]) -> Vec<&String> {
    steps.iter().map(|s| &s.id).collect()
}
