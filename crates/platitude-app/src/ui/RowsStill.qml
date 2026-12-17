import QtQuick

/// Keeps a list's rows where they stand on the screen while the notice bar over it goes from one report's height to
/// another's (`NoticeBar.wear`; user decision — ask before changing: the graph does not move for a report taking
/// another's place, but by what it cannot help). The bar pushes the list's top edge, so the list is scrolled by as
/// much. What scrolling cannot make up — a history that fits the view, one already at its first row under a bar that
/// gets shorter — is the one move the rows make: straight to the new height, whatever the reports do above them.
///
/// The bar coming down from nothing and going back up do move the middle (`RepoPage.centreColumn`). What the list was
/// scrolled by for the bar's sake is given back as it goes up, so the rows end where they stood before the first.
///
/// Declared as a readonly property's value, never as a bare child (`TipAsk`).
QtObject {
    id: still

    /// The list (`GraphList`, with its `clampY`), and the bar over it.
    property Flickable view: null
    property NoticeBar bar: null
    /// The view is not moving on its own — a flick, a glide: a view on the move is left to it.
    property bool resting: true

    /// Following the bar's height, till the frame that draws its last step.
    property bool following: false
    /// How far the list stands scrolled for the bar's sake, and how far it would had it the room: kept apart, so a bar
    /// going back to the height it had takes the rows back to the place they had.
    property real lent: 0
    property real owed: 0

    // Where the bar's travel under way began: its height, `owed` then, the list's place with nothing lent, and how much
    // of the travel is made up for.
    property real fromHeight: 0
    property real fromOwed: 0
    property real ownY: 0
    property real share: 1
    function follow(share) {
        if (still.view === null || !still.resting)
            return
        still.fromHeight = still.bar.height
        still.fromOwed = still.owed
        still.ownY = still.view.contentY - still.lent
        still.share = share
        still.following = true
    }
    function settle() {
        still.owed = still.fromOwed + still.share * (still.bar.height - still.fromHeight)
        const y = still.view.clampY(still.ownY + still.owed)
        still.lent = y - still.ownY
        if (Math.abs(y - still.view.contentY) > 0.5)
            still.view.contentY = y
    }
    onRestingChanged: if (!still.resting) still.following = false

    readonly property Connections barWatch: Connections {
        target: still.bar
        function onTradeBegan() {
            still.follow(1)
        }
        function onOpenChanged() {
            if (still.bar.open) {
                // A view on the move as the last bar went up kept what it was scrolled by: that is its own place now.
                if (!still.following) {
                    still.lent = 0
                    still.owed = 0
                }
                return
            }
            // Another bar takes its place in the same frame (`givesWay`): the rows move by the difference from here on
            // (`BarTravel`), so nothing is left to give back.
            if (still.bar.givesWay || still.bar.height === 0) {
                still.following = false
                still.lent = 0
                still.owed = 0
            } else if (still.owed !== 0) {
                still.follow(still.owed / still.bar.height)
            }
        }
    }
    // The polish that gives the bar a height gives the list its own, whichever first: the place is written at both, the
    // later one with the two in hand, and the rows are laid out for the place they are drawn at (as `PlaceKeep`).
    readonly property Connections heightWatch: Connections {
        target: still.following ? still.view : null
        function onHeightChanged() {
            still.settle()
        }
    }
    readonly property Connections barHeightWatch: Connections {
        target: still.following ? still.bar : null
        function onHeightChanged() {
            still.settle()
        }
    }
    readonly property Connections frameWatch: Connections {
        target: still.following ? still.view.Window.window : null
        function onAfterAnimating() {
            if (still.bar.settled || still.bar.shut)
                still.following = false
        }
    }
}
