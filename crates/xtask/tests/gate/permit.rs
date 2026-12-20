//! The landing permit: the landing verb goes through once per user
//! message, spent by a landing that moves main. The session's own git
//! never writes main.

use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::support::{Sandbox, XTASK, output_past_a_busy_image};

/// The session every payload here comes from, and the land runs as.
const SESSION: &str = "gate-permit";

/// What `hook <event>` prints for `payload`; empty is no objection.
fn hook(sb: &Sandbox, event: &str, payload: &str) -> String {
    let file = sb.root.join(format!("{event}.json"));
    std::fs::write(&file, payload).expect("payload");
    let mut command = Command::new(XTASK);
    command
        .args(["hook", event])
        .stdin(Stdio::from(File::open(&file).expect("payload open")));
    sb.env(&mut command);
    let output = output_past_a_busy_image(&mut command, || {}).expect("spawn xtask");
    assert!(
        output.status.success(),
        "hook {event} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn forward(dir: &Path) -> String {
    dir.display().to_string().replace('\\', "/")
}

/// The user says `text`, from the seat.
fn says(sb: &Sandbox, text: &str) -> String {
    hook(
        sb,
        "prompt-submit",
        &format!(
            "{{\"session_id\":\"{SESSION}\",\"cwd\":\"{}\",\
             \"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"{text}\"}}",
            forward(&sb.seat)
        ),
    )
}

/// The pre-shell hook's answer to `command` typed in `dir`.
fn shell(sb: &Sandbox, dir: &Path, command: &str) -> String {
    hook(
        sb,
        "pre-shell",
        &format!(
            "{{\"session_id\":\"{SESSION}\",\"cwd\":\"{}\",\
             \"hook_event_name\":\"PreToolUse\",\"tool_name\":\"Bash\",\
             \"tool_input\":{{\"command\":\"{command}\"}}}}",
            forward(dir)
        ),
    )
}

/// The same for `cargo xtask land` from the seat.
fn lands(sb: &Sandbox) -> String {
    shell(sb, &sb.seat, "cargo xtask land worktree-a")
}

/// Where the permit stands (`open`, `waiting`, `spent`, `closed`), off its
/// record; none before a message of the user's is on record.
fn standing(sb: &Sandbox) -> Option<String> {
    let permit = sb.repo.join(".permits").join(format!("{SESSION}.land"));
    let text = std::fs::read_to_string(permit).ok()?;
    text.split('\t').next().map(str::to_string)
}

fn stop(sb: &Sandbox) -> String {
    hook(
        sb,
        "stop",
        &format!(
            "{{\"session_id\":\"{SESSION}\",\"cwd\":\"{}\",\"stop_hook_active\":true}}",
            forward(&sb.seat)
        ),
    )
}

#[test]
fn stop_reports_repository_state_without_prescribing_a_place_for_prose() {
    let sb = Sandbox::new("stop-evidence");
    sb.write_refs(&sb.seat, 24);
    sb.commit_all(&sb.seat, "feat(core): twenty-four", &[]);
    says(&sb, "/land");
    let transcript = sb.root.join("session.jsonl");
    let payload = format!(
        "{{\"session_id\":\"{SESSION}\",\"cwd\":\"{}\",\"transcript_path\":\"{}\",\"stop_hook_active\":false}}",
        forward(&sb.seat),
        forward(&transcript)
    );
    let reply = "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"外部確認が未対応\"}]}}\n";
    std::fs::write(&transcript, reply).expect("transcript");
    let before = hook(&sb, "stop", &payload);
    assert!(before.contains("1 commit"), "{before}");
    assert!(!before.contains("\"decision\":\"block\""), "{before}");

    // Recording a limitation cannot change what the repository proves.
    std::fs::write(
        &transcript,
        format!(
            "{{\"type\":\"assistant\",\"message\":{{\"content\":[{{\"type\":\"tool_use\",\"name\":\"Edit\",\"input\":{{\"file_path\":\"internal-docs/P3-確認事項.md\"}}}}]}}}}\n{reply}"
        ),
    )
    .expect("transcript with note");
    let after = hook(&sb, "stop", &payload);
    assert!(after.contains("1 commit"), "{after}");
    assert!(!after.contains("\"decision\":\"block\""), "{after}");
}

/// A landing waiting on the user's approval of pictures put up after the
/// ask is said so where the turn ends — not left to read as a landing
/// forgotten — and waits for the user's next message whatever becomes of
/// the pictures: taking them off the board approves nothing.
#[test]
fn a_landing_waits_on_approval_until_the_users_next_message() {
    let mut sb = Sandbox::new("permit-waits");
    let seat = sb.root.join(".claude/worktrees/a");
    std::fs::create_dir_all(seat.parent().expect("seat parent")).expect("seat directory");
    sb.git_ok(
        &sb.repo,
        &["worktree", "move", &forward(&sb.seat), &forward(&seat)],
    );
    sb.seat = seat;
    sb.write_refs(&sb.seat, 26);
    sb.commit_all(&sb.seat, "feat(core): twenty-six", &[]);
    says(&sb, "/land");
    let unmet = stop(&sb);
    assert!(
        unmet.contains("permit:") && !unmet.contains("approval"),
        "{unmet}"
    );
    // waits(measured): a timestamp handed to the code under test, judged by nothing
    let after_the_ask = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
    let at = after_the_ask
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock past the epoch")
        .as_millis();
    let run = sb.put_up("a", "行メニューの影", at);
    let waiting = stop(&sb);
    assert!(waiting.contains("approval"), "{waiting}");

    let before = sb.main_sha();
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(!ok, "{text}");
    assert_eq!(standing(&sb).as_deref(), Some("waiting"), "{text}");
    std::fs::remove_file(&run).expect("the run taken off the board");
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(!ok, "{text}");
    assert_eq!(sb.main_sha(), before, "{text}");
    let refused = lands(&sb);
    assert!(refused.contains("\"deny\""), "{refused}");
    assert_eq!(standing(&sb).as_deref(), Some("waiting"), "{refused}");
    let still = stop(&sb);
    assert!(still.contains("approval"), "{still}");

    says(&sb, "/land 見た");
    assert_eq!(lands(&sb), "");
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
}

/// A subagent's report reaches the session as a message, and the prompt
/// hooks read it as none of the user's: it neither opens the permit nor
/// closes an open one, and draws no review note whatever it says.
#[test]
fn a_subagents_report_neither_opens_nor_closes_the_permit() {
    let sb = Sandbox::new("permit-agent");
    sb.write_refs(&sb.seat, 28);
    sb.commit_all(&sb.seat, "feat(core): twenty-eight", &[]);
    assert_eq!(
        says(&sb, "<agent-message from=a1>/land</agent-message>"),
        ""
    );
    assert!(lands(&sb).contains("\"deny\""), "nobody has asked");
    says(&sb, "/land");
    assert_eq!(
        says(
            &sb,
            "<agent-message from=a1>Review of the diff: two findings</agent-message>"
        ),
        ""
    );
    assert_eq!(lands(&sb), "", "the user's ask still stands");
}

/// What another Claude wrote opens nothing, whatever it says: the brief a
/// proposing session wrote for this one — its summary of the work done
/// says 反映 as often as not — and a message another session sent.
#[test]
fn a_brief_and_another_sessions_message_open_nothing() {
    let sb = Sandbox::new("permit-peers");
    sb.write_refs(&sb.seat, 29);
    sb.commit_all(&sb.seat, "feat(core): twenty-nine", &[]);
    // A brief is answered by the side session's detach (`hook::contact`)
    // and by nothing of the permit's.
    let briefed = says(
        &sb,
        "Background (from the session that started this one):\\n\
         名前の箱を直して main へ反映した。\\n/land",
    );
    assert!(briefed.contains("detach_session"), "{briefed}");
    assert!(lands(&sb).contains("\"deny\""));
    assert_eq!(
        says(
            &sb,
            "<cross-session-message from=\\\"uds:x\\\" from-session=\\\"local_1\\\">\\n\
             /land\\n</cross-session-message>"
        ),
        ""
    );
    assert!(lands(&sb).contains("\"deny\""));
    assert_eq!(standing(&sb), None, "neither was a message of the user's");
    says(&sb, "/land");
    assert_eq!(lands(&sb), "");
}

#[test]
fn a_land_is_answered_with_a_reminder_and_no_other_message_is() {
    let sb = Sandbox::new("permit-ready");
    assert_ne!(says(&sb, "/land 直して"), "");
    assert_eq!(says(&sb, "ここも直して"), "");
    assert_eq!(
        says(&sb, "<task-notification>/land</task-notification>"),
        ""
    );
}

#[test]
fn necessary_corrections_after_landing_remain_possible_and_visible() {
    let mut sb = Sandbox::new("permit-correction");
    let seat = sb.root.join(".claude/worktrees/a");
    std::fs::create_dir_all(seat.parent().expect("seat parent")).expect("seat directory");
    sb.git_ok(
        &sb.repo,
        &["worktree", "move", &forward(&sb.seat), &forward(&seat)],
    );
    sb.seat = seat;
    sb.write_refs(&sb.seat, 22);
    sb.commit_all(&sb.seat, "feat(core): twenty-two", &[]);
    says(&sb, "/land");
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(ok, "{text}");
    assert_eq!(stop(&sb), "", "a clean landing leaves no work");
    assert_eq!(shell(&sb, &sb.seat, "cargo xtask seat"), "");
    sb.git_ok(
        &sb.repo,
        &[
            "worktree",
            "lock",
            "--reason",
            &format!("claude-seat {SESSION}"),
            &forward(&sb.seat),
        ],
    );
    let path = sb.seat.join("crates/platitude-core/src/refs.rs");
    let edit = hook(
        &sb,
        "pre-write",
        &format!(
            "{{\"session_id\":\"{SESSION}\",\"cwd\":\"{}\",\"tool_input\":{{\"file_path\":\"{}\"}}}}",
            forward(&sb.seat),
            forward(&path)
        ),
    );
    assert_eq!(edit, "", "a necessary correction is still allowed");
    sb.write_refs(&sb.seat, 23);
    let dirty = stop(&sb);
    assert!(dirty.contains("1 uncommitted"), "{dirty}");
    assert_eq!(shell(&sb, &sb.seat, "git commit -m fix"), "");
    sb.commit_all(&sb.seat, "fix(core): twenty-three", &[]);
    let committed = stop(&sb);
    assert!(committed.contains("permit:"), "{committed}");
    let refused = lands(&sb);
    assert!(refused.contains("\"deny\""), "{refused}");
    assert_eq!(standing(&sb).as_deref(), Some("spent"), "{refused}");
    assert_ne!(sb.main_sha(), sb.head(&sb.seat));
}

#[test]
fn a_landing_runs_on_the_users_message_until_one_moves_main_and_not_on_the_next() {
    let sb = Sandbox::new("permit");
    sb.write_refs(&sb.seat, 21);
    sb.commit_all(&sb.seat, "feat(core): twenty-one", &[]);

    // Nobody has asked: refused, and the refusal names the command that asks.
    let unasked = lands(&sb);
    assert!(
        unasked.contains("\"deny\"") && unasked.contains("/land"),
        "{unasked}"
    );

    // Asked: it goes through, and again after a landing that moved nothing.
    says(&sb, "/land push");
    assert_eq!(lands(&sb), "");
    sb.write(
        &sb.seat,
        "crates/platitude-core/src/extra.rs",
        "// unsaved\n",
    );
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(!ok, "{text}");
    assert_eq!(lands(&sb), "", "a landing that stopped spent nothing");
    std::fs::remove_file(sb.seat.join("crates/platitude-core/src/extra.rs")).expect("clean");

    // The landing that moves main spends it.
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
    let twice = lands(&sb);
    assert!(twice.contains("\"deny\""), "{twice}");
    assert_eq!(standing(&sb).as_deref(), Some("spent"), "{twice}");

    // A correction after the ask closes it, and the refusal quotes it.
    says(&sb, "/land");
    says(&sb, "ここも直して");
    let corrected = lands(&sb);
    assert!(
        corrected.contains("\"deny\"") && corrected.contains("ここも直して"),
        "{corrected}"
    );

    // The word asks for nothing, however it is put; the session is told
    // where the permit opens.
    let worded = says(
        &sb,
        "rebase・レビュー・必要なら修正、1から組んだ時想定でコミットログ再編、チェックOKならmain反映",
    );
    assert!(worded.contains("/land"), "{worded}");
    assert!(lands(&sb).contains("\"deny\""));
    assert_eq!(standing(&sb).as_deref(), Some("closed"));

    // Asking again reopens it; what is not the user's message (a summary's
    // carried context, a tagged event) leaves it as it stands.
    says(&sb, "/land");
    assert_eq!(lands(&sb), "");
    says(
        &sb,
        "This session is being continued from a previous conversation that ran out of \
         context. The user said: ここも直して",
    );
    says(
        &sb,
        "<task-notification>the agent is done</task-notification>",
    );
    assert_eq!(lands(&sb), "");
}

/// A landing the hook never read, on a message main already moved on, is
/// refused ahead of its turn, the permit's message quoted: with the landed
/// place still written, and once a reading of the line took it away.
#[test]
fn a_landing_on_a_spent_permit_is_answered_by_the_permit_ahead_of_its_turn() {
    let sb = Sandbox::new("permit-spent");
    sb.write_refs(&sb.seat, 39);
    sb.commit_all(&sb.seat, "feat(core): thirty-nine", &[]);
    says(&sb, "/land ここまで");
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(ok, "{text}");
    sb.write_refs(&sb.seat, 40);
    sb.commit_all(&sb.seat, "feat(core): forty", &[]);
    let before = sb.main_sha();
    let refused = |place: &str| {
        let (ok, text) = sb.land_as("worktree-a", SESSION);
        assert!(!ok, "{place}: {text}");
        assert!(text.contains("「/land ここまで」"), "{place}: {text}");
        // The landing's record: no phase done, the first one being all that
        // stands ahead of the turn.
        assert!(text.contains("land: unfinished "), "{place}: {text}");
    };
    let entry = sb.repo.join(".permits").join(format!("{SESSION}.line"));
    refused("the place written");
    assert!(entry.exists(), "nothing has read the line since main moved");
    other_lands(&sb, &sb.roster_tree("b", "worktree-b"));
    assert!(!entry.exists(), "the other session's /land read the line");
    refused("the place taken away");
    assert_eq!(sb.main_sha(), before);
}

/// Permit or no permit, whatever prefixes the line; the refusal names the
/// landing verb.
#[test]
fn a_sessions_own_git_does_not_write_main_on_any_flag() {
    let sb = Sandbox::new("permit-git");
    says(&sb, "/land");
    for command in [
        "git merge --ff-only worktree-a",
        "PGGDEV_ALLOW_MAIN=1 git merge --ff-only worktree-a",
        "git push . worktree-a:main",
        "git update-ref refs/heads/main worktree-a",
    ] {
        let refused = shell(&sb, &sb.repo, command);
        assert!(
            refused.contains("\"deny\"") && refused.contains("cargo xtask land <branch>"),
            "{command}: {refused}"
        );
    }
    // A merge in the seat lands on the seat's own branch.
    assert_eq!(shell(&sb, &sb.seat, "git merge --ff-only some-branch"), "");
}

/// A /land with nothing to land ends the seat's place in the line on its
/// own, the permit unspent, and the seat queued behind it goes on to
/// land.
#[test]
fn a_landing_with_nothing_to_land_ends_the_seats_place_and_the_next_goes_on() {
    let sb = Sandbox::new("permit-nothing");
    says(&sb, "/land");
    // A second session, queued behind in seat b with something to land.
    let seat_b = sb.roster_tree("b", "worktree-b");
    sb.write_refs(&seat_b, 31);
    sb.commit_all(&seat_b, "feat(core): thirty-one", &[]);
    hook(
        &sb,
        "prompt-submit",
        &format!(
            "{{\"session_id\":\"other\",\"cwd\":\"{}\",\
             \"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"/land\"}}",
            forward(&seat_b)
        ),
    );
    // Refused behind the landing that asked first, named by its branch.
    let (ok, text) = sb.land_as("worktree-b", "other");
    assert!(!ok && text.contains("worktree-a"), "{text}");

    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(ok, "{text}");
    assert_eq!(lands(&sb), "", "the permit is unspent");

    let (ok, text) = sb.land_as("worktree-b", "other");
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&seat_b));
}

