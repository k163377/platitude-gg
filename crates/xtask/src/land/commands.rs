//! The landing verbs as the catalogue declares them (.claude/rules-refs/
//! structure.md §コマンドの正本). Named by the hooks as well, so it reads
//! nothing of the landing (反映前テストの機械化.md §依存木).

use crate::command::{self, Permission, Where};

pub(crate) static LAND: command::Command = command::Command {
    id: "land.branch",
    call: "land <branch>",
    purpose: "rebase, gate and fast-forward main onto a branch — the one sanctioned way",
    run_in: Where::Seat,
    needs: &[
        "the branch checked out in a seat, with nothing uncommitted",
        "this seat at the head of the line of landings",
    ],
    permission: Permission::Permit,
};

/// `cargo xtask land line`: the line and this session's place in it.
pub(crate) static LINE: command::Command = command::Command {
    id: "land.line",
    call: "land line",
    purpose: "the line of landings and this session's place in it",
    run_in: Where::Either,
    needs: &[],
    permission: Permission::Plain,
};

/// `cargo xtask land wait next`: ends when this seat is next or the head.
pub(crate) static WAIT_NEXT: command::Command = command::Command {
    id: "land.wait-next",
    call: "land wait next",
    purpose: "wait, spending nothing, until this seat is next in the line of landings",
    run_in: Where::Either,
    needs: &["the user's /land, which put this seat in the line"],
    permission: Permission::Plain,
};

/// `cargo xtask land wait head`: ends when this seat is the head.
pub(crate) static WAIT_HEAD: command::Command = command::Command {
    id: "land.wait-head",
    call: "land wait head",
    purpose: "wait, spending nothing, until this seat is the head of the line of landings",
    run_in: Where::Either,
    needs: &["the user's /land, which put this seat in the line"],
    permission: Permission::Plain,
};

/// `cargo xtask land leave <why>`: this seat leaves the line.
pub(crate) static LEAVE: command::Command = command::Command {
    id: "land.leave",
    call: "land leave <why>",
    purpose: "leave the line of landings — what stopped this seat is the user's to settle",
    run_in: Where::Either,
    needs: &["a landing this seat found it cannot make without the user"],
    permission: Permission::Plain,
};

/// `cargo xtask land hold`: one background task kept running while this
/// session stands in the line.
pub(crate) static HOLD: command::Command = command::Command {
    id: "land.hold",
    call: "land hold",
    purpose: "keep a background task of this session running while it stands in the line of \
              landings, so the desktop app keeps the turns its notices start",
    run_in: Where::Seat,
    needs: &[
        "the user's /land, which put this seat in the line",
        "a Claude session (CLAUDE_PID)",
    ],
    permission: Permission::Plain,
};

pub(crate) static COMMANDS: &[&command::Command] =
    &[&LAND, &LINE, &WAIT_NEXT, &WAIT_HEAD, &LEAVE, &HOLD];
