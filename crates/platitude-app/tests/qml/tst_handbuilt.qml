import QtQuick
import QtTest
import platitude.ui
import platitude.ui.nav
import platitude.ui.words

// A part built by hand that takes a press (`Rectangle` + `MouseArea`) says to a screen reader what Qt's own buttons say
// unasked (.claude/rules-refs/app-ui.md「手で組んだ押せる物は役割・名前・押下を自分で言う」): that it is a button or a
// tab, its name in every state — off, folded to its mark, with no tip — and, where one press runs it, that press from
// the reader too. The band's folded mark and its identity badges are `tst_bandgroup`'s. The settings' categories
// (`SettingsDialog`) read the app's own types, which do not stand here.
Item {
    id: root
    width: 900
    height: 700

    /// What the presses below were answered by, in order.
    property var answered: []
    function answer(said) {
        root.answered = root.answered.concat([said])
    }
    /// The first item under `item` the test holds true of, or null.
    function find(item, holds) {
        for (const child of item.children) {
            if (holds(child))
                return child
            const found = root.find(child, holds)
            if (found !== null)
                return found
        }
        return null
    }

    readonly property QtObject page: QtObject {
        id: page
        property var pageCommands: null
        property bool commandsWrong: false
        property bool commandsOpen: false
        property bool commandsLit: false
        property bool recoverOpen: false
        function toggleCommands() {
            root.answer("commands")
        }
        function toggleRecover() {
            root.answer("discards")
        }
    }

    Column {
        id: parts
        WindowButton {
            id: closeButton
            height: 30
            kind: "close"
            Accessible.name: "Close"
            onTriggered: root.answer("close")
        }
        CommandsToggle {
            id: commandsSeat
            curPage: page
        }
        RecoverToggle {
            id: discardsSeat
            curPage: page
        }
        AvatarButton {
            id: face
            face: "7"
            email: "ada@example.com"
            onClicked: root.answer("avatar")
        }
        AvatarButton {
            id: nobodysFace
            face: "7"
        }
        DiffStageMark {
            id: lineMark
            shown: true
            staged: false
            offWhy: ""
            onPressed: root.answer("line")
        }
        RefChip {
            id: chip
            records: [{ "kind": "branch", "name": "topic", "isHead": false, "hasRemote": false, "hasPr": false,
                        "here": true, "held": false, "locked": false, "home": false, "remote": "", "key": "" }]
            mate: ({ "mark": "remote", "markTint": Theme.textSecondary, "text": "origin/topic",
                     "tone": Theme.textSecondary, "ahead": 0, "behind": 0, "to": { "key": "remote:origin/topic" } })
            onMateFollowed: to => root.answer(to.key)
        }
        OpExitRow {
            id: skipRow
            width: 340
            code: "--skip"
            text: "Leave this commit out"
            note: "2 left"
            onPicked: root.answer("skip")
        }
        NavHeader {
            id: tagsBand
            width: 260
            height: Theme.rowHeight
            kind: "tag"
            count: 3
            onToggled: root.answer("tags")
        }
        GraphTailFooter {
            id: tail
            width: 500
            graphModel: QtObject {
                property var tailGeometry: []
                property bool truncated: true
                property int walkedTotal: 100
                property int windowStep: 50
                property bool growing: false
                property bool provisionalOn: false
                property bool tailMatched: true
                signal statsChanged()
                function growWindow() {
                    root.answer("more")
                }
            }
            labelWidth: 20
            graphColWidth: 60
            graphXOffset: 0
            graphFullWidth: 60
            findOn: false
        }
    }

    component Section: QtObject {
        property int total: 3
        property int holds: total
        property string graphEye: "shown"
    }
    readonly property Section branches: Section {}
    readonly property Section remotes: Section { total: 0 }
    readonly property Section worktrees: Section {}
    readonly property Section stashes: Section {}
    readonly property Section tags: Section {}
    NavRail {
        id: rail
        x: 560
        height: rail.wholeHeight
        sectionModels: ({ "branch": root.branches, "remote": root.remotes, "worktree": root.worktrees,
                          "stash": root.stashes, "tag": root.tags })
        onPeekToggled: kind => root.answer("peek " + kind)
        onAddRemoteRequested: root.answer("add")
    }

    readonly property TabMetrics tabMetrics: TabMetrics {
        id: tabMetrics
    }
    readonly property QtObject tabsModel: QtObject {
        id: tabsModel
    }
    component Tab: TabItemDelegate {
        y: 500
        bandColor: Theme.bgBase
        stripHeight: 40
        titleCap: 400
        titleMinW: 30
        titleEaseW: 72
        fadeW: 30
    }
    Tab {
        id: tab
        tabsModel: tabsModel
        metrics: tabMetrics
        onTabPressed: button => root.answer("tab " + button)
        index: 0
        tab_id: 1
        title: "platitude-gg"
        worktree_path: "/home/someone/src/platitude-gg"
        worktree_name: ""
        current: false
    }
    Tab {
        id: frontTab
        x: 300
        tabsModel: tabsModel
        metrics: tabMetrics
        index: 1
        tab_id: 2
        title: "platitude-gg"
        worktree_path: "/home/someone/src/trees/topic"
        worktree_name: "topic"
        current: true
    }
    TabPin {
        id: pin
        y: 560
        tabsModel: tabsModel
        metrics: tabMetrics
        frontTab: frontTab
        titleCap: 400
        titleMinW: 30
        titleEaseW: 72
        fadeW: 30
        runX: 0
        runWidth: 200
        runOffset: 0
        stripHeight: 40
        onActivated: root.answer("seat")
    }

    RebasePlanRow {
        id: planRow
        y: 620
        index: 0
        oid_hex: "abc"
        author: "Ada Lovelace"
        author_email: "ada@example.com"
        avatar: 0
        avatar_url: ""
        shown: "abc"
        action: "squash"
        subject: "Translate the welcome page"
        msg_subject: "Translate the welcome page"
        msg_body: ""
    }

    AskBar {
        id: question
        x: 620
        y: 200
        width: 260
        label: "Push topic?"
        accept: "Push"
        open: true
        onConfirmed: root.answer("push")
    }
    NoticeFace {
        id: report
        x: 620
        y: 300
        width: 260
        label: "Nothing was pushed"
        onRead: root.answer("read")
    }
    HashPlate {
        id: plate
        x: 620
        y: 400
        sha8: "164db4f7"
        fullSha: "164db4f7aaaabbbbccccddddeeeeffff00001111"
        parents: ["974a87e8aaaabbbbccccddddeeeeffff00002222", "1b2c3d4eaaaabbbbccccddddeeeeffff00003333"]
        onParentClicked: oidHex => root.answer(oidHex)
    }

    CommitHoverCard {
        id: card
        x: 620
        y: 10
        textWidth: 200
        subject: "Translate the welcome page"
        body: "One\nTwo\nThree\nFour"
        bodyRows: 1
        author: "Ada Lovelace"
        authorTime: 1790751420
        onMessageAsked: root.answer("message")
    }

    TestCase {
        name: "HandBuilt"
        when: windowShown

        function init() {
            root.answered = []
        }
        function cleanup() {
            page.commandsOpen = false
            page.commandsWrong = false
            page.recoverOpen = false
            for (const seat of [commandsSeat, discardsSeat])
                seat.captioned = false
            face.faceUrl = ""
            lineMark.staged = false
            lineMark.offWhy = ""
            root.remotes.total = 0
            root.stashes.total = 3
            rail.addHeld = false
            rail.enabled = true
            parts.enabled = true
            skipRow.enabled = true
            skipRow.holdPresses = 0
            tagsBand.expanded = true
            tagsBand.count = 3
            tagsBand.foldable = true
            question.answerable = true
            question.hold = false
            report.answers = true
            card.close()
        }

        /// `item`'s role and its name.
        function says(item, name, role = Accessible.Button) {
            compare(item.Accessible.role, role, name)
            compare(item.Accessible.name, name)
        }
        /// A screen reader's press on `item`, and what answered it.
        function pressed(item) {
            root.answered = []
            item.Accessible.pressAction()
            return root.answered
        }
        /// Its turn of `item`'s fold, and what answered that.
        function toggled(item) {
            root.answered = []
            item.Accessible.toggleAction()
            return root.answered
        }

        function test_a_window_button_is_a_button() {
            says(closeButton, "Close")
            compare(pressed(closeButton), ["close"])
        }

        function test_the_seats_at_the_menus_foot_keep_their_names_folded_or_not() {
            for (const captioned of [false, true]) {
                commandsSeat.captioned = captioned
                discardsSeat.captioned = captioned
                says(commandsSeat, Words.commandsTitle)
                says(discardsSeat, Words.discardsTitle)
            }
            compare(pressed(commandsSeat), ["commands"])
            compare(pressed(discardsSeat), ["discards"])
        }

        /// What the press does now, which the mark alone says by its colour.
        function test_the_seats_at_the_menus_foot_say_what_a_press_does_now() {
            const shut = [commandsSeat.Accessible.description, discardsSeat.Accessible.description]
            verify(shut.every(said => said !== ""))
            page.commandsWrong = true
            verify(commandsSeat.Accessible.description !== shut[0], "the last command failed")
            page.commandsOpen = true
            page.recoverOpen = true
            verify(commandsSeat.Accessible.description !== shut[0], "open, a press hides it")
            verify(discardsSeat.Accessible.description !== shut[1])
        }

        function test_a_face_with_an_author_is_a_button_and_one_without_is_a_picture() {
            says(face, "Choose avatar for ada@example.com")
            face.faceUrl = "qrc:/nowhere.png"
            says(face, "Change the avatar for ada@example.com")
            compare(face.badgeTip.words, face.Accessible.name)
            verify(!face.Accessible.ignored)
            compare(pressed(face), ["avatar"])
            verify(nobodysFace.Accessible.ignored, "nobody to choose a picture for")
        }

        function test_a_lines_mark_keeps_its_name_while_it_takes_no_press() {
            says(lineMark, "Stage this line")
            compare(lineMark.stageTip.words, "Stage this line")
            compare(pressed(lineMark), ["line"])
            lineMark.staged = true
            says(lineMark, "Unstage this line")
            lineMark.offWhy = "held"
            compare(lineMark.stageTip.words, "held", "off, the tip says why")
            says(lineMark, "Unstage this line")
            compare(pressed(lineMark), [], "off, it answers no press")
        }

        function test_the_line_under_a_chips_name_is_a_button_to_that_ref() {
            const seat = root.find(chip, item => item instanceof MouseArea)
            verify(seat !== null)
            says(seat, "origin/topic")
            compare(pressed(seat), ["remote:origin/topic"])
        }

        function test_a_way_out_of_an_operation_says_its_whole_row() {
            says(skipRow, "--skip Leave this commit out 2 left")
            compare(pressed(skipRow), ["skip"])
            skipRow.enabled = false
            compare(pressed(skipRow), [], "off, it answers no press")
            skipRow.enabled = true
            skipRow.holdPresses = Metrics.holdPressesWarned
            compare(pressed(skipRow), [], "counted, it is the keys' (`tst_opexitrow`)")
            compare(skipRow.holdProgress, 0)
        }

        function test_a_questions_pill_is_a_button() {
            tryVerify(() => question.pill !== null && question.pill.enabled)
            says(question.pill, "Push")
            compare(pressed(question.pill), ["push"])
            question.answerable = false
            compare(pressed(question.pill), [], "with no answer to give, it answers no press")
            question.answerable = true
            question.hold = true
            compare(pressed(question.pill), [], "counted, it is the keys'")
            compare(question.holdProgress, 0)
        }

        function test_a_reports_ok_is_a_button() {
            says(report.pill, "OK")
            compare(pressed(report.pill), ["read"])
            report.answers = false
            compare(pressed(report.pill), [], "the picture of a report that stood answers no press")
        }

        /// Cut or whole, a parent's link says its eight digits.
        function test_a_parents_hash_is_a_button_to_that_commit() {
            for (const digits of [plate.wholeDigits, plate.cutDigits]) {
                plate.parentRoom = plate.lineWidth(plate.parents.length, digits, 0)
                compare([plate.parentsShown, plate.parentDigits], [plate.parents.length, digits])
                plate.parents.forEach((hex, i) => {
                    const link = plate.linkAt(i).face
                    says(link, hex.substring(0, 8))
                    compare(link.Accessible.description, "Go to parent commit")
                    compare(link.parentTip.words, link.Accessible.description)
                    compare(pressed(link), [hex])
                })
            }
        }

        /// Qt hands a reader's press to a disabled item as to any, and the left menu is turned off whole while a plan
        /// is composed (`SidebarPane.frozen`).
        function test_the_left_menu_turned_off_answers_no_press() {
            parts.enabled = false
            rail.enabled = false
            const said = [pressed(discardsSeat), pressed(tagsBand), toggled(tagsBand)]
            for (let i = 0; i < NavKinds.all.length; i++)
                said.push(pressed(rail.autoCells.itemAt(i)))
            compare([].concat(...said), [])
        }

        function test_a_rails_cell_is_named_by_its_section() {
            const cells = []
            for (let i = 0; i < NavKinds.all.length; i++)
                cells.push(rail.autoCells.itemAt(i))
            compare(cells.map(cell => cell.Accessible.name),
                    ["BRANCHES", Words.addRemote, "WORKTREES", "STASHES", "TAGS"])
            for (const cell of cells)
                compare(cell.Accessible.role, Accessible.Button)
            compare(pressed(cells[0]), ["peek branch"])
            compare(pressed(cells[1]), ["add"])
            rail.addHeld = true
            says(cells[1], Words.addRemote)
            compare(pressed(cells[1]), [], "held, it answers no press")
            root.remotes.total = 2
            says(cells[1], "REMOTES")
            compare(pressed(cells[1]), ["peek remote"])
        }

        /// With nothing to open it is no button, and answers nothing.
        function test_an_empty_sections_cell_is_read_and_not_pressed() {
            const cell = rail.autoCells.itemAt(3)
            says(cell, "STASHES")
            root.stashes.total = 0
            says(cell, "STASHES", Accessible.StaticText)
            compare(pressed(cell), [])
        }

        function test_a_sections_band_is_named_by_its_caption() {
            says(tagsBand, "TAGS")
            compare(pressed(tagsBand), ["tags"])
        }

        /// The fold is its owner's: the band says how it stands and asks, and turns nothing itself.
        function test_a_sections_band_says_its_fold_and_asks_for_the_other() {
            const fold = () => [tagsBand.Accessible.expandable, tagsBand.Accessible.expanded]
            compare(fold(), [true, true])
            compare(toggled(tagsBand), ["tags"])
            verify(tagsBand.expanded, "left to its owner")
            tagsBand.expanded = false
            compare(fold(), [true, false])
            tagsBand.expanded = true
            tagsBand.count = 0
            says(tagsBand, "TAGS", Accessible.Heading)
            compare(fold(), [false, false], "nothing to unfold under an empty band")
            compare([pressed(tagsBand), toggled(tagsBand)], [[], []], "empty, it answers neither")
            tagsBand.count = 3
            tagsBand.foldable = false
            says(tagsBand, "TAGS", Accessible.Heading)
            compare(fold(), [false, true])
            compare([pressed(tagsBand), toggled(tagsBand)], [[], []], "a band that does not fold answers neither")
        }

        function test_a_tab_is_a_tab_and_says_which_one_is_in_front() {
            says(tab, "platitude-gg", Accessible.PageTab)
            says(frontTab, "platitude-gg topic", Accessible.PageTab)
            compare([tab.Accessible.selected, frontTab.Accessible.selected], [false, true])
            compare(pressed(tab), ["tab " + Qt.LeftButton])
            verify(pin.visible, "the tab in front is scrolled off the run")
            says(pin, frontTab.Accessible.name, Accessible.PageTab)
            verify(pin.Accessible.selected)
            compare(pressed(pin), ["seat"])
        }

        function test_the_graphs_end_is_a_button_saying_what_it_loads() {
            says(tail, "Load 50 more commits (100 loaded)")
            compare(pressed(tail), ["more"])
        }

        function test_a_plan_rows_verb_is_a_button() {
            const verb = root.find(planRow, item => item.Accessible.role === Accessible.Button)
            verify(verb !== null)
            says(verb, "squash")
        }

        function test_the_way_to_a_cut_message_is_a_button() {
            card.open()
            tryVerify(() => card.opened && card.messageCut)
            const note = root.find(card.contentItem, item => item.text === "Click here for the whole message").parent
            says(note, "Click here for the whole message")
            compare(pressed(note), ["message"])
        }
    }
}
