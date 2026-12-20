//! What of a QML test run crosses the container's mount. Named by the run
//! and by `linux`'s mounts, so it reads nothing of either
//! (反映前テストの機械化.md §依存木).

/// The Linux side's failed runs, bind-mounted to the host at the same
/// relative path (`linux::mounts::qmltest_mount`) so their evidence is
/// read where the failure names it. The staging itself stays in the
/// container's own `target`: a copy of `ui/` written across the mount would
/// stretch every run.
pub(crate) const LINUX_EVIDENCE: &str = "target/qmltest/linux";
