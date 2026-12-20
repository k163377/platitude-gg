pragma Singleton

import QtQuick

// Stands in for the app's `AppBackend` under `qmltestrunner` (staged like `GitFacts`), as an application with nothing
// of its own to say: only what is bound by the parts some test stands — the band's badges (`BandStateGroup`: the
// identity asked for is saved, git is new enough) and the window's shape (`WindowShape`: a run turned away, which
// writes no state). Nothing here changes, so a test that wants git too old, a save of the identity that did not land
// whole or the state written has no road to it.
QtObject {
    readonly property bool identityUnsaved: false
    readonly property bool gitUnsupported: false
    readonly property string gitVersion: ""
    readonly property string minimumGit: ""
    readonly property bool alreadyRunning: true
}
