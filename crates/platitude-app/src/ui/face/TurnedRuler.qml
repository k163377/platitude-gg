pragma Singleton

import QtQuick

// What a line holding letters written right to left is laid out on to be asked where its characters stand
// (`Bidi.turnedLine`, `Bidi.hiddenEnd`): a field, which answers a place. A singleton of its own, so it is made by the
// first such line asked about and by nothing else: an item made while a binding is worked out (`WordFace`'s first
// reader is one) loops that binding.
TextInput {
    visible: false
    readOnly: true
    autoScroll: false
}
