//! A scene: what a film shows and what the hand does, read from a text
//! file of one line each (the film skill has the whole syntax).
//!
//! The steps are the component's own (`WindowFilmActs.qml.in`), checked
//! here so a typo stops before the release build rather than as an
//! unknown step in the middle of a run.

/// Where a scene's repository comes from. Either way it is built once
/// for every side of the scene and copied for each (`shoot`): a preset can
/// differ between the trees two sides are shot from, and two sides that
/// start from different repositories show that difference as the change.
#[derive(Debug, PartialEq)]
pub(super) enum Repo {
    /// Built by the tree shooting first.
    Preset(String),
    /// Built by hand at the scene's base (`demo-repo <preset> --at`, then
    /// changed): copied as it stands.
    Made,
}

/// One entry of the arg the component plays.
#[derive(Debug, PartialEq)]
pub(super) enum Step {
    /// The caption from here on, by its number in [`Scene::captions`].
    Caption(usize),
    /// An act, spelled as the component reads it.
    Act(String),
}

#[derive(Debug)]
pub(super) struct Scene {
    pub(super) repo: Repo,
    /// git's arguments, run in the copied repository before the window
    /// opens.
    pub(super) prep: Vec<Vec<String>>,
    /// `[layout]` keys of the window's state.toml, over the defaults.
    pub(super) layout: Vec<(String, String)>,
    /// What a frame shows, in window coordinates: x, y, width, height.
    pub(super) views: Vec<[u32; 4]>,
    pub(super) scale: u32,
    /// How often a frame is grabbed, in milliseconds, besides the frame
    /// every act takes at once.
    pub(super) tick: u32,
    /// One subcommand of the window's git answered late, as verify-ui's
    /// `--slow-git` takes it (`<subcommand>:<ms>[:quiet][:head=<word>][:until=<station>]`,
    /// read by the shim's own parser as the scene is); empty for none.
    /// A heavy repository's wait, on the demo's: what a change to how long
    /// the reader waits is filmed with, on both sides alike.
    pub(super) slow_git: String,
    /// The window's git answers `git lfs` as missing, as verify-ui's
    /// `--no-lfs` has it: a repository needing Git LFS where git cannot
    /// run it, on both sides alike.
    pub(super) no_lfs: bool,
    /// The window starts with no identity in its global git configuration,
    /// as verify-ui's `--no-identity` has it: the scene's repository brings
    /// its own or has one set from outside (`git:config …`), on both sides
    /// alike.
    pub(super) no_identity: bool,
    /// The film keeps the shot's clock whole (`cut`): for sides that differ
    /// in how long something takes, which a still cut short would hide.
    pub(super) realtime: bool,
    /// How many tabs the window opens: the scene's repository in front,
    /// after as many empty ones as it takes (`shoot::tab_repos`) — a strip
    /// that overflows, for what the strip does.
    pub(super) tabs: u32,
    pub(super) captions: Vec<String>,
    /// Captions whose first change on screen `bake` lays at one moment on
    /// every side: what the window brings on itself (an outside change read
    /// back, a fetch's answer) lands a different beat on each run, and on
    /// one clock the sides would show it apart.
    pub(super) syncs: Vec<usize>,
    pub(super) steps: Vec<Step>,
}

/// The keys `k:` and `kc:` name, as the component's `keyOf` maps them.
const KEYS: &[&str] = &[
    "esc",
    "menu",
    "enter",
    "up",
    "down",
    "left",
    "right",
    "tab",
    "c",
    "v",
    "f",
    "f2",
    "f10",
    "space",
    "delete",
    "backspace",
    "home",
    "end",
    "pageup",
    "pagedown",
];

const MODIFIERS: &[&str] = &["ctrl", "shift", "alt"];

/// Every act verb, and how many integers it takes (`None`: free text,
/// checked by [`act`]).
const ACTS: &[(&str, Option<usize>)] = &[
    ("w", Some(1)),
    ("m", Some(2)),
    ("g", Some(5)),
    ("l", Some(2)),
    ("dl", Some(2)),
    ("r", Some(2)),
    ("d", Some(2)),
    ("u", Some(2)),
    ("wh", Some(1)),
    ("wr", Some(1)),
    ("k", None),
    ("kc", None),
    ("kd", None),
    ("ku", None),
    ("kr", None),
    ("lc", None),
    ("t", None),
    ("fw", None),
    ("cp", None),
    ("git", None),
    ("rt", None),
    ("pg", None),
    ("ws", Some(2)),
];

