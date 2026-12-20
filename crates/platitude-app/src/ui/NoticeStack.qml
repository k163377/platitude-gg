import QtQuick

// The notices nobody has read yet, one in front on the bar (`NoticeBar`) and the rest behind it. **A notice never takes
// another's place unread, whatever raised it** (user decision — ask before changing): the newest stands in front — it
// answers the press just made — and each `OK` brings the one behind it forward. Two equal ones are two, unless the
// notice says that one of its kind is enough (`folds`): what was turned down with nothing done, and any fetch that
// failed, says no more the second time. What a write did or left behind is told each time, as is a failure nobody can
// name — git may have got part of the way (user decision — ask before changing). A read somebody asked for changed
// nothing, whatever stopped it, and folds too (`RepoPage.tellReadFailure`).
//
// The page dresses the bar off `front` and raises it (`RepoPage.stackNotice`); the rule lives here because it turns on
// the order notices and presses come in (`tests/qml/tst_noticestack.qml` walks them).
QtObject {
    id: stack

    /// The unread ones, oldest first, as `RepoPage.stackNotice` takes them.
    property var unread: []
    /// The one on the bar, or null for none.
    readonly property var front: stack.unread.length > 0 ? stack.unread[stack.unread.length - 1] : null
    /// How many stand behind it.
    readonly property int behind: Math.max(0, stack.unread.length - 1)

    /// Stacks `notice` in front. Answers whether it did: one that says what it is the standing news of (`once`) is not
    /// stacked over itself while it is unread — a repository git cannot read fails every read there is, and they are
    /// one piece of news nobody pressed for.
    ///
    /// One that `folds` takes the place of the unread one that says the same, word for word, wherever it stands: the
    /// press is answered in front as any is, and the older one, which says nothing this one does not, is not left for
    /// the reader to put away as well.
    function add(notice) {
        if (notice.once !== undefined && stack.unread.some(other => other.once === notice.once))
            return false
        stack.unread = stack.unread.filter(other => !stack.folded(other, notice)).concat([notice])
        return true
    }
    function folded(older, notice) {
        return notice.folds === true && older.folds === true && older.label === notice.label
               && older.detail === notice.detail
    }

    /// The one in front was read: it goes, and the one behind it comes forward.
    function read() {
        stack.unread = stack.unread.slice(0, -1)
    }

    /// What `about` was about is over: every notice that names it goes, wherever it stands, and no other. Answers
    /// whether the one in front was among them.
    function over(about) {
        const was = stack.front
        stack.unread = stack.unread.filter(notice => notice.about !== about)
        return was !== null && stack.front !== was
    }
}
