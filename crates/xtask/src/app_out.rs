//! What the app said, read off a pipe of its own.
//!
//! **Read as bytes and decode each line lossily, to the stream's end —
//! never `BufRead::lines()`.** Qt writes stderr in the ANSI codepage
//! (CP932 on a Japanese Windows), so a non-ASCII line is not UTF-8. A
//! strict reader stops at it, the pipe's read end closes while the app
//! still runs, and the app dies on its next write with `0xC0000409` —
//! before the lines that carry the run's verdict. Linux writes UTF-8 and
//! never trips.

use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// The app's output, one line at a time, however it spelled them.
pub(crate) struct Lines<R: Read> {
    reader: BufReader<R>,
}

/// Whole lines of `reader`, lossily decoded, to the end of the stream.
pub(crate) fn lines<R: Read>(reader: R) -> Lines<R> {
    Lines {
        reader: BufReader::new(reader),
    }
}

impl<R: Read> Iterator for Lines<R> {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        let mut raw = Vec::new();
        // A read error ends the stream like end-of-file: the verdict is
        // decided on what did arrive.
        match self.reader.read_until(b'\n', &mut raw) {
            Ok(0) | Err(_) => return None,
            Ok(_) => {}
        }
        while matches!(raw.last(), Some(b'\n' | b'\r')) {
            raw.pop();
        }
        Some(String::from_utf8_lossy(&raw).into_owned())
    }
}

/// What one of the app's streams said, and when each line arrived. The
/// default is a stream the run never had: a child spawned without the
/// pipe, or a reader that could not be joined.
#[derive(Default)]
pub(crate) struct Said {
    pub(crate) lines: Vec<String>,
    /// How far into the read each line arrived, index for index with
    /// [`Self::lines`]. A run at a ceiling is judged by these: the silence
    /// up to a named line tells a process going round from one that
    /// stopped (`verify::wedge`).
    pub(crate) at: Vec<std::time::Duration>,
}

impl Said {
    /// When the stream last carried anything; `None` if it never did.
    pub(crate) fn last(&self) -> Option<std::time::Duration> {
        self.at.last().copied()
    }

    fn push(&mut self, line: String, at: std::time::Duration) {
        self.lines.push(line);
        self.at.push(at);
    }

    /// What `so_far` holds now, taken out of it: a reader still going adds
    /// its later lines to what is left behind.
    pub(crate) fn taken(so_far: &SaidSoFar) -> Said {
        std::mem::take(&mut *so_far.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// What `read` makes of the first line of `so_far` it makes anything of.
    pub(crate) fn first_in<T>(so_far: &SaidSoFar, read: fn(&str) -> Option<T>) -> Option<T> {
        let said = so_far.lock().unwrap_or_else(PoisonError::into_inner);
        said.lines.iter().find_map(|line| read(line))
    }

    /// When the stream `so_far` is read off last carried anything.
    pub(crate) fn last_in(so_far: &SaidSoFar) -> Option<std::time::Duration> {
        so_far.lock().unwrap_or_else(PoisonError::into_inner).last()
    }
}

/// What a stream has said so far, shared with the reader that adds each
/// line to it as it reads it ([`hand_over`]).
pub(crate) type SaidSoFar = Arc<Mutex<Said>>;

/// Reads `reader` to its end, handing each line to `keep` with how far into
/// the read it arrived, and raising `mark` once a line `when` recognises is
/// kept. The clock of [`Said::at`] starts here, with the reader.
fn read_marking<R: Read>(
    reader: R,
    mark: &AtomicBool,
    when: fn(&str) -> bool,
    mut keep: impl FnMut(String, std::time::Duration),
) {
    // waits(measured): the stream's own clock, which the time of every line is
    // read off (`Said::at`) — worded into a verdict only
    let started = std::time::Instant::now();
    for line in lines(reader) {
        let marked = when(&line);
        keep(line, started.elapsed());
        if marked {
            mark.store(true, Ordering::SeqCst);
        }
    }
}

/// Drains a pipe on its own thread, so a chatty child never blocks on a
/// full pipe while the parent waits for it to exit, and raises `mark` the
/// moment a line `when` recognises arrives, so the parent's wait can end
/// on that line: a verdict already decided (`verify::child::decides`) or the
/// word it waits for (`shipped`: the window loaded).
pub(crate) fn collect_marking<R: Read + Send + 'static>(
    reader: R,
    mark: Arc<AtomicBool>,
    when: fn(&str) -> bool,
) -> std::thread::JoinHandle<Said> {
    std::thread::spawn(move || {
        let mut said = Said::default();
        read_marking(reader, &mark, when, |line, at| said.push(line, at));
        said
    })
}

/// Drains a pipe on its own thread as [`collect_marking`] does, putting
/// each line into `said` the moment it is read, and calls `at_end` once
/// the stream has ended. Whoever stops waiting for that end keeps every
/// line read before it: a stream another process holds open never ends,
/// and its reader is left behind with nothing unhanded.
pub(crate) fn hand_over<R: Read + Send + 'static>(
    reader: R,
    mark: Arc<AtomicBool>,
    when: fn(&str) -> bool,
    said: SaidSoFar,
    at_end: impl FnOnce() + Send + 'static,
) {
    std::thread::spawn(move || {
        read_marking(reader, &mark, when, |line, at| {
            said.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line, at);
        });
        at_end();
    });
}

