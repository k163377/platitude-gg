//! A line as a test types it.

pub(super) fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(String::from).collect()
}