/// The step that lets the preset's held hook go: a word of its own, with no
/// argument.
const LET_GO: &str = "letgo";

/// The settings and steps that are their word alone (`parse`'s arms for
/// each): anything after the word is a slip.
const BARE: [&str; 5] = ["sync", "realtime", "nolfs", "noidentity", LET_GO];

/// Whether a caption is the setup's: frames under it are cut, and each
/// side's clock starts at the first frame after it. The component reads the
/// same mark to leave a frame unnumbered (`WindowFilmActs.qml.in`, `number`).
pub(super) fn is_setup(caption: &str) -> bool {
    caption.starts_with('-')
}

/// A scene before its first line: every setting at what a scene that
/// names none gets.
fn unwritten() -> Scene {
    Scene {
        repo: Repo::Made,
        prep: Vec::new(),
        layout: Vec::new(),
        views: Vec::new(),
        scale: 1,
        tick: 80,
        slow_git: String::new(),
        no_lfs: false,
        no_identity: false,
        realtime: false,
        tabs: 1,
        captions: Vec::new(),
        syncs: Vec::new(),
        steps: Vec::new(),
    }
}

pub(super) fn parse(text: &str) -> Result<Scene, String> {
    let mut scene = unwritten();
    let mut repo = None;
    for (number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |e: String| format!("line {}: {e}", number + 1);
        let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        if word.contains(':') {
            if scene.captions.is_empty() {
                return Err(at(
                    "the first step comes after a caption (`cap -` for the setup)".to_string(),
                ));
            }
            scene.steps.push(Step::Act(act(line).map_err(at)?));
            continue;
        }
        match word {
            "repo" => {
                repo = Some(match rest {
                    "" => return Err(at("`repo` names a preset, or `made`".to_string())),
                    "made" => Repo::Made,
                    preset => Repo::Preset(preset.to_string()),
                });
            }
            "prep" if !rest.is_empty() => scene
                .prep
                .push(rest.split_whitespace().map(String::from).collect()),
            "layout" => match rest.split_once(char::is_whitespace) {
                Some((key, value)) => scene
                    .layout
                    .push((key.to_string(), value.trim().to_string())),
                None => return Err(at("`layout` takes a key and its value".to_string())),
            },
            "view" => scene.views.push(four(rest).map_err(at)?),
            "scale" => scene.scale = positive(rest).map_err(at)?,
            "tick" => scene.tick = positive(rest).map_err(at)?,
            "tabs" => scene.tabs = positive(rest).map_err(at)?,
            "realtime" if rest.is_empty() => scene.realtime = true,
            "nolfs" if rest.is_empty() => scene.no_lfs = true,
            "noidentity" if rest.is_empty() => scene.no_identity = true,
            "slowgit" => {
                crate::verify::git_shim::Slow::parse(rest).map_err(at)?;
                scene.slow_git = rest.to_string();
            }
            "cap" if !rest.is_empty() => {
                scene.steps.push(Step::Caption(scene.captions.len()));
                scene.captions.push(rest.to_string());
            }
            "sync" if rest.is_empty() => {
                let caption = match scene.captions.last() {
                    None => Err(
                        "`sync` comes under the caption whose first change it lays the sides on",
                    ),
                    Some(caption) if is_setup(caption) => {
                        Err("`sync` under the setup: its frames are cut")
                    }
                    Some(_) if scene.syncs.last() == Some(&(scene.captions.len() - 1)) => {
                        Err("one `sync` to a caption")
                    }
                    Some(_) => Ok(scene.captions.len() - 1),
                };
                scene.syncs.push(caption.map_err(|e| at(e.to_string()))?);
            }
            // The hook the scene's preset holds lets go (`verify::held`):
            // git answers the held write when the scene says, not when a
            // timer runs out.
            "letgo" if rest.is_empty() => {
                if scene.captions.is_empty() {
                    return Err(at(
                        "the first step comes after a caption (`cap -` for the setup)".to_string(),
                    ));
                }
                scene.steps.push(Step::Act(LET_GO.to_string()));
            }
            bare if BARE.contains(&bare) => return Err(at(format!("`{bare}` takes nothing"))),
            "prep" | "cap" => return Err(at(format!("`{word}` takes the rest of its line"))),
            _ => return Err(at(format!("`{word}` is neither a setting nor a step"))),
        }
    }
    scene.repo = repo.ok_or("a scene names its repository (`repo <preset>` or `repo made`)")?;
    if scene.views.is_empty() {
        return Err("a scene names what its frames show (`view <x> <y> <width> <height>`)".into());
    }
    if scene.captions.iter().all(|caption| is_setup(caption)) {
        return Err("a scene has a caption past its setup, or its film is empty".into());
    }
    Ok(scene)
}