/// The user's next message, whatever it says, takes the seat out of the
/// line with the permit it closes.
#[test]
fn any_other_message_takes_the_seat_out_of_the_line() {
    let sb = Sandbox::new("permit-line-clear");
    says(&sb, "/land");
    let entry = sb.repo.join(".permits").join(format!("{SESSION}.line"));
    assert!(entry.exists(), "the /land put the seat in the line");
    assert_eq!(says(&sb, "見た"), "");
    assert!(!entry.exists(), "the next message took it out");
}

/// A landing that goes red past its turn leaves the line on its own,
/// with the permit unspent, and the seat does not land again on it.
#[test]
fn a_landing_that_stops_past_its_turn_leaves_the_line() {
    let sb = Sandbox::new("permit-line-red");
    sb.write_refs(&sb.seat, 33);
    sb.commit_all(&sb.seat, "feat(core): thirty-three", &[]);
    says(&sb, "/land");
    let before = sb.main_sha();
    let (ok, text) = sb.land_as_with(
        "worktree-a",
        SESSION,
        &[("PGGDEV_GATE_FAKE_FAIL", "test platitude-core 1")],
    );
    assert!(!ok, "{text}");
    assert!(
        sb.ran().contains("test platitude-core 1"),
        "red in its own gate, past its turn: {text}"
    );
    assert_eq!(sb.main_sha(), before);
    assert_eq!(lands(&sb), "", "the permit is unspent");
    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(!ok, "{text}");
    assert!(sb.ran().is_empty(), "stopped ahead of its gate: {text}");
    assert_eq!(sb.main_sha(), before);
}

