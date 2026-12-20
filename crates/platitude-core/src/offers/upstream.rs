//! Where the upstream of a local branch stands.

use super::TreeStanding;

/// Where the upstream a local branch is configured with stands, which is
/// the colour its name wears on the BRANCH card (デザイン規約 §ref の種別
/// 「名前の色 = 在処」).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UpstreamPlace {
    /// No upstream.
    #[default]
    None,
    /// A remote branch, listed or gone.
    Remote,
    /// A branch here other than the one HEAD is on, listed or gone.
    Local,
    /// The branch HEAD is on.
    Current,
}

impl UpstreamPlace {
    /// The word the menu's record carries it in; empty for [`Self::None`].
    pub fn word(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Remote => "remote",
            Self::Local => "local",
            Self::Current => "current",
        }
    }
}

/// Where `upstream` stands: `here` is whether it is a branch of this
/// repository (`branch.<n>.remote = .`), listed or gone —
/// `session::BranchItem::upstream_here`; a name alone cannot say so.
pub fn upstream_place(upstream: &str, here: bool, tree: &TreeStanding) -> UpstreamPlace {
    if upstream.is_empty() {
        UpstreamPlace::None
    } else if !here {
        UpstreamPlace::Remote
    } else if tree.is_current(upstream) {
        UpstreamPlace::Current
    } else {
        UpstreamPlace::Local
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colour the upstream's name wears: a remote reading, a branch here,
    /// or the one HEAD is on — told by the tree the menu stands on, a gone
    /// one by where it was configured.
    #[test]
    fn an_upstream_stands_where_its_configuration_and_the_tree_say() {
        let main = TreeStanding::on("main");
        assert_eq!(upstream_place("", false, &main), UpstreamPlace::None);
        assert_eq!(
            upstream_place("origin/feat", false, &main),
            UpstreamPlace::Remote
        );
        assert_eq!(upstream_place("main", true, &main), UpstreamPlace::Current);
        assert_eq!(upstream_place("release", true, &main), UpstreamPlace::Local);
        assert_eq!(
            upstream_place("main", true, &TreeStanding::detached()),
            UpstreamPlace::Local,
            "detached, no branch is the one HEAD is on"
        );
        assert_eq!(
            upstream_place("origin/main", true, &main),
            UpstreamPlace::Local,
            "a branch here may be called like a remote one"
        );
    }
}