/// One act, checked against what the component reads.
fn act(line: &str) -> Result<String, String> {
    if line.contains(';') {
        return Err("a step holds no `;` (the arg's separator)".to_string());
    }
    let (verb, arg) = line.split_once(':').unwrap_or((line, ""));
    let Some((_, count)) = ACTS.iter().find(|(name, _)| *name == verb) else {
        let known: Vec<&str> = ACTS.iter().map(|(name, _)| *name).collect();
        return Err(format!(
            "`{verb}:` is no step (`cap` and {})",
            known.join(" ")
        ));
    };
    match (verb, count) {
        (_, Some(count)) => {
            let numbers: Vec<&str> = arg.split(',').collect();
            if numbers.len() != *count || numbers.iter().any(|n| n.parse::<i64>().is_err()) {
                return Err(format!("`{verb}:` takes {count} integers, comma-separated"));
            }
        }
        ("k" | "kd" | "ku", None) if !KEYS.contains(&arg) => {
            return Err(format!("`{verb}:{arg}` names no key ({})", KEYS.join(" ")));
        }
        ("kr", None) if arg != "up" && arg != "down" => {
            return Err("`kr:` repeats an arrow of the graph's walk: `up` or `down`".to_string());
        }
        ("kc", None) => match arg.split_once(',') {
            Some((modifier, key)) if MODIFIERS.contains(&modifier) && KEYS.contains(&key) => {}
            _ => {
                return Err(format!(
                    "`kc:` takes a modifier ({}) and a key",
                    MODIFIERS.join(" ")
                ));
            }
        },
        ("lc", None) => {
            let parts: Vec<&str> = arg.split(',').collect();
            if parts.len() != 3
                || !MODIFIERS.contains(&parts[0])
                || parts[1..].iter().any(|n| n.parse::<i64>().is_err())
            {
                return Err(format!(
                    "`lc:` takes a modifier ({}) and two integers",
                    MODIFIERS.join(" ")
                ));
            }
        }
        ("fw" | "cp", None) => {
            let parts: Vec<&str> = arg.split('|').collect();
            if parts.len() < 2 || parts[0].is_empty() || (verb == "cp" && parts.len() != 2) {
                return Err(format!("`{verb}:` takes a path, `|`, and what goes there"));
            }
        }
        (_, None) if arg.is_empty() || arg.starts_with('|') => {
            return Err(format!("`{verb}:` takes an argument"));
        }
        _ => {}
    }
    Ok(line.to_string())
}

fn four(text: &str) -> Result<[u32; 4], String> {
    let numbers: Result<Vec<u32>, _> = text.split_whitespace().map(str::parse::<u32>).collect();
    match numbers.as_deref() {
        Ok([x, y, width, height]) if *width > 0 && *height > 0 => Ok([*x, *y, *width, *height]),
        _ => Err("`view` takes x, y, width and height: whole numbers, the sizes above 0".into()),
    }
}

fn positive(text: &str) -> Result<u32, String> {
    match text.parse::<u32>() {
        Ok(n) if n > 0 => Ok(n),
        _ => Err(format!("`{text}` is not a whole number above 0")),
    }
}

