//! `film shoot`: each scene on base and on the seat (`crate::side`),
//! headless — each side's kept build (`build`), a copy of the scene's
//! repository, a settings dir of its own, and `verify-ui film` playing the
//! scene into the side's directory — then baked (`bake`). Called with the
//! tree held and given back (`build::hold`, `build::restore`).
//!
//! **A film is a recording, not a test**: a write the scene shows turned
//! down, a window the product closes, a run verify-ui would call red — the
//! frames grabbed are the film, and only a side with no frames stops it.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::scene::{self, Repo, Scene};
use crate::side::Side;

/// The scene's repository as built once: every side copies it. Named so no
/// file a preset tracks carries it (`demo::copy_root` rebinds the name).
pub(super) const REPO: &str = "pgg-film-repo";

/// Which preset the repository was built from, beside it.
const REPO_PRESET: &str = "repo-preset.txt";

/// The scene's text as each side was shot from it, so `bake` takes only
/// the sides of the scene as it stands.
pub(super) const SCENE_COPY: &str = "scene.txt";

pub(super) const CAPTIONS: &str = "captions.txt";

pub(super) struct Options {
    pub(super) scenes: Vec<PathBuf>,
    /// The one side named; base and the seat when none is.
    pub(super) side: Option<Side>,
    pub(super) fresh_repo: bool,
}

pub(super) fn parse(args: &[String]) -> Result<Options, String> {
    let mut scenes = Vec::new();
    let mut sides = crate::side::Flags::default();
    let mut fresh_repo = false;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            flag if sides.take(flag, &mut it)? => {}
            "--fresh-repo" => fresh_repo = true,
            other if other.starts_with("--") => return Err(format!("unknown option {other}")),
            scene => scenes.push(PathBuf::from(scene)),
        }
    }
    if scenes.is_empty() {
        return Err("film shoot needs a scene".into());
    }
    Ok(Options {
        scenes,
        side: sides.side()?,
        fresh_repo,
    })
}

pub(super) fn run(tree: &Path, opts: &Options) -> Result<(), String> {
    // Every scene read before anything builds: a typo stops here.
    let mut scenes = Vec::new();
    for named in &opts.scenes {
        let path = super::scene_file(tree, named);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("reading {}: {e}", path.display()))?;
        let scene = scene::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        scenes.push((super::scene_dir(tree, &path)?, text, scene));
    }
    let sides = match opts.side {
        Some(side) => vec![side],
        None => vec![Side::Base, Side::Seat],
    };
    // base first: its build moves the tree, which the seat's is made from.
    for &side in &sides {
        match side {
            Side::Base => super::build::base(tree)?,
            here => super::build::here(tree, here)?,
        }
    }
    for (dir, text, scene) in &scenes {
        // One repository for every side of the scene: built again at most
        // once, for the first.
        for (n, &side) in sides.iter().enumerate() {
            shoot(dir, scene, text, side, opts.fresh_repo && n == 0)?;
        }
        super::bake::bake(dir, text)?;
    }
    Ok(())
}

