//! An entry's apply and pop with untracked files in it: the tracked part by
//! `git stash apply`, the untracked files apart once it has landed — one
//! where a file stands left out and told, the rest written
//! (`session::stash_landing`) — so neither leaves the entry half applied
//! where git's own apply of it would. What the apply writes is read off its
//! merge before anything is written (`session::apply_forecast`); unstaged
//! work on files it writes is staged around it; what git still turns it
//! down over is named off the status.

mod landing;
mod pressing;
mod races;