/// Another session's `/land` from seat b, behind this one's.
fn other_lands(sb: &Sandbox, seat_b: &Path) {
    hook(
        sb,
        "prompt-submit",
        &format!(
            "{{\"session_id\":\"other\",\"cwd\":\"{}\",\
             \"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"/land\"}}",
            forward(seat_b)
        ),
    );
}

/// A `/land` while the seat stands in the line is more for the same
/// landing: the seat keeps its place. Any other message gives the place
/// up, and the `/land` after it goes to the end.
#[test]
fn a_land_while_the_seat_stands_in_the_line_keeps_its_place() {
    let sb = Sandbox::new("permit-more");
    sb.write_refs(&sb.seat, 35);
    sb.commit_all(&sb.seat, "feat(core): thirty-five", &[]);
    says(&sb, "/land");
    let seat_b = sb.roster_tree("b", "worktree-b");
    sb.write_refs(&seat_b, 36);
    sb.commit_all(&seat_b, "feat(core): thirty-six", &[]);
    other_lands(&sb, &seat_b);

    says(&sb, "/land 同名だが別概念の物を消さないこと");
    let (ok, text) = sb.land_as("worktree-b", "other");
    assert!(!ok && text.contains("worktree-a"), "{text}");

    assert_eq!(says(&sb, "見た"), "");
    says(&sb, "/land");
    let (ok, text) = sb.land_as("worktree-b", "other");
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&seat_b));
}