fn shoot(
    dir: &Path,
    scene: &Scene,
    text: &str,
    side: Side,
    fresh_repo: bool,
) -> Result<(), String> {
    let word = side.word();
    let work = repository(dir, scene, &word, fresh_repo)?;
    let root = work
        .parent()
        .ok_or("a copied repository stands in a root")?;
    prep(root, &work, &scene.prep)?;

    let config = fresh(&dir.join(format!("cfg-{word}")))?;
    std::fs::write(config.join("state.toml"), state(scene))
        .map_err(|e| format!("writing the state: {e}"))?;
    let shots = fresh(&dir.join(&word))?;
    std::fs::write(shots.join(SCENE_COPY), text).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(CAPTIONS), scene.captions.join("\n") + "\n")
        .map_err(|e| e.to_string())?;

    let runner = std::env::current_exe().map_err(|e| format!("where this runner is: {e}"))?;
    let mut command = Command::new(runner);
    command
        .arg("verify-ui")
        .arg("film")
        .arg(scene::arg(scene, &side.shown()))
        // Offscreen, Qt's style hints turn hover effects off, and with them the
        // controls' `hoverEnabled` default: a hand on a menu row would light
        // nothing and raise no tip. A film plays the hand of a desktop. Set on
        // the app alone (`--app-env`): the runner between has no use for it.
        .arg("--app-env")
        .arg("QT_QUICK_CONTROLS_HOVER_ENABLED=1");
    // The tab opened last is the one in front: the scene's own.
    for tab in tab_repos(dir, &word, scene.tabs)? {
        command.arg("--repo").arg(tab);
    }
    command
        .arg("--repo")
        .arg(&work)
        .arg("--config-dir")
        .arg(&config)
        .arg("--shot-dir")
        .arg(&shots)
        // A refusal the scene shows is the film, not a broken run.
        .args([
            "--no-board",
            "--no-build",
            "--allow-write-failure",
            "--watchdog-ms",
        ])
        .arg(ceiling_ms(scene).to_string())
        .args(side_flags(side));
    if !scene.slow_git.is_empty() {
        command.arg("--slow-git").arg(&scene.slow_git);
    }
    if scene.no_lfs {
        command.arg("--no-lfs");
    }
    if scene.no_identity {
        command.arg("--no-identity");
    }
    let status = command
        .status()
        .map_err(|e| format!("starting verify-ui: {e}"))?;
    let frames = std::fs::read_to_string(shots.join("frames.tsv")).map_err(|_| {
        format!(
            "verify-ui ({status}) left no frames.tsv in {}: the run's own lines above say why",
            shots.display()
        )
    })?;
    println!(
        "film: {} — {} frames of {} in {}{}",
        dir.file_name().unwrap_or_default().to_string_lossy(),
        frames
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count(),
        side.shown(),
        shots.display(),
        if status.success() {
            String::new()
        } else {
            format!(" (verify-ui: {status} — not a film's verdict)")
        }
    );
    Ok(())
}

/// The flags that tell verify-ui which side it plays and writes beside the
/// frames (`crate::side`).
fn side_flags(side: Side) -> Vec<String> {
    match side {
        Side::Base | Side::Seat => vec!["--side".to_string(), side.word()],
        Side::Candidate { over, .. } => vec![
            "--candidate".to_string(),
            side.word(),
            "--over".to_string(),
            match over {
                crate::side::Over::Base => "base".to_string(),
                crate::side::Over::Seat => "seat".to_string(),
            },
        ],
    }
}

/// What the run is given: its start, then the scene's own waits twice
/// over — a loaded machine slows the frames, not the scene's clock.
fn ceiling_ms(scene: &Scene) -> u64 {
    (60_000 + 2 * scene::length_ms(scene)).max(120_000)
}

/// The side's own copy of the scene's repository, built first if it is not
/// standing (or another preset's, or `fresh` asks for it).
fn repository(dir: &Path, scene: &Scene, side: &str, fresh: bool) -> Result<PathBuf, String> {
    let built = dir.join(REPO);
    match &scene.repo {
        Repo::Preset(preset) => {
            let note = dir.join(REPO_PRESET);
            let standing = std::fs::read_to_string(&note).is_ok_and(|was| was.trim() == preset);
            if fresh || !standing || !built.join("repo").is_dir() {
                if built.exists() {
                    std::fs::remove_dir_all(&built)
                        .map_err(|e| format!("clearing {}: {e}", built.display()))?;
                }
                crate::demo::create(preset, Some(built.clone()))?;
                std::fs::write(&note, format!("{preset}\n")).map_err(|e| e.to_string())?;
                println!("film: built {preset} at {} for every side", built.display());
            }
        }
        Repo::Made if !built.join("repo").is_dir() => {
            return Err(format!(
                "`repo made` copies {}, and no repository stands there: build it with `{} --at \
                 {}` and change it",
                built.join("repo").display(),
                crate::demo::DEMO_REPO.line(),
                built.display()
            ));
        }
        Repo::Made => {}
    }
    let root = dir.join(format!("pgg-film-{side}"));
    crate::demo::copy_root(&built, &root)?;
    let work = root.join("repo");
    own_repository(&work)?;
    Ok(work)
}