/// The arg the component plays: the views, the scale, the tick, the side's
/// name for the band (`Side::shown`), then the steps. Text a person wrote
/// goes percent-encoded, so no separator inside it splits it.
pub(super) fn arg(scene: &Scene, side: &str) -> String {
    let views: Vec<String> = scene
        .views
        .iter()
        .map(|v| format!("{},{},{},{}", v[0], v[1], v[2], v[3]))
        .collect();
    let mut parts = vec![
        views.join("/"),
        scene.scale.to_string(),
        scene.tick.to_string(),
        encoded(side),
    ];
    for step in &scene.steps {
        parts.push(match step {
            Step::Caption(n) => format!("c:{n}|{}", encoded(&scene.captions[*n])),
            Step::Act(act) => act.clone(),
        });
    }
    parts.join(";")
}

/// The milliseconds a scene's waits and glides add up to: what the run
/// is given beyond its start.
pub(super) fn length_ms(scene: &Scene) -> u64 {
    scene
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Act(act) => act.split_once(':'),
            Step::Caption(_) => None,
        })
        .filter_map(|(verb, arg)| match verb {
            "w" => arg.parse::<u64>().ok(),
            "g" => arg.rsplit(',').next().and_then(|ms| ms.parse::<u64>().ok()),
            _ => None,
        })
        .sum()
}

