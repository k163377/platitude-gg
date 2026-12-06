//! The pictures and metadata recorded for one board entry.

/// One `add`: the pictures taken for one thing, under the name that says
/// what to look at in them.
pub(crate) struct Run {
    /// What these pictures show, in the board's language
    /// (`board::written_label`). Required: pictures under no name leave
    /// nobody able to say which file was which change.
    pub(crate) label: String,
    /// The verify-ui verb behind them, when there was one.
    pub(crate) verb: String,
    /// A roster letter a-f, or `main` for the primary checkout — the whole
    /// of who a run belongs to. Not the session: a seat outlives its
    /// sessions, and a run stands for the work it was taken for (`sweep`).
    pub(crate) seat: String,
    /// Milliseconds since the epoch; the page formats it (it has a
    /// calendar, xtask is std only).
    pub(crate) at: u128,
    /// Read abreast in one view under one zoom — what a comparison and a
    /// part's states in a row need (`board::record`): one after the other,
    /// the difference is whatever the reader remembers.
    pub(crate) side_by_side: bool,
    /// Pictures of two sides or more, each beside what it is read against
    /// (`board::laid_out`): what puts a problem and its fix in front of the
    /// user (`hook::proposal`). Read off the sides alone, never a word.
    pub(crate) compares: bool,
    pub(crate) shots: Vec<Shot>,
}

/// One picture on the board.
pub(crate) struct Shot {
    /// Board-relative: the page points at the files, so index.html stays
    /// small however many runs pile up behind it.
    pub(crate) file: String,
    /// The file's name where it was taken (app.png, overlay.png).
    pub(crate) from: String,
    /// The side the picture was taken from, as the board names it (base,
    /// 席, 案 A(席に対して) — `crate::side`), and the word a `--part` put
    /// over it after that. Empty for a picture of no side and no word.
    pub(crate) caption: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// A picture that moves, one file a frame, in order: what the page
    /// plays on a clock of its own (`page.rs`). Empty for a picture that
    /// stands still, and for an animation its run file names no frames of,
    /// which plays by itself.
    pub(crate) frames: Vec<Frame>,
}

/// One frame of a picture that moves.
pub(crate) struct Frame {
    /// Board-relative, like [`Shot::file`].
    pub(crate) file: String,
    /// How long it stands.
    pub(crate) ms: u32,
}
