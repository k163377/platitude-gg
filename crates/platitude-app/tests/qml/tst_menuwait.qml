import QtQuick
import QtTest
import platitude.ui
import platitude.ui.words

// What a menu's rows wait for: the rows that start git grey behind held doors (`AppMenu.heldReason`), and a row waits
// for a write out only where what the write may change meets what the row reads (`MenuLines.under`, core's
// `menu::Why::Running`) — the writes out as the menu opened, and those asked while it is up. A row that only reads what
// is on screen (`CopyPathMenu`'s) stays live. When what the menu stands under moves with the menu up, its `MenuLines`
// stands it again once a turn (`settleStand`) and the opener stands the rows with the menu keeping its shape
// (`holdShape`). A card's title row greys with the rows inside it and still opens the card.
// Which rows a real menu holds is `tst_commitrowmenu.qml`'s; which rows a write's footprint meets is core's
// (`menu::tests::running`).
Item {
    id: root
    width: 320
    height: 240

    /// What the shaped menu's last two rows stand on.
    property bool goesOffered: true
    property bool comesOffered: false
    /// What the shaped menu's first row says.
    property string staysText: "Stays"
    /// Why the carried card's command row is greyed, and whether its reading row is on show.
    property string insideWhy: ""
    property bool readsInside: false

    AppMenu {
        id: menu
        AppMenuItem {
            id: starts
            words: "Discard"
        }
        AppMenuItem {
            id: reads
            words: "Copy path"
            startsCommand: false
        }
    }

    AppMenu {
        id: shaped
        AppMenuItem {
            id: stays
            words: root.staysText
        }
        AppMenuItem {
            id: goes
            words: "Goes"
            offered: root.goesOffered
        }
        AppMenuItem {
            id: comes
            words: "Comes"
            offered: root.comesOffered
        }
    }

    AppMenu {
        id: carrying
        AppMenuItem {
            id: carried
            words: "Pull"
        }
        AppMenu {
            id: card
            words: "BRANCH"
            AppMenuItem {
                id: inside
                words: "Set upstream…"
                blockedReason: root.insideWhy
            }
            AppMenuItem {
                words: "Copy name"
                startsCommand: false
                offered: root.readsInside
            }
        }
    }

    /// What a remote's menu reads off its tab, and the writes out of it as `RepoTab` keeps them, each `{ id, words }`,
    /// its footprint's words — and each menu's stand over them as `ops::MenuStands` keeps it (`standMenu` /
    /// `menuUnder` / `menuMoved`): every write out, those out as it stood read apart by id.
    readonly property QtObject remoteTab: QtObject {
        id: remoteTab
        property string state: "open"
        property string markedOrigin: "origin"
        property var remoteNames: ["origin", "fork"]
        property var out: []
        property int asks: 0
        property int writesOutRevision: 0
        property var stands: []
        /// The words of the writes out `over` may change together: those of these ids still out, or every write out
        /// for null (`ops::Over`).
        function words(over) {
            const words = []
            for (const write of remoteTab.out) {
                if (over !== null && over.indexOf(write.id) < 0)
                    continue
                for (const word of write.words) {
                    if (words.indexOf(word) < 0)
                        words.push(word)
                }
            }
            return words
        }
        function standMenu(stand) {
            const fresh = { "held": remoteTab.out.map(write => write.id), "open": "", "all": "" }
            if (stand > 0) {
                remoteTab.stands[stand - 1] = fresh
                return stand
            }
            remoteTab.stands.push(fresh)
            return remoteTab.stands.length
        }
        function menuUnder(stand) {
            const all = remoteTab.words(null)
            const held = remoteTab.stands[stand - 1]
            if (held !== undefined) {
                held.open = remoteTab.words(held.held).join(" ")
                held.all = all.join(" ")
            }
            return all
        }
        function menuMoved(stand) {
            const held = remoteTab.stands[stand - 1]
            if (held === undefined)
                return { "open": false, "all": false }
            const open = remoteTab.words(held.held).join(" ") !== held.open
            return { "open": open, "all": open || remoteTab.words(null).join(" ") !== held.all }
        }
        /// A write asked, its footprint `words`; answers its id.
        function ask(words) {
            remoteTab.asks++
            remoteTab.out = remoteTab.out.concat([{ "id": remoteTab.asks, "words": words }])
            remoteTab.writesOutRevision++
            return remoteTab.asks
        }
        function settle(id) {
            remoteTab.out = remoteTab.out.filter(write => write.id !== id)
            remoteTab.writesOutRevision++
        }
    }

    /// No remote here is GitHub's: the menu's GITHUB card stays out (`GitHubLinks.ofRemote`).
    readonly property QtObject noLinks: QtObject {
        id: noLinks
        function ofRemote(name) {
            return []
        }
    }

    /// The graph's rules are no part of these cases (`NavSectionModel.graphEyeOf`): nothing is hidden.
    readonly property QtObject noRules: QtObject {
        id: noRules
        function graphEyeOf(name, folder) {
            return "shown"
        }
        function toggleGraph(name, folder) {
        }
    }

    RemoteRowMenu {
        id: remoteMenu
        repoTab: remoteTab
        githubLinks: noLinks
        remotesModel: noRules
    }

    /// How often the remote's menu stood again, and as what (`MenuLines.standAgain`).
    SignalSpy {
        id: stood
        target: remoteMenu.lines
        signalName: "standAgain"
    }
    /// Each follow the remote's menu asked for a turn later, as it comes (`MenuLines.followLater`).
    SignalSpy {
        id: followCame
        target: remoteMenu.lines.followLater
        signalName: "triggered"
    }
    /// Each stand-again the remote's menu asked for a turn later, as it comes (`MenuLines.restandLater`).
    SignalSpy {
        id: restandCame
        target: remoteMenu.lines.restandLater
        signalName: "triggered"
    }
    /// A row's tip ask moving (`TipAsk.asked`).
    SignalSpy {
        id: askedMoved
        signalName: "askedChanged"
    }

    TestCase {
        name: "MenuWait"
        when: windowShown

        function cleanup() {
            menu.dismiss()
            menu.heldReason = ""
            shaped.dismiss()
            shaped.releaseShape()
            root.goesOffered = true
            root.comesOffered = false
            root.staysText = "Stays"
            remoteMenu.menu.dismiss()
            remoteMenu.treeAtAsk = null
            remoteTab.out = []
            stood.clear()
            followCame.clear()
            restandCame.clear()
            remoteTab.markedOrigin = "origin"
            remoteTab.remoteNames = ["origin", "fork"]
            card.dismiss()
            carrying.dismiss()
            root.insideWhy = ""
            root.readsInside = false
        }

        /// The title row `sub` hangs off in the carrying menu.
        function titleOf(sub) {
            for (let i = 0; i < carrying.count; i++) {
                const row = carrying.itemAt(i)
                if (row && row.subMenu === sub)
                    return row
            }
            return undefined
        }

        /// A card whose every row is greyed greys the title row it hangs off, which still opens it: the rows inside say
        /// why (`AppMenuItem.cardOut`). One row in it that can be pressed keeps the title live.
        function test_a_card_title_greys_with_every_row_inside_and_still_opens() {
            root.insideWhy = "No commits yet"
            verify(carrying.offer())
            const title = titleOf(card)
            verify(title.greyed, "the title greys with the row inside")
            verify(!title.blocked, "with no reason of its own")
            verify(carrying.openSub(card), "and the card still opens")
            compare(inside.blockedWhy, "No commits yet", "where the row says why")
            root.readsInside = true
            verify(!title.greyed, "a row in it that can be pressed keeps the title live")
            root.readsInside = false
            root.insideWhy = ""
            verify(!title.greyed, "and so does the greyed row coming back")
        }

        function test_a_row_that_only_reads_is_never_held() {
            menu.heldReason = Words.otherCommandRunning
            verify(menu.offer())
            verify(starts.blocked, "a row that starts git waits behind the held doors")
            verify(!reads.blocked, "one that reads the screen does not")
        }

        /// The mark row of the remote's menu, and the row that holds its URL.
        function markRow() {
            return remoteMenu.menu.itemAt(1)
        }
        function urlRow() {
            return remoteMenu.menu.itemAt(0)
        }

        /// A write out as the menu opens holds back the rows that rely on what it may change, each saying so; its
        /// settle stands the menu again once, as a wait (`MenuLines.settleStand`).
        function test_a_write_that_meets_the_rows_holds_them_until_it_settles() {
            const id = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            compare(markRow().why, "running", "the mark waits for the remotes' write")
            compare(markRow().blockedReason, Words.otherCommandRunning, "saying so")
            compare(urlRow().why, "running")
            remoteTab.settle(id)
            tryCompare(stood, "count", 1)
            compare(stood.signalArguments[0][0], "wait", "as a wait: a row waited since the menu opened")
            compare(markRow().why, "")
            compare(urlRow().why, "")
        }

        /// A write out that may change nothing the rows read holds none back, and its settle stands the menu again as
        /// a follow — no row waited (core's `menu::decide`).
        function test_a_write_that_meets_nothing_the_rows_read_holds_none() {
            const id = remoteTab.ask(["tag:v1", "far-tags:origin:v1"])
            verify(remoteMenu.offerOn("fork"))
            compare(markRow().why, "", "a tag's delete leaves the remote's rows be")
            compare(urlRow().why, "")
            remoteTab.settle(id)
            tryCompare(stood, "count", 1)
            compare(stood.signalArguments[0][0], "follow", "nothing waited")
            compare(markRow().why, "")
        }

        /// A write asked with the menu up — a row pressed in it — holds back the rows it meets from then on, so a
        /// sibling does not act on what it changes; its settle follows, keeping git's answers
        /// (`RefBranchMenu.standOn`).
        function test_a_write_asked_under_the_open_menu_holds_the_rows_it_meets() {
            verify(remoteMenu.offerOn("fork"))
            compare(markRow().why, "")
            const id = remoteTab.ask(["remotes"])
            tryCompare(stood, "count", 1)
            compare(stood.signalArguments[0][0], "follow")
            compare(markRow().why, "running", "the siblings wait for it")
            remoteTab.settle(id)
            tryCompare(stood, "count", 2)
            compare(stood.signalArguments[1][0], "follow", "and its settle is the answer arriving")
            compare(markRow().why, "")
        }

        /// Two writes out as the menu opens, both meeting the rows: the first settling leaves what the menu stands
        /// under as it was, so it stands nothing and the rows keep waiting for the second; its settle lets them go, as
        /// a wait.
        function test_the_first_of_two_writes_settling_leaves_the_rows_waiting_for_the_second() {
            const first = remoteTab.ask(["remotes"])
            const second = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            compare(markRow().why, "running")
            restandCame.clear()
            remoteTab.settle(first)
            tryCompare(restandCame, "count", 1)
            compare(stood.count, 0, "what the menu stands under did not move")
            compare(markRow().why, "running", "the second is still out")
            remoteTab.settle(second)
            tryCompare(stood, "count", 1)
            compare(stood.signalArguments[0][0], "wait")
            compare(markRow().why, "")
        }

        /// A write out as the menu opened settling, with one asked since still out: it stands the menu as a wait, and
        /// the rows wait on for the later one, which the menu stands under too.
        function test_a_write_asked_since_holds_the_rows_past_the_settle_of_the_one_out_at_opening() {
            const opening = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            const since = remoteTab.ask(["remotes", "tool"])
            tryCompare(stood, "count", 1)
            compare(stood.signalArguments[0][0], "follow", "asked with the menu up")
            remoteTab.settle(opening)
            tryCompare(stood, "count", 2)
            compare(stood.signalArguments[1][0], "wait", "a row waited for it since the menu opened")
            compare(markRow().why, "running", "the one asked since is still out")
            remoteTab.settle(since)
            tryCompare(stood, "count", 3)
            compare(markRow().why, "")
        }

        /// The tree write that was out ending in the turn another write settles stands the menu once.
        function test_a_tree_write_end_and_a_settle_in_one_turn_stand_once() {
            const id = remoteTab.ask(["tree", "head"])
            remoteMenu.treeAtAsk = ({})
            verify(remoteMenu.offerOn("fork"))
            compare(markRow().why, "", "the remote's rows read no tree")
            remoteTab.settle(id)
            remoteMenu.treeAtAsk = null
            tryCompare(stood, "count", 1)
            compare(restandCame.count, 1, "once: both asked the one stand")
            compare(stood.signalArguments[0][0], "follow")
        }

        /// A settle landing in the turn of what it moved stands the menu once: that stand reads what moved, so the
        /// follow the move asked for a turn later finds nothing left (`MenuLines.followDue`).
        function test_a_settle_in_the_turn_of_its_move_stands_once() {
            const id = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            stood.clear()
            followCame.clear()
            remoteTab.markedOrigin = "fork"
            remoteTab.settle(id)
            tryCompare(stood, "count", 1)
            compare(stood.signalArguments[0][0], "wait")
            tryCompare(followCame, "count", 1)
            compare(stood.count, 1, "the follow came and stood nothing")
        }

        /// The hovered row's tip is asked straight through a stand that ends its wait: its reason goes from waiting to
        /// its own in one stand, never through none, so the tip's rest does not start over (`TipAsk.asked`,
        /// `HoverSeat`).
        function test_a_stand_that_ends_a_wait_keeps_the_hovered_rows_tip_asked() {
            const id = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            const mark = markRow()
            mark.tipForced = true
            verify(mark.tip.asked, "the waiting row says why")
            askedMoved.target = mark.tip
            askedMoved.clear()
            remoteTab.markedOrigin = "fork"
            remoteTab.settle(id)
            tryCompare(stood, "count", 1)
            compare(mark.why, "already-origin", "stood on its own reason")
            verify(mark.tip.asked)
            compare(askedMoved.count, 0, "asked all the way through")
            mark.tipForced = false
        }

        /// The rows on show as the shape is held stay, a row that stopped applying greyed where it is; a row that
        /// started applying waits for the menu to be raised again (デザイン規約 §メニュー).
        function test_a_held_shape_keeps_its_rows_and_lets_no_other_in() {
            verify(shaped.offer())
            compare(shaped.offeredRows, 2)
            shaped.holdShape()
            root.goesOffered = false
            root.comesOffered = true
            verify(goes.present, "a row that stopped applying stays where it was")
            verify(goes.withdrawn)
            compare(goes.blockedWhy, goes.withdrawnWhy, "greyed, saying the menu has to be raised again")
            verify(!comes.present, "no row comes in under the hand")
            compare(shaped.offeredRows, 2)
            verify(!stays.blocked, "and the rest stay live")

            shaped.holdShape()
            verify(!comes.present, "holding a held shape again changes nothing")

            root.goesOffered = true
            verify(!goes.withdrawn, "a row that applies again is live again")

            shaped.dismiss()
            shaped.releaseShape()
            root.goesOffered = false
            verify(shaped.offer())
            verify(!goes.present, "raised again, the menu shows what applies then")
            verify(comes.present)
        }

        /// What the rows say is not held with the shape: a card whose row now says more settles as wide as one raised
        /// on those words, and back again as they shrink (デザイン規約 §メニュー「凍らせるのは行の出入りとチップ列の幅だけ」).
        function test_a_held_shape_lets_the_width_follow_the_words() {
            verify(shaped.offer())
            const opened = shaped.width
            shaped.holdShape()
            root.staysText = "Stays, and says a great deal more than it did as the menu opened"
            verify(shaped.width > opened, "the card widens to the words")
            const grown = shaped.width
            shaped.dismiss()
            tryVerify(() => !shaped.visible)
            shaped.releaseShape()
            verify(shaped.offer())
            compare(shaped.width, grown, "as wide as a menu raised on those words")
            shaped.holdShape()
            root.staysText = "Stays"
            compare(shaped.width, opened, "and narrow again with them")
        }

        /// A remote's menu raised with nothing running follows what its rows read as it moves outside: the mark row
        /// made moot greys where it is, saying the mark is there; a remote taken away takes the menu down.
        function test_a_remote_menu_follows_what_moves_outside() {
            verify(remoteMenu.offerOn("fork"))
            const mark = remoteMenu.menu.itemAt(1)
            verify(!mark.greyed)
            remoteTab.markedOrigin = "fork"
            tryVerify(() => mark.greyed, undefined, "the mark it no longer needs greys where it is")
            compare(mark.blockedReason, Words.menuWhy("already-origin"), "saying the mark is there")
            compare(remoteMenu.menu.offeredRows, 4, "and the menu keeps its rows")
            remoteTab.remoteNames = ["origin"]
            tryVerify(() => !remoteMenu.menu.visible, undefined, "a remote gone leaves the menu nothing to act on")
        }

        /// While a command the menus wait for is out (`treeAtAsk` set), a remote's menu up follows nothing it reads:
        /// the rows keep what they stood on, and the command's end stands them on what it left.
        function test_a_remote_menu_follows_nothing_while_a_command_is_out() {
            verify(remoteMenu.offerOn("fork"))
            const mark = remoteMenu.menu.itemAt(1)
            remoteMenu.treeAtAsk = ({})
            remoteTab.markedOrigin = "fork"
            remoteMenu.lines.settleStand()
            verify(!mark.greyed, "nothing followed while the command is out")
            remoteMenu.treeAtAsk = null
            tryVerify(() => mark.greyed, undefined, "its end stands the rows on what it left")
            compare(mark.blockedReason, Words.menuWhy("already-origin"))
        }

        /// A remote's menu stands again the same way: the mark row a write made moot greys where it is; a remote the
        /// write took away takes the menu down.
        function test_a_remote_menu_stands_again_keeping_its_shape() {
            let id = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            compare(remoteMenu.menu.offeredRows, 4)
            const mark = markRow()
            remoteTab.markedOrigin = "fork"
            verify(mark.present, "held still while it waits")
            remoteTab.settle(id)
            tryVerify(() => mark.why === "already-origin", undefined, "the mark it no longer needs greys where it is")
            compare(remoteMenu.menu.offeredRows, 4, "stood again with its rows")
            compare(mark.blockedReason, Words.menuWhy("already-origin"))

            remoteMenu.menu.dismiss()
            tryVerify(() => !remoteMenu.menu.visible)
            remoteTab.markedOrigin = "origin"
            id = remoteTab.ask(["remotes"])
            verify(remoteMenu.offerOn("fork"))
            remoteTab.remoteNames = ["origin"]
            remoteTab.settle(id)
            tryVerify(() => !remoteMenu.menu.visible, undefined, "a remote gone leaves the menu nothing to act on")
        }
    }
}
