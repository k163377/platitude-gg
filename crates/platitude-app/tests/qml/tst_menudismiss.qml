import QtQuick
import QtTest
import platitude.ui

// What a row inside a nested card leans on when it takes the whole menu down: Qt's own `Menu.dismiss()` walks up
// from the menu it was called on and closes every level (`QQuickMenu::dismiss`); a Qt that changed it goes red here
// first (rules-refs/app-ui.md「メニューを閉じるのは自分」). `AppMenu` throughout, so what is measured is the shape the
// app opens.
Item {
    id: root
    width: 600
    height: 400

    AppMenu {
        id: host
        AppMenuItem {
            words: "plain"
        }
        AppMenu {
            id: card
            words: "CARD"
            AppMenuItem {
                words: "in the card"
            }
            AppMenu {
                id: deeper
                words: "DEEPER"
                AppMenuItem {
                    words: "two levels down"
                }
            }
        }
    }

    TestCase {
        name: "MenuDismiss"
        when: windowShown

        function init() {
            host.close()
            tryCompare(host, "visible", false)
        }

        function openHostAndCard() {
            verify(host.offer(), "the host has rows to offer")
            tryCompare(host, "opened", true)
            verify(host.openSub(card), "the card has rows to offer")
            tryCompare(card, "opened", true)
        }

        function test_dismiss_on_a_card_takes_the_host_down_with_it() {
            openHostAndCard()
            card.dismiss()
            tryCompare(card, "visible", false)
            tryCompare(host, "visible", false)
        }

        function test_dismiss_two_levels_down_takes_every_level() {
            openHostAndCard()
            verify(card.openSub(deeper), "the deeper card has rows to offer")
            tryCompare(deeper, "opened", true)
            deeper.dismiss()
            tryCompare(deeper, "visible", false)
            tryCompare(card, "visible", false)
            tryCompare(host, "visible", false)
        }

        function test_dismiss_at_the_top_is_a_plain_close() {
            verify(host.offer())
            tryCompare(host, "opened", true)
            host.dismiss()
            tryCompare(host, "visible", false)
        }

        // The other direction, which the rules also lean on.
        function test_closing_the_host_takes_the_open_card_with_it() {
            openHostAndCard()
            host.close()
            tryCompare(host, "visible", false)
            tryCompare(card, "visible", false)
        }
    }
}
