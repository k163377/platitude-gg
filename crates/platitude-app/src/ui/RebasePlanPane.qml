import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.pixel
import platitude.ui.face

// The interactive-rebase plan in the graph's seat: the rows of `from^..HEAD` newest-first with their verbs, and the
// base as the list's last row. Composing runs nothing — the run button at the right pane's foot is the one door to the
// repository, and `Discard` only puts the draft away (デザイン規約 §履歴を合流させる).
//
// The page holds down what could move the history meanwhile; what it cannot hold (another session, a terminal) is
// answered by the model dropping the plan when the tip moves (`RebasePlanModel.noteStanding`) and by core re-pinning the
// tip at run time.
//
// Modeless: it takes the graph's seat only, and the details pane on the right stays live. **It takes the seat at the
// press** (user decision — ask before changing): a screen that does not move a pixel through the read reads as a
// press that never arrived. Until the rows come it shows three things only — the band's `Rebasing…`, `Discard`, and
// the centred busy ring (`Theme.busyRing`); the `onto` row comes with the rows, since a row with no face, words or id looks like a
// broken commit. The clicked commit is the oldest one included and its parent is drawn as the last row: products
// split on whether "from here" includes the clicked commit, so the base is put on screen to settle it.
//
// Headless (all `--preset plan`, `AutoActPlanVerbs`): `rebase-plan` / `rebase-plan-run` / `rebase-edit-stop`; a
// reorder, `plan-fold-carry`; the right pane's boxes handed over, `plan-reword-verb` / `plan-reword-out` /
// `plan-reword-ask`; the verb menu, `plan-menu`.
Rectangle {
    id: planPane

    required property var planModel
    /// The page's selected commit; its row reads selected.
    property string selectedOid: ""
    /// The read that opens the plan is still out. The pane already stands (`RepoPage.planShown`) with the band's word
    /// and the spinner only — nothing about the base is known yet (デザイン規約 §フル interactive rebase).
    required property bool waiting

    /// Which commit the reader picked, for the page to select (the details pane follows it).
    signal rowPicked(string oidHex)

    /// `Discard` would throw away composed work (verbs, moves, a reword saved or still in the right pane's boxes), so
    /// it becomes a hold (デザイン規約 §回数押し). Handed in: half the answer is the right pane's (`RepoPage.planDiscards`).
    property bool discards: false
    /// A held `Discard` accepted at its last press, waiting out the floor (`RebasePlanModel.acceptDiscard`); 0 = none.
    property int discardTicket: 0

    /// Automation only: the list, so a verb makes the same calls a hand on a row makes.
    readonly property alias view: planList
    /// Automation only: the verb menu, opened through its own door (`openFor`).
    readonly property alias verbMenu: verbMenu

    color: Theme.bgBase

    // The widest verb sizes the chip column, measured off a real chip: a metrics method in a binding takes no
    // dependency and stays on the default font (rules/app-ui.md).
    CodeChip {
        id: verbProbe
        spells: "command"
        visible: false
        word: "reword"
        size: Theme.fontChip
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The head names the mode: nothing is running (§git 用語のコード表記 — 状態は通常表記).
        Item {
            id: planHead
            Layout.fillWidth: true
            Layout.preferredHeight: Theme.toolbarHeight
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Theme.spaceMd
                anchors.rightMargin: Theme.spaceMd
                spacing: Theme.spaceSm
                // The sentence and its base on one baseline: a pair of different depth, in a row of its own centred
                // in the head, hangs from the top, and the one whose word stands higher comes down
                // (`WordFace.baselineDrop`; rules-refs/app-ui.md「`CardText` を語と同じ行に置く所は、ベースラインを
                // 揃える」).
                RowLayout {
                    spacing: Theme.spaceSm
                    // Named from the press; the rest of the sentence arrives with the rows. The `…` says the phrase
                    // will be finished, not that something is in progress (規約 §進行中・回数押しの定数「文がまだ途
                    // 中」).
                    Label {
                        id: planWords
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: ontoChip.visible
                                          ? WordFace.baselineDrop(planWords.baselineOffset, ontoChip.baselineOffset) : 0
                        text: planPane.waiting ? qsTr("Rebasing…")
                            : planPane.planModel.root ? qsTr("Rebasing back to the very first commit")
                            : qsTr("Rebasing onto")
                        font.pixelSize: Theme.fontMd
                        color: Theme.textPrimary
                    }
                    // The base, its branch name first — as code behind the branch's mark (デザイン規約 §ref の種別
                    // 「文の中の名前」) — and the id only as the fallback. Cut in the middle to the room the head leaves
                    // it, the pane being its ceiling (§寸法「名前の天井」), and whole on the hover where cut.
                    CodeChip {
                        id: ontoChip
                        spells: "name"
                        /// The whole name behind its mark, for the tip (`TipAsk.marksNow`).
                        readonly property var tipMarks: [[0, "branch", undefined, ontoChip.word.length]]
                        visible: !planPane.waiting && !planPane.planModel.root && planPane.planModel.ontoRef !== ""
                        Layout.fillWidth: true
                        Layout.maximumWidth: ontoChip.wantWidth
                        Layout.alignment: Qt.AlignTop
                        Layout.topMargin: WordFace.baselineDrop(ontoChip.baselineOffset, planWords.baselineOffset)
                        cutToWidth: true
                        word: planPane.planModel.ontoRef
                        mark: "branch"
                        size: Theme.fontMd
                        readonly property TipAsk ontoTip: TipAsk {
                            target: ontoChip
                            asked: ontoChip.cut && ontoHover.hovered
                            words: ontoChip.word
                        }
                        HoverHandler { id: ontoHover }
                    }
                    PlainTextLabel {
                        visible: !planPane.waiting && !planPane.planModel.root && planPane.planModel.ontoRef === ""
                        text: planPane.planModel.ontoOid.substring(0, 8)
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontCode
                        color: Theme.textSecondary
                    }
                }
                Item { Layout.fillWidth: true }
                ActionButton {
                    id: cancelButton
                    //: The way out of the plan being composed. What it throws away is the draft on screen.
                    words: qsTr("Discard")
                    // A plain word, not `--abort`: nothing has run, and git would refuse that command here
                    // (デザイン規約 §git 用語のコード表記「着せるのはコマンドと名前と git が刷った版だけ」). One word,
                    // naming what goes (user decision — ask before changing): the plan holds the graph's seat with no
                    // box of its own to close.
                    // Two states: plain (`borderDefault` frame, `textPrimary` word, a click) while nothing composed
                    // would be lost; `warning` frame and word and a hold once there is. The dressing reads
                    // `armedPresses`, not `discards`: the right pane's boxes can empty under a hand already holding
                    // (規約 §回数押し).
                    frameColor: cancelButton.armedPresses > 0 ? Theme.warning : Theme.borderDefault
                    tone: cancelButton.armedPresses > 0 ? Theme.warning : Theme.textPrimary
                    holdPresses: planPane.discards ? Metrics.holdPressesWarned : 0
                    // Not over an answer already taken (a held run, or this discard's own).
                    enabled: !planPane.planModel.locked
                    onActivated: planPane.planModel.cancelPlan()
                    // The pane closes with the plan, in the same turn: a held discard is taken at its last press, the
                    // plan locked behind it, and given once the full fill has been seen.
                    onHeld: planPane.discardTicket = planPane.planModel.acceptDiscard()
                    onLanded: {
                        const ticket = planPane.discardTicket
                        planPane.discardTicket = 0
                        if (ticket !== 0)
                            planPane.planModel.giveAccepted(ticket)
                    }
                }
            }
            // The mode's own underline, where a standing bar draws its edge.
            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: Theme.borderWidth
                color: Theme.accent
            }
        }

        AppListView {
            id: planList
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: Theme.spaceXs
            // Its foot is laid out from the window's foot (`WindowPixels.reach`).
            Layout.bottomMargin: WindowPixels.reach(planList)
            // No rows while waiting — by the model, not by hiding the list: a hidden child leaves the column nothing
            // to stretch, and the band drops to the pane's middle.
            model: planPane.waiting ? 0 : planPane.planModel

            /// What every row reads and calls (the delegate reaches the pane through its view).
            readonly property string selectedOid: planPane.selectedOid
            readonly property real verbColW: verbProbe.wantWidth
            /// The plan starts at the root: no base under the oldest step for the lane to run on to.
            readonly property bool rooted: planPane.planModel.root
            /// The middle of the faces' column, where the lane runs: the row's step, the verb's column and the gap
            /// after it — the same seats in every row and in `onto`'s.
            readonly property real laneX: Theme.spaceMd + planList.verbColW + Theme.spaceSm + Theme.iconMd / 2
            function rowPicked(row, oidHex) {
                planPane.planModel.selectRow(row)
                planPane.rowPicked(oidHex)
            }
            function moveBegan() {
                planPane.planModel.beginMove()
            }
            function moveRequested(from, to) {
                planPane.planModel.moveStep(from, to)
            }
            function moveEnded() {
                planPane.planModel.endMove()
            }
            function verbMenuRequested(row) {
                verbMenu.openFor(row)
            }

            delegate: RebasePlanRow {}

            // The base, as the row after the oldest. An empty list still lays its footer out, so waiting takes it down
            // too.
            footer: Item {
                width: planList.width
                height: planPane.waiting || planPane.planModel.root ? 0 : Theme.graphRowHeight + Theme.spaceSm
                visible: !planPane.waiting && !planPane.planModel.root
                Rectangle {
                    id: footerRule
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.topMargin: Theme.spaceXs
                    height: Theme.borderWidth
                    color: Theme.borderSubtle
                }
                // The lane's foot, across the rule to the base's face: the oldest step's parent (`RebasePlanRow`).
                Rectangle {
                    x: planList.laneX - Metrics.laneStroke / 2
                    width: Metrics.laneStroke
                    height: footerRule.y + footerRule.height + Theme.graphRowHeight / 2
                    color: Theme.textSecondary
                }
                RowLayout {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: footerRule.bottom
                    height: Theme.graphRowHeight
                    anchors.leftMargin: Theme.spaceMd
                    anchors.rightMargin: Theme.spaceXs
                    spacing: Theme.spaceSm
                    // The base's name is in the header; this row is the commit, dressed like the others — the same
                    // three columns, the verb's exactly `verbColW` wide: `+ iconMd` would set its face and all after it
                    // right of the rows'.
                    Label {
                        Layout.preferredWidth: planList.verbColW
                        text: qsTr("onto")
                        font.pixelSize: Theme.fontSm
                        color: Theme.textMuted
                    }
                    IdentIcon {
                        Layout.preferredWidth: Theme.iconMd
                        Layout.preferredHeight: Theme.iconMd
                        Layout.alignment: Qt.AlignVCenter
                        // A picture heading the subject, on its capitals' middle (デザイン規約 §アイコンの席).
                        transform: Translate {
                            y: WordFace.capitalDropOf(ontoSubjectCut.baselineOffset, ontoSubjectCut.pixelSize,
                                                      ontoSubjectCut.height)
                        }
                        code: planPane.planModel.ontoAvatar
                        imageUrl: planPane.planModel.ontoAvatarUrl
                    }
                    CutName {
                        id: ontoSubjectCut
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignVCenter
                        cutAt: "end"
                        text: planPane.planModel.ontoSubject
                        pixelSize: Theme.fontMd
                        color: Theme.textSecondary
                    }
                    PlainTextLabel {
                        Layout.alignment: Qt.AlignVCenter
                        text: planPane.planModel.ontoOid.substring(0, 8)
                        font.family: Theme.monoFamily
                        font.pixelSize: Theme.fontCode
                        color: Theme.textMuted
                    }
                }
            }
        }
    }

    // The graph's first-load mark (`GraphEmptyState`), centred on the column under the head.
    SpinnerIcon {
        id: planWait
        readonly property Translate pixelMove: Translate {
            id: planWaitMove
            y: WindowPixels.land(planWait)
        }
        anchors.centerIn: parent
        anchors.verticalCenterOffset: planHead.height / 2
        transform: planWaitMove
        span: Theme.busyRing
        spinning: planPane.waiting
    }

    // The todo file's six verbs, chips first (デザイン規約 §git 用語のコード表記). Which rows there are and whether
    // each can be pressed is the type's answer for the step (`RebasePlanModel.stepMenu` — core's `menu::On::Step`):
    // the oldest step has no fold, and a fold over nothing but drops greys. Frozen at open (デザイン規約 §メニュー
    // 「行の出入りは開いた瞬間に決め、開いている間は凍らせる」).
    Item {
        anchors.fill: parent
        AppMenu {
            id: verbMenu
            property int forRow: -1
            readonly property MenuLines lines: MenuLines {
                menu: verbMenu
            }
            function openFor(row) {
                verbMenu.forRow = row
                verbMenu.lines.answer = planPane.planModel.stepMenu(row)
                return verbMenu.offer()
            }
            AppMenuItem {
                code: "pick"
                words: qsTr("keep it as it is")
                word: "step-pick"
                onTriggered: planPane.planModel.setAction(verbMenu.forRow, "pick")
            }
            AppMenuItem {
                code: "reword"
                words: qsTr("change its message")
                word: "step-reword"
                onTriggered: planPane.planModel.setAction(verbMenu.forRow, "reword")
            }
            AppMenuItem {
                code: "edit"
                words: qsTr("stop there to amend")
                word: "step-edit"
                onTriggered: planPane.planModel.setAction(verbMenu.forRow, "edit")
            }
            AppMenuItem {
                code: "squash"
                words: qsTr("into parent, both messages")
                word: "step-squash"
                onTriggered: planPane.planModel.setAction(verbMenu.forRow, "squash")
            }
            AppMenuItem {
                code: "fixup"
                words: qsTr("into parent, its message dropped")
                word: "step-fixup"
                onTriggered: planPane.planModel.setAction(verbMenu.forRow, "fixup")
            }
            AppMenuItem {
                code: "drop"
                words: qsTr("leave it out")
                word: "step-drop"
                onTriggered: planPane.planModel.setAction(verbMenu.forRow, "drop")
            }
        }
    }
}