/// As `encodeURIComponent` leaves it for `decodeURIComponent`: every byte
/// but the unreserved ones as `%XX`.
fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{ACTS, Repo, Step, arg, encoded, length_ms, parse};

    const SCENE: &str = "\
# A card, and a commit made from outside.
repo deep
prep branch zz-probe
layout sidebar_width 300
view 260 88 760 340
tick 40
cap -
m:900,700
w:600
cap 先頭の HEAD の行に手を置く(カードが出る)
g:900,700,600,110,450
w:1500
git:commit --allow-empty -q -m more1
";

    #[test]
    fn a_scene_reads_into_its_settings_and_steps() {
        let scene = parse(SCENE).expect("parses");
        assert_eq!(scene.repo, Repo::Preset("deep".to_string()));
        assert_eq!(scene.prep, [["branch", "zz-probe"]]);
        assert_eq!(
            scene.layout,
            [("sidebar_width".to_string(), "300".to_string())]
        );
        assert_eq!(scene.views, [[260, 88, 760, 340]]);
        assert_eq!(scene.tick, 40);
        assert!(
            !scene.realtime,
            "a film's stills are cut unless it says otherwise"
        );
        let whole = parse(&SCENE.replace("tick 40\n", "tick 40\nrealtime\n")).expect("parses");
        assert!(whole.realtime);
        assert!(parse(&SCENE.replace("tick 40\n", "tick 40\nrealtime on\n")).is_err());
        assert_eq!(scene.captions.len(), 2);
        assert_eq!(scene.steps[0], Step::Caption(0));
        assert_eq!(scene.steps[3], Step::Caption(1));
        assert_eq!(length_ms(&scene), 600 + 450 + 1500);
    }

    #[test]
    fn the_arg_carries_the_header_and_encodes_what_a_person_wrote() {
        let scene = parse(SCENE).expect("parses");
        let played = arg(&scene, "席");
        let parts: Vec<&str> = played.split(';').collect();
        assert_eq!(parts[..4], ["260,88,760,340", "1", "40", "%E5%B8%AD"]);
        assert_eq!(parts[4], "c:0|-");
        assert!(parts[7].starts_with("c:1|%E5%85%88"));
        assert_eq!(parts[10], "git:commit --allow-empty -q -m more1");
        assert_eq!(encoded("a b;c|d"), "a%20b%3Bc%7Cd");
        let header = parts
            .iter()
            .position(|part| part.starts_with("c:"))
            .expect("the scene starts with a caption");
        assert!(
            super::super::inject::component()
                .contains(&format!("acts.steps = parts.slice({header})")),
            "the component reads the steps past the arg's header of {header}"
        );
    }

    #[test]
    fn a_step_the_component_would_not_read_stops_the_scene() {
        let with = |step: &str| {
            parse(&format!(
                "repo deep\nview 0 0 10 10\ncap -\ncap x\n{step}\n"
            ))
        };
        for right in [
            "m:1,2",
            "lc:ctrl,1,2",
            "lc:shift,1,2",
            "lc:alt,1,2",
            "kd:down",
            "kr:down",
            "kr:up",
            "ku:down",
        ] {
            assert!(with(right).is_ok(), "{right}");
        }
        for wrong in [
            "m:1",
            "m:1,x",
            "k:nokey",
            "kd:nokey",
            "ku:",
            "kr:left",
            "kc:meta,esc",
            "lc:ctrl,1",
            "lc:meta,1,2",
            "cp:only",
            "zz:1",
            "t:a;b",
            "rt:",
        ] {
            assert!(with(wrong).is_err(), "{wrong}");
        }
        assert!(parse("repo deep\nview 0 0 10 10\nm:1,2\ncap x\n").is_err());
        assert_eq!(
            with("letgo").expect("parses").steps.last(),
            Some(&Step::Act("letgo".to_string()))
        );
        assert!(with("letgo now").is_err());
        assert!(parse("repo deep\nview 0 0 10 10\nletgo\ncap x\n").is_err());
        assert!(parse("repo deep\ncap -\ncap x\n").is_err());
        assert!(parse("view 0 0 10 10\ncap -\ncap x\n").is_err());
        assert!(parse("repo deep\nview 0 0 10 10\ncap -\n").is_err());
    }

    /// The late git is said as verify-ui's `--slow-git` takes it, and a slip
    /// stops the scene before the build.
    #[test]
    fn a_late_git_is_handed_on_as_verify_ui_takes_it() {
        let with = |line: &str| {
            parse(&format!(
                "repo deep\n{line}\nview 0 0 10 10\ncap -\ncap x\n"
            ))
        };
        assert_eq!(
            with("slowgit add:1500").expect("parses").slow_git,
            "add:1500"
        );
        assert!(with("slowgit add").is_err());
        assert!(with("slowgit").is_err());
        assert_eq!(parse(SCENE).expect("parses").slow_git, "");
        assert!(with("nolfs").expect("parses").no_lfs);
        let slip = with("nolfs now").expect_err("a setting that takes nothing");
        assert!(slip.contains("takes nothing"), "{slip}");
        assert!(!parse(SCENE).expect("parses").no_lfs);
        assert!(with("noidentity").expect("parses").no_identity);
        assert!(with("noidentity now").is_err());
        assert!(!parse(SCENE).expect("parses").no_identity);
    }

    /// `sync` marks the caption it comes under, past the setup, once.
    #[test]
    fn a_sync_marks_the_caption_it_comes_under() {
        let with = |lines: &str| parse(&format!("repo deep\nview 0 0 10 10\n{lines}\n"));
        let scene = with("cap -\ncap a\ncap b\nsync\nw:10\ncap c").expect("parses");
        assert_eq!(scene.syncs, [2]);
        assert_eq!(
            scene.steps.len(),
            5,
            "a setting, not a step the component plays"
        );
        assert_eq!(parse(SCENE).expect("parses").syncs, Vec::<usize>::new());
        for wrong in [
            "sync\ncap -\ncap a",
            "cap -\nsync\ncap a",
            "cap -\ncap a\nsync\nsync",
            "cap -\ncap a\nsync now",
        ] {
            assert!(with(wrong).is_err(), "{wrong}");
        }
    }

    /// One tab unless the scene asks for a strip.
    #[test]
    fn a_strip_is_asked_for_by_its_count() {
        let with = |line: &str| {
            parse(&format!(
                "repo deep\n{line}\nview 0 0 10 10\ncap -\ncap x\n"
            ))
        };
        assert_eq!(with("tabs 12").expect("parses").tabs, 12);
        assert!(with("tabs 0").is_err());
        assert!(with("tabs").is_err());
        assert_eq!(parse(SCENE).expect("parses").tabs, 1);
    }

    /// Every verb a scene may write is one the component plays.
    #[test]
    fn every_step_verb_is_one_the_component_answers_to() {
        let component = super::super::inject::component();
        for (verb, _) in ACTS {
            assert!(
                component.contains(&format!("verb === \"{verb}\"")),
                "the component plays `{verb}:`"
            );
        }
        assert!(component.contains("verb === \"c\""));
        assert!(component.contains(&format!("verb === \"{}\"", super::LET_GO)));
    }
}
