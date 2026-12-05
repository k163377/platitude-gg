import QtQuick
import QtTest
import platitude.ui

// The details pane's stash band (`StashActionsBand`): `apply` and `pop` go down while a write out may change what they
// take (`held`, the page's `RepoTab.doorWaits("stash-entry", <the entry's commit>)`), say nothing on hover and take no
// press — so a second `pop` is never out beside the first. Driven by its own input, the page stood in for.
Item {
    id: root
    width: 400
    height: 80

    StashActionsBand {
        id: band
        width: root.width
        // The entry, by its commit.
        stashRef: "3f2a1b0c"
    }
    SignalSpy {
        id: pops
        target: band
        signalName: "popRequested"
    }

    TestCase {
        name: "StashBand"
        when: windowShown

        function init() {
            band.held = false
            pops.clear()
        }

        /// The band's two buttons, `apply` then `pop`.
        function buttons() {
            const out = []
            const walk = item => {
                for (let i = 0; i < item.children.length; i++) {
                    const child = item.children[i]
                    if (child.tip !== undefined && child.hovered !== undefined)
                        out.push(child)
                    walk(child)
                }
            }
            walk(band)
            return out
        }

        function test_both_go_down_while_a_write_out_may_change_what_they_take() {
            const both = buttons()
            compare(both.length, 2)
            for (const button of both)
                verify(button.enabled, "nothing out")
            band.held = true
            for (const button of both) {
                verify(!button.enabled, "a write out")
                compare(button.tip, "", "held, it says nothing on hover")
                verify(button.Accessible.name !== "", "the name held")
            }
            mouseClick(both[1])
            compare(pops.count, 0, "a pop held takes no press")
            band.held = false
            mouseClick(both[1])
            compare(pops.count, 1)
        }
    }
}
