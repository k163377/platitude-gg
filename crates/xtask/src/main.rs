//! Development task runner (`cargo xtask <command>`).

mod app_build;
mod app_env;
mod app_out;
mod awake;
mod budget;
mod command;
mod commands;
mod corpus;
mod demo;
mod deny;
mod digest;
mod docs;
mod entry;
mod film;
mod footprint;
mod gate;
mod gui;
mod hook;
mod keepsakes;
mod land;
mod lanes;
mod lex;
mod linux;
mod locks;
mod note;
mod package;
mod perf;
mod png;
mod qmltest;
mod qt;
mod reap;
mod relied_messages;
mod replay;
mod seats;
mod shipped;
mod shots;
mod still;
mod structure;
mod subprocess;
mod sweep;
mod temp;
mod toolchain;
mod tree;
mod usage;
mod verify;
mod versions;
mod wait;
mod waits;
mod watched;
mod wrap;
mod yard;

use std::process::ExitCode;

fn main() -> ExitCode {
    entry::run(|| {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let result = match args.first().map(String::as_str) {
            Some("gate") => gate::run(&args[1..]),
            Some("sweep") => sweep::run(&args[1..]),
            Some("structure") => structure::run(&args[1..]),
            Some("docs") => docs::run(&args[1..]),
            Some("waits") => waits::run(&args[1..]),
            Some("versions") => versions::run(&args[1..]),
            Some("relied-messages") => relied_messages::run(&args[1..]),
            Some("qmltest") => qmltest::run(&args[1..]),
            Some("deny") => deny::run(&args[1..]),
            Some("demo-repo") => demo::run(&args[1..]).map(|path| {
                // The path is the output: scripts consume `(cargo xtask ...)`.
                println!("{}", path.display());
            }),
            Some("verify-ui") => verify::run(&args[1..]),
            Some("replay") => replay::run(&args[1..]),
            Some("verbs") => verify::verbs(&args[1..]),
            Some("wedge-check") => verify::wedge_check(&args[1..]),
            Some("shot-check") => verify::shot_check(&args[1..]),
            Some("records-check") => verify::records_check(&args[1..]),
            Some("corpus") => corpus::run(&args[1..]),
            Some("perf") => perf::run(&args[1..]),
            Some("shipped") => shipped::run(&args[1..]),
            Some("package") => package::run(&args[1..]),
            Some("linux") => linux::run(&args[1..]),
            Some("seat") => seats::take(&args[1..]),
            Some("seats") => seats::run(&args[1..]),
            Some("shots") => shots::run(&args[1..]),
            Some("film") => film::run(&args[1..]),
            Some("footprint") => footprint::run(&args[1..]),
            Some("still") => still::run(&args[1..]),
            Some("budget") => budget::run(&args[1..]),
            Some("land") => land::run(&args[1..]),
            Some("kill") => gui::kill(&args[1..]),
            Some("launch") => gui::launch(&args[1..]),
            Some("awake") => awake::run(&args[1..]),
            Some("hook") => hook::run(&args[1..]),
            Some("wrap") => wrap::run(&args[1..]),
            _ => {
                usage::print();
                return ExitCode::from(2);
            }
        };
        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("error: {message}");
                ExitCode::FAILURE
            }
        }
    })
}

// No helpers here (.claude/rules/structure.md §分割「クレート root」).