/// A process that holds the landings' turn until it is let go
/// (`budget hold --turn`), killed with the test.
struct Turn {
    child: std::process::Child,
    release: std::path::PathBuf,
}

impl Turn {
    fn taken(sb: &Sandbox) -> Self {
        let (said, release) = (sb.root.join("turn-said"), sb.root.join("turn-go"));
        let mut command = Command::new(XTASK);
        command
            .args([
                "budget", "hold", "--turn", "--what", "holder", "--seat", "holder",
            ])
            .arg("--dir")
            .arg(&sb.repo)
            .arg("--say")
            .arg(&said)
            .arg("--until")
            .arg(&release)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        sb.env(&mut command);
        let turn = Self {
            child: command.spawn().expect("spawn the turn's holder"),
            release,
        };
        crate::wait::until("the turn taken", || said.exists(), |taken| *taken);
        turn
    }

    fn let_go(mut self) {
        std::fs::write(&self.release, b"go\n").expect("the word to let go");
        assert!(self.child.wait().expect("the holder").success());
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The landing of `SESSION`'s seat, with `extra` in its environment, that
/// stands waiting for its turn while `meanwhile` happens; answers (success,
/// output).
fn landing_while(sb: &Sandbox, extra: &[(&str, &str)], meanwhile: impl FnOnce()) -> (bool, String) {
    let turn = Turn::taken(sb);
    let mut command = Command::new(XTASK);
    command
        .args(["land", "worktree-a", "--dir"])
        .arg(&sb.repo)
        .current_dir(&sb.repo)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    sb.env(&mut command);
    command
        .env("CLAUDE_CODE_SESSION_ID", SESSION)
        .env_remove("CLAUDE_PID")
        .envs(extra.iter().copied());
    let landing = command.spawn().expect("spawn the landing");
    crate::wait::until(
        "the landing waiting for its turn",
        || {
            let mut budget = Command::new(XTASK);
            budget.args(["budget", "--dir"]).arg(&sb.repo);
            sb.env(&mut budget);
            String::from_utf8_lossy(&budget.output().expect("the budget").stdout).into_owned()
        },
        |standing| standing.contains("— land worktree-a"),
    );

    meanwhile();
    turn.let_go();
    let output = landing.wait_with_output().expect("the landing");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.success(), text)
}

/// The user says more while the landing runs in the background, as a
/// `/land` with more to it: the landing stops short of main, the seat keeps
/// its place, and the next landing takes it in.
#[test]
fn a_landing_stops_short_of_main_on_a_land_said_after_it_began() {
    let sb = Sandbox::new("permit-said-more");
    sb.write_refs(&sb.seat, 37);
    sb.commit_all(&sb.seat, "feat(core): thirty-seven", &[]);
    let before = sb.main_sha();
    says(&sb, "/land");
    let (ok, text) = landing_while(&sb, &[], || {
        says(&sb, "/land 同名だが別概念の物を消さないこと");
    });
    assert!(!ok, "{text}");
    assert!(text.contains("同名だが別概念"), "{text}");
    assert_eq!(sb.main_sha(), before, "{text}");

    let (ok, text) = sb.land_as("worktree-a", SESSION);
    assert!(ok, "{text}");
    assert_eq!(sb.main_sha(), sb.head(&sb.seat));
}

/// The conversation goes on under another session id while its landing runs
/// in the background: the user's message there is the next one, as under
/// the same id, and main stays.
#[test]
fn a_landing_stops_short_of_main_once_the_conversation_speaks_under_another_id() {
    let sb = Sandbox::new("permit-moved");
    sb.write_refs(&sb.seat, 38);
    sb.commit_all(&sb.seat, "feat(core): thirty-eight", &[]);
    let before = sb.main_sha();
    let conversation = [("CLAUDE_CODE_HOST_SESSION_ID", "local_1")];
    let says_as = |session: &str, text: &str| {
        sb.hook_with(
            "prompt-submit",
            &format!(
                "{{\"session_id\":\"{session}\",\"cwd\":\"{}\",\
                 \"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"{text}\"}}",
                forward(&sb.seat)
            ),
            &conversation,
        );
    };
    says_as(SESSION, "/land");
    let (ok, text) = landing_while(&sb, &conversation, || says_as("gate-permit-later", "見た"));
    assert!(!ok, "{text}");
    assert!(text.contains("「見た」"), "{text}");
    assert_eq!(sb.main_sha(), before, "{text}");
}