/// `work` is a repository of its own: a copy that went wrong would hand
/// every git below to the tree this runner stands in.
fn own_repository(work: &Path) -> Result<(), String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(work)
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .map_err(|e| format!("starting git: {e}"))?;
    let top = String::from_utf8_lossy(&out.stdout)
        .trim()
        .replace('\\', "/");
    let want = work.to_string_lossy().replace('\\', "/");
    if !out.status.success() || !top.eq_ignore_ascii_case(&want) {
        return Err(format!(
            "{} is not a repository of its own (git answers {top:?})",
            work.display()
        ));
    }
    Ok(())
}

/// The scene's git, before the window opens: under the copy's own
/// settings, as the preset was built.
fn prep(root: &Path, work: &Path, prep: &[Vec<String>]) -> Result<(), String> {
    for args in prep {
        let out = Command::new("git")
            .args(args)
            .current_dir(work)
            .env("GIT_CONFIG_GLOBAL", root.join(crate::demo::BUILD_GITCONFIG))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .map_err(|e| format!("starting git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "prep `git {}` failed: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    Ok(())
}

/// The tabs a scene opens before its own (`tabs <n>`): empty repositories,
/// named apart so the strip reads them as tabs of their own, built again
/// for each side.
fn tab_repos(dir: &Path, side: &str, tabs: u32) -> Result<Vec<PathBuf>, String> {
    if tabs <= 1 {
        return Ok(Vec::new());
    }
    let root = fresh(&dir.join(format!("pgg-film-tabs-{}", side)))?;
    (1..tabs)
        .map(|n| {
            let path = root.join(format!("tab-{n:02}"));
            let out = Command::new("git")
                .args(["init", "-q"])
                .arg(&path)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .output()
                .map_err(|e| format!("starting git: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "git init {} failed: {}",
                    path.display(),
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            Ok(path)
        })
        .collect()
}

/// A directory emptied for this run.
fn fresh(dir: &Path) -> Result<PathBuf, String> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).map_err(|e| format!("clearing {}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("making {}: {e}", dir.display()))?;
    Ok(dir.to_path_buf())
}

/// The window every side opens in: one size, the panels the films were
/// framed against, and the scene's own layout keys over them.
fn state(scene: &Scene) -> String {
    let mut layout: Vec<(String, String)> = [
        ("commands_height", "280"),
        ("details_tree", "true"),
        ("details_width", "400"),
        ("diff_split", "false"),
        ("graph_labels_width", "-1"),
        ("graph_lanes_width", "-1"),
        ("sidebar_collapsed", "false"),
        ("sidebar_width", "260"),
        ("wip_tree", "true"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_string(), value.to_string()))
    .collect();
    for (key, value) in &scene.layout {
        match layout.iter_mut().find(|(known, _)| known == key) {
            Some(entry) => entry.1.clone_from(value),
            None => layout.push((key.clone(), value.clone())),
        }
    }
    let mut text = String::from("version = 1\n\n[layout]\n");
    for (key, value) in layout {
        text.push_str(&format!("{key} = {value}\n"));
    }
    text.push_str(
        "\n[layout.sections]\nbranches = true\nremotes = true\nstashes = true\ntags = true\n\
         worktree = true\n\n[window]\nheight = 900\nmaximized = false\nwidth = 1440\n",
    );
    text
}

#[cfg(test)]
mod tests {
    use super::state;
    use crate::film::scene::parse;

    #[test]
    fn the_scene_s_layout_keys_go_over_the_defaults() {
        let scene = parse("repo deep\nlayout sidebar_width 300\nview 0 0 9 9\ncap -\ncap x\n")
            .expect("parses");
        let text = state(&scene);
        assert!(text.contains("\nsidebar_width = 300\n"));
        assert_eq!(text.matches("sidebar_width").count(), 1);
        assert!(text.contains("width = 1440"));
    }
}
