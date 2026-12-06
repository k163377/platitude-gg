//! `cargo xtask film` — behaviour as an animation: a scene played into
//! the headless window with real input events and grabbed every tick, on
//! base and on the seat (`crate::side`), and the sides baked into APNGs on
//! one clock for the board (film skill).
//!
//! The verb that plays the scene is put into the tree for a side's build
//! and taken out right after it (`inject`, `build`), and each side plays
//! its kept build. The frames are drawn by the app — the hand and the
//! caption band included — so this side reads PNGs only to compare them,
//! and carries them into the APNG as they are (`png::animate`).

mod bake;
mod build;
mod changes;
mod cli;
mod cut;
mod inject;
mod scene;
mod shoot;

pub(crate) use build::borrowed;
pub(crate) use cli::run;
#[cfg(test)]
pub(crate) use inject::PAYLOAD;

use std::path::{Path, PathBuf};

use crate::command::{self, Permission, Where};

pub(crate) static RESTORE: command::Command = command::Command {
    id: "film.restore",
    call: "film restore",
    purpose: "give back a tree a cut-off film left: off base, the film verb out",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static BASE: command::Command = command::Command {
    id: "film.base",
    call: "film base",
    purpose: "base's release with the film verb in, built once per base in this tree and kept",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static SHOOT: command::Command = command::Command {
    id: "film.shoot",
    call: "film shoot <scene>",
    purpose: "a scene on base and on the seat, headless, baked for the board",
    run_in: Where::Seat,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static BAKE: command::Command = command::Command {
    id: "film.bake",
    call: "film bake <scene>",
    purpose: "a scene's sides as APNGs on one clock, for the board",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static CHANGES: command::Command = command::Command {
    id: "film.changes",
    call: "film changes <scene>",
    purpose: "when a side's picture changed and where",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] = &[&SHOOT, &BAKE, &CHANGES, &BASE, &RESTORE];

/// The scene file `named` means: a path as it is, or a bare name for the
/// scene of that name under target/film/scenes/.
fn scene_file(tree: &Path, named: &Path) -> PathBuf {
    if named.exists() || named.extension().is_some() || named.components().count() > 1 {
        return named.to_path_buf();
    }
    tree.join("target")
        .join("film")
        .join("scenes")
        .join(named)
        .with_extension("film")
}

/// Where a scene's repositories, settings and frames go: under this tree's
/// target/, by the scene file's name.
fn scene_dir(tree: &Path, scene: &Path) -> Result<PathBuf, String> {
    let stem = scene
        .file_stem()
        .ok_or_else(|| format!("{} names no file", scene.display()))?;
    Ok(tree.join("target").join("film").join(stem))
}
