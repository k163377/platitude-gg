//! Codex lifecycle events carry the landing permit, install the gate's git
//! hook at SessionStart, and refuse a shell line that writes main by hand
//! or takes its git out from under the gate (`codex_git`).

use super::payload::{deny, own_string_field};

pub(super) fn run(input: &str) {
    if let Err(error) = super::codex_land::prompt(input) {
        eprintln!("Codex landing permit: {error}");
    }
    if let Some(reason) = super::codex_git::refusal(input) {
        deny(&reason);
    }
    if own_string_field(input, "hook_event_name").as_deref() == Some("SessionStart")
        && let Some(cwd) = own_string_field(input, "cwd")
        && let Err(error) = crate::gate::hooks::install(std::path::Path::new(&cwd))
    {
        eprintln!("The gate's git hook could not be installed: {error}");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn session_start_installs_the_git_hook_in_a_fresh_clone() {
        let yard = crate::yard::Yard::new("codex-install");
        let root = yard.to_str().unwrap();
        let git = |args: &[&str]| crate::subprocess::git_query(root, args);
        assert!(git(&["init"]).is_some());
        std::fs::create_dir_all(yard.join(".githooks")).unwrap();
        std::fs::write(
            yard.join(".githooks/reference-transaction"),
            include_str!("../../../../.githooks/reference-transaction"),
        )
        .unwrap();
        assert!(git(&["config", "--get", "core.hooksPath"]).is_none());
        let input = format!(
            r#"{{"session_id":"codex-install-test","cwd":"{}","hook_event_name":"SessionStart"}}"#,
            root.replace('\\', "/")
        );
        super::run(&input);
        let installed = git(&["config", "--get", "core.hooksPath"]).unwrap();
        assert!(
            std::path::Path::new(&installed)
                .join("reference-transaction")
                .is_file()
        );
        super::run(&input);
        assert_eq!(
            git(&["config", "--get", "core.hooksPath"]).as_deref(),
            Some(installed.as_str())
        );
    }

    #[test]
    fn native_prompt_registers_the_owned_seat_and_closes_on_the_next_message() {
        let yard = crate::yard::Yard::new("codex-land");
        let root = yard.to_str().unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(root)
                .args(["-c", "user.name=test", "-c", "user.email=test@example.test"])
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
        };
        git(&["init"]);
        git(&["commit", "--allow-empty", "-m", "init"]);
        let seat = yard.join(".claude/worktrees/c");
        git(&[
            "worktree",
            "add",
            "-b",
            "worktree-c",
            seat.to_str().unwrap(),
        ]);
        git(&[
            "worktree",
            "lock",
            "--reason",
            "claude-seat codex-test",
            seat.to_str().unwrap(),
        ]);
        let input = |turn: &str, prompt: &str| {
            format!(
                r#"{{"session_id":"codex-test","cwd":"{}","hook_event_name":"UserPromptSubmit","turn_id":"{turn}","prompt":"{prompt}"}}"#,
                root.replace('\\', "/")
            )
        };
        super::run(&input("first", "/land"));
        assert!(super::super::permit::is_open(root, "codex-test"));
        let entry = super::super::permit::kept_file(root, "codex-test", "line").unwrap();
        let line = std::fs::read_to_string(&entry).unwrap();
        assert!(line.contains(&seat.to_string_lossy().replace('\\', "/")));
        super::super::permit::landed(root, "codex-test", None);
        super::run(&input("first", "/land"));
        assert!(!super::super::permit::is_open(root, "codex-test"));
        super::run(&input("second", "/land"));
        assert!(super::super::permit::is_open(root, "codex-test"));
        // More for the same landing: the place stays where it was taken.
        let queued = |entry: &std::path::Path| {
            let text = std::fs::read_to_string(entry).unwrap();
            text.split('\t').next().unwrap().to_string()
        };
        let place = queued(&entry);
        super::run(&input("second-more", "/land push"));
        assert!(super::super::permit::is_open(root, "codex-test"));
        assert_eq!(queued(&entry), place);
        super::run(&input("third", "continue"));
        assert!(!super::super::permit::is_open(root, "codex-test"));
        assert!(!entry.exists());
        super::run(&input("first", "/land"));
        let replay_closed = !super::super::permit::is_open(root, "codex-test");
        let message_time = fallback(&yard, root);
        assert_eq!((replay_closed, message_time), (true, true));
    }

    fn fallback(yard: &std::path::Path, root: &str) -> bool {
        use super::super::{codex_land::sync_from, permit};
        let sessions = yard.join("sessions");
        std::fs::create_dir(&sessions).unwrap();
        let file = sessions.join("rollout-codex-test.jsonl");
        let at = crate::land::line::now() / 1000 + 2;
        let write = |turn: &str, prompt: &str, time: u64| {
            std::fs::write(&file, format!(
                "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"codex-test\",\"thread_source\":\"user\"}}}}\n{{\"type\":\"response_item\",\"payload\":{{\"role\":\"user\",\"content\":[{{\"type\":\"input_text\",\"text\":\"{prompt}\"}}],\"internal_chat_message_metadata_passthrough\":{{\"turn_id\":\"{turn}\",\"create_time\":{time},\"content_item_metadata\":[{{\"provenance\":{{\"type\":\"user\"}}}}]}}}}}}\n"
            )).unwrap();
        };
        write("fallback", "/land", at);
        sync_from(root, "codex-test", &sessions).unwrap();
        assert!(permit::is_open(root, "codex-test"));
        let message_time =
            permit::asked(root, "codex-test").unwrap().millis() == u128::from(at) * 1000;
        crate::land::line::leave(root, "codex-test", "review decision");
        let entry = permit::kept_file(root, "codex-test", "line").unwrap();
        let left = std::fs::read_to_string(&entry).unwrap();
        sync_from(root, "codex-test", &sessions).unwrap();
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), left);
        permit::wait_for_approval(root, "codex-test");
        sync_from(root, "codex-test", &sessions).unwrap();
        assert!(!permit::is_open(root, "codex-test"));
        write("next", "/land", at + 1);
        sync_from(root, "codex-test", &sessions).unwrap();
        permit::landed(root, "codex-test", None);
        sync_from(root, "codex-test", &sessions).unwrap();
        assert!(!permit::is_open(root, "codex-test"));
        write("old", "/land", at - 1);
        assert!(sync_from(root, "codex-test", &sessions).is_err());
        write("last", "continue", at + 2);
        sync_from(root, "codex-test", &sessions).unwrap();
        assert!(!permit::is_open(root, "codex-test"));
        assert!(!entry.exists());
        message_time
    }
}
