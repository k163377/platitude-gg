import QtQuick

// Stands in for the app's `NavSectionModel` (`cargo xtask qmltest` stages it into the `platitude` module), for a part
// that names the type for a section's model it is handed: a section that lists nothing.
QtObject {
    property int total: 0
    property int refsRevision: 0

    function worktreeFacts(path) {
        return undefined
    }
}
