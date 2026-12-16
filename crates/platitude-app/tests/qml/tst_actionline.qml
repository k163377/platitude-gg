import QtQuick
import QtTest
import platitude.ui

// A button of one line held shallower than its words and their air (`controlHeight`, a form's row): what it says stands
// as it does in a button as deep as it asks to be, in the middle, not hung from the top of the room left to it.
Item {
    id: root
    width: 600
    height: 200

    component FormButton: ActionButton {
        kind: "folder"
        besideWord: true
        words: "Choose"
        frameColor: Theme.borderDefault
    }

    FormButton {
        id: asked
    }
    FormButton {
        id: held
        x: 200
        implicitHeight: Theme.controlHeight
    }

    TestCase {
        name: "ActionLine"
        when: windowShown

        /// How far the word's baseline stands under the button's middle.
        function drop(button) {
            return button.wordBase(button) - button.height / 2
        }

        function test_a_word_stands_in_the_middle_of_a_button_held_shallow() {
            verify(held.height < asked.height, "held to less than it asks")
            fuzzyCompare(drop(held), drop(asked), 0.5)
        }
    }
}