#[cfg(test)]
mod tests {
    /// A ceiling reads the silence up to one named line off the pair
    /// (`verify::wedge`): a stream that timed only some lines would answer
    /// for the wrong one.
    #[test]
    fn every_line_is_timed_at_its_own_index() {
        let said = super::collect_marking(
            std::io::Cursor::new(b"one\ntwo\nthree".to_vec()),
            std::sync::Arc::default(),
            |_| false,
        )
        .join()
        .expect("the reader to finish");

        assert_eq!(said.lines.len(), 3, "{:?}", said.lines);
        assert_eq!(said.at.len(), said.lines.len());
        assert_eq!(said.last(), said.at.last().copied());
    }

    /// `qml: here…` as Qt writes it on a CP932 Windows, then the report
    /// the run is judged on: the line a strict reader stopped at, and the
    /// one it never reached.
    #[test]
    fn a_line_that_is_not_utf8_does_not_end_the_stream() {
        let mut bytes = b"first\nqml: here\x81\x63\n".to_vec();
        bytes.extend_from_slice(b"screenshot saved=true\n");

        let read: Vec<String> = super::lines(std::io::Cursor::new(bytes)).collect();

        assert_eq!(read.len(), 3, "{read:?}");
        assert_eq!(read[0], "first");
        // The CP932 bytes are past undoing; the ASCII around them is not.
        assert!(read[1].starts_with("qml: here"), "{read:?}");
        assert_eq!(read[2], "screenshot saved=true");
    }

    #[test]
    fn a_watched_line_raises_its_mark_and_the_rest_still_arrives() {
        let mark = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let said = super::collect_marking(
            std::io::Cursor::new(b"one\nthe needle\ntwo".to_vec()),
            std::sync::Arc::clone(&mark),
            |line| line.contains("needle"),
        )
        .join()
        .expect("the reader to finish");

        assert!(mark.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(said.lines.len(), 3, "{:?}", said.lines);
    }

    #[test]
    fn a_stream_with_nothing_to_watch_for_raises_nothing() {
        let mark = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        super::collect_marking(
            std::io::Cursor::new(b"one\ntwo\n".to_vec()),
            std::sync::Arc::clone(&mark),
            |line| line.contains("needle"),
        )
        .join()
        .expect("the reader to finish");

        assert!(!mark.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[test]
    fn the_last_line_arrives_without_a_newline_after_it() {
        let read: Vec<String> =
            super::lines(std::io::Cursor::new(b"one\r\ntwo".to_vec())).collect();
        assert_eq!(read, vec!["one".to_string(), "two".to_string()]);
    }
}
