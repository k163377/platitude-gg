import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import platitude.ui
import platitude.ui.face
import platitude.ui.nav
import platitude.ui.words

// One AppMenu row: as wide as its own words, eliding only where the menu has run out of window (デザイン規約 §メニュー).
MenuItem {
    id: menuItem

    /// Whether this row is on offer — false where the menu's subject has no such row (デザイン規約 §メニュー). Kept
    /// apart from `visible`, which `present` drives: a closed menu's list turns its rows' `visible` off behind the
    /// binding, and the menu and its dividers read these before it opens. A row of core's type never sets it:
    /// `MenuLines` writes it off the answer, by `word`.
    property bool offered: true
    /// The kind of row this is in core's type (`menu::Row::word`), which `MenuLines` draws it by — whether it is on
    /// offer, why it greys, where it stands; empty for a row outside the type (`CopyPathMenu`'s, a card's title row).
    property string word: ""
    /// Why the type greys the row (`menu::Why::word`), written by `MenuLines` with `offered`; empty while it can be
    /// pressed. The row says it in `blockedReason`, with the names its words seat (`whyNames`).
    property string why: ""
    /// What the type says the row's press takes beyond its words (`menu::Warn::word`), written by `MenuLines` with
    /// `why`; empty where it takes nothing more. The row draws it as its own `warning` or hold.
    property string warn: ""
    /// The names `Words.menuWhy` seats in that reason (the worktree holding a branch, where a push goes).
    property var whyNames: ({})
    /// What a press is leased to — the commit over there the row stood on as the menu went up — moved since: the row
    /// stops applying and greys where it stands (`withdrawn`), since a press would now reach commits the menu never
    /// showed (`RefBranchMenu.state.pushMoved`). False on a menu freshly raised, which stands on what is there.
    property bool leaseMoved: false
    /// Set while the menu keeps its shape (`AppMenu.holdShape`): the row stays as it was then — on show as
    /// `shownAtHold` says — whatever `offered` turns to. A row gone from under the hand would put another in its place,
    /// a row come would push the rest down.
    property bool shapeHeld: false
    property bool shownAtHold: false
    /// On show. What the menu lays its rows out and measures by.
    readonly property bool present: menuItem.shapeHeld ? menuItem.shownAtHold : menuItem.offered
    /// On show though no longer on offer, or leased to a far side that moved (`leaseMoved`): greyed, saying the menu
    /// has to be raised again (デザイン規約 §メニュー). A card's own `applies` stays as it was raised while the shape is
    /// held (`MenuLines` writes it on a fresh stand only), so a title row greys with its rows (`cardOut`), not here.
    readonly property bool withdrawn:
        menuItem.shapeHeld && menuItem.shownAtHold && (!menuItem.offered || menuItem.leaseMoved)
    visible: menuItem.present
    /// Whether what the row does can be done right now: false greys a row with no reason to say (`FieldMenu`'s `Undo`
    /// with nothing to undo). A row with a reason says it in `blockedReason`, a row of the type in `why`. Never
    /// `enabled`, which the row keeps for itself (`structure::menu_words`).
    property bool doable: true
    // Off show, off: whatever a row shows, a menu's ↓ / ↑ stop on any row that takes the focus by tab and is enabled
    // (`QQuickMenuPrivate::activateNextItem`, v6.12.0), → hands the focus of the card it opens to its first enabled row
    // (`firstEnabledMenuItem`), and Return runs the row the focus is on. Not `activeFocusOnTab`: an item keeps that on
    // while it holds the active focus (`QQuickItem::setActiveFocusOnTab`), so a row its own press takes off show stays
    // a stop; a disabled item gives the focus up. Net: `tst_menulines`.
    enabled: menuItem.present && menuItem.doable
    /// The hand on this row, by a handler of its own (`AppMenu.pointerInside`): the row's `hovered` drops the moment
    /// the card goes (`QQuickControl::itemChange`), before Qt hands the hover to what is under the hand; a handler
    /// keeps it until Qt takes it.
    readonly property bool handOn: rowHand.hovered

    /// A short tag after the row's words that is part of what it says: which command the row runs, or on what — the
    /// same row with another note runs something else (`not merged` is the `-D`, `both sides` restores the index too,
    /// `the file goes`, `3 files`). On a greyed row too, in grey with the words.
    property string note: ""
    /// A short tag warning of what a press costs now, the command being the same either way ("already pushed": it
    /// rewrites what others have; "uncommitted too"): said only while the row can be pressed — a greyed row warns of
    /// nothing, whatever greys it (デザイン規約 §無効). The row still runs on click.
    property string warning: ""
    /// The tag the row wears: its `note`, else its `warning` while it is not greyed.
    readonly property string tag: menuItem.note !== "" ? menuItem.note : menuItem.greyed ? "" : menuItem.warning
    /// That tag's colour: the warning, and the words' colour where they have one of their own — grey on a row that
    /// cannot be chosen (a lit tag in a grey row reads as the part that still works, デザイン規約 §無効), lifted over
    /// the fill (in the warning it would sink into it).
    readonly property color noteColor: menuItem.greyed ? Theme.textMuted
                                     : menuItem.overFill ? Theme.textOnAccent : Theme.warning

    /// A second name after the row's own — the worktree a tab is in, drawn the way the tab draws it
    /// (デザイン規約 §タブの所作). Empty draws none.
    property string trail: ""

    /// A git term in git's own spelling, on a chip (デザイン規約 §git 用語のコード表記). It sits ahead of `words`, which
    /// carry whatever of the sentence is left ("this file"), often nothing.
    property string code: ""
    /// A ref name inside the row's words, and the sentence with the name's seat left in it ("into %1"). The name is set
    /// as code (デザイン規約 §ref の種別「文の中の名前」), in its own colour where it says where the reader is
    /// (`refTint`). The seat is cut out of the sentence, not searched for in `words`: a branch `it` would be found in
    /// `into it`.
    property string refSentence: ""
    property string refName: ""
    /// The sentence as the row draws it: `refSentence`, or nothing where a name it seats is empty — `into` and a
    /// name's mark naming nothing say nothing true, so the row keeps its chip alone (a row greyed because HEAD left
    /// every branch with the menu up: `withdrawn`; デザイン規約 §メニュー). The row reads this, never `refSentence`.
    /// A row with no chip whose name can go with the menu up gives its words without the name in `words`, which the
    /// row draws in the sentence's place — left to the sentence alone, it would draw nothing (`RefBranchMenu`'s
    /// `Unset upstream`).
    readonly property string sentence:
        (menuItem.refSentence.indexOf("%1") >= 0 && menuItem.refName === "")
        || (menuItem.refSentence.indexOf("%2") >= 0 && menuItem.refName2 === "") ? "" : menuItem.refSentence
    /// That name's own colour: `textLink` for the current branch, which is what these sentences mostly name
    /// (デザイン規約 §ref の種別「現在のブランチは、名前が出る場所すべてで `textLink`」); `textPrimary` for any other.
    property color refTint: Theme.textLink
    /// The mark that name wears in front of it — its kind's `NavIcon` (デザイン規約 §ref の種別「名前の印」), a sign on
    /// the name. Empty for none.
    property string refMark: ""
    /// The room the markup opens for that mark, the seat (`seatRoom`): the sentence's own space before the name stays
    /// the gap (as `CardText.marks`).
    readonly property string refRoom1: menuItem.refMark === "" || menuItem.sentence.indexOf("%1") < 0 ? ""
                                       : menuItem.seatRoom
    /// The seat in the row's words: as many of the row's own spaces as hold the widest mark (`MarkSeat`). The size is
    /// the row's own, not read back off the ruler's font (`refSpace.font.pixelSize`): on Linux that read loops the
    /// binding on every row — `Binding loop detected for property "seatRoom"` in the qmltest, none on Windows.
    readonly property string seatRoom: MarkSeat.room(refSpace.advanceWidth, menuItem.font.pixelSize)
    /// A room's width as the row lays it out — one width whatever the mark, so a card's names start on one x, a name
    /// ending a row too (`codeNameSeat`). The mark stands in its middle, so a card's marks share one upright axis.
    readonly property real refCell: menuItem.seatRoom.length * refSpace.advanceWidth
    readonly property int refMarkRoom: menuItem.refRoom1.length
    /// A second name in the same sentence, at its `%2` seat ("%1 from %2": a tag and the remote it goes from), with
    /// its colour and mark as the first's. Empty for a sentence with one name.
    property string refName2: ""
    property color refTint2: Theme.textPrimary
    property string refMark2: ""
    readonly property string refRoom2: menuItem.refMark2 === "" || menuItem.sentence.indexOf("%2") < 0 ? ""
                                       : menuItem.seatRoom
    /// What the row says, shown and read out as written: the sentence with its names where the row has one, else what
    /// its maker gives — names and all, from any source. Qt's `text` never holds it: Qt reads that string as markup, a
    /// lone `&` marking the letter after it as the row's key (rules-refs/app-ui.md「名前の `&` はキーにならない」).
    /// What the label draws where the row has no `refWords`; the tooltip and the screen reader say it within the row's
    /// line (`tipLine`).
    property string words: menuItem.sentence === "" ? ""
                           : menuItem.sentence.indexOf("%2") < 0 ? menuItem.sentence.arg(menuItem.refName)
                           : menuItem.sentence.arg(menuItem.refName).arg(menuItem.refName2)
    /// The key meant to press the row in its open menu: "" or one letter or digit, written as a literal
    /// (`structure::keys`).
    property string accessKey: ""
    /// That key while one press of it would run the row as a click does — on show, enabled, not greyed, not counting
    /// presses —, else "": Qt's key clicks the row past the row's own gates (`rowPress`, `Keys.onPressed`).
    readonly property string liveKey: menuItem.present && menuItem.enabled && !menuItem.greyed
                                      && menuItem.armedPresses === 0 ? menuItem.accessKey : ""
    // A card's title row carries the card's mark, which Qt writes there too (`QQuickMenuItemPrivate::setSubMenu`).
    text: menuItem.subMenu !== null ? menuItem.subMenu.title : Words.keyMark(menuItem.liveKey)
    /// The mark a row wears, and its colour. On a row that opens a card it is the `NavIcon` kind of what the card acts
    /// on (デザイン規約 §メニュー の入れ子), and the row becomes a heading: the sidebar's section heading brought into
    /// a menu — spelled as the sidebar's headings (capitals; §タイポグラフィ「帯の見出し」), the kind colour on the mark
    /// alone (§ref の種別「種別色が塗るのは枠とアイコン」), the mark the head of the words (§アイコンの席 ①: `markHead`
    /// times the words' scale, on the capitals' middle, an `iconMd` box). Its word stands out of the chip column: the
    /// title row is the card's name. A row with `headed: false` wears a mark about itself instead.
    property string markKind: ""
    property color markTint: Theme.textSecondary
    readonly property bool heads: menuItem.markKind !== ""
    /// Whether that mark makes this row a heading. False for a mark about the row itself — the house or the tree of a
    /// branch another worktree has out (`NavRowBody.seatMark`), a worktree's own state (`NavRowBody.stateMark`) —:
    /// dressed as a heading it reads as a title with nothing under.
    property bool headed: true
    readonly property bool titled: menuItem.heads && menuItem.headed
    /// Whether this row's menu keeps the left menu's seat on every row (`AppMenu.seatWorn`), so every name on the card
    /// begins on one x as in `NameCell`; a mark about the row stands in it, drawn as the head of the row's words
    /// (`set: "lead"`).
    readonly property bool seated:
        menuItem.menu !== null && menuItem.menu.seatWorn !== undefined && menuItem.menu.seatWorn === true
    readonly property bool wearsSeat: menuItem.heads && !menuItem.headed
    readonly property real seatX: menuItem.padding + menuItem.leadSeat
    /// The room a heading's mark takes, zero on any other row: read by `AppMenu.headingSeat` to line a card's headings
    /// up.
    readonly property real headingRoom: menuItem.titled ? menuItem.headSeat : 0
    /// How wide a heading's mark seat is: as wide as the tag's ink, its mitred corners included — the widest of the
    /// cards' heading marks but GitHub's cloud, which runs past it — so the words start one step past the others. Read
    /// off the row's own mark, so zero on a row that wears none (`headMarkSeat`) — the only rows that read it wear one.
    readonly property real headSeat: headMarkSeat.item !== null ? Math.ceil(headMarkSeat.item.inkAcrossOf("tag")) : 0
    /// The step every heading on such a card starts its words at, marked or not; zero on any other card.
    readonly property real headingSeat:
        menuItem.subMenu !== null && menuItem.menu !== null && menuItem.menu.headingSeat !== undefined
        ? menuItem.menu.headingSeat : 0
    /// How far this row's branch stands from its upstream (`HeadTrack`), the section's record (`OpsBranchMenu`);
    /// level, or none on a row of no branch, draws nothing (§左メニューの所作).
    property var counts: undefined
    readonly property bool tracked: menuItem.counts !== undefined && !menuItem.counts.level
    /// The badge the left menu's row ends with (`NavRowBody.remoteSeat`): on a remote, a pull request open, or the
    /// upstream gone.
    property bool remoteBadge: false
    property bool badgePr: false
    property bool badgeGone: false
    readonly property bool badged: menuItem.remoteBadge || menuItem.badgePr || menuItem.badgeGone

    /// A name ending the row's words, as code behind its kind's mark — a worktree's folder (`RefRowMenu`'s `Open`), the
    /// branch a delete row deletes — or bare where the card's title wears the mark (`TopBar`'s `WORKTREE` card). Data,
    /// not words: it bids at most as many characters as the graph's chip keeps (`codeBidRuler`), or the name ceiling
    /// where it is the row's one name (`textNames`), and gives way past it — in the middle, or a remote's at its end
    /// (デザイン規約 §寸法「upstream 名(remote-tracking 名)だけは末尾で切る」).
    property string nameMark: ""
    property string codeName: ""
    readonly property bool codesName: menuItem.codeName !== ""
    /// Automation: whether that name was cut — a picture a pixel short and one whole read alike at a glance.
    readonly property bool nameCut: codeNameSeat.item !== null && codeNameSeat.item.cut
    /// The worktree after the words was cut — at the name ceiling (`TabTreeMark.cappedWidth`) or by the window.
    readonly property bool trailCut: trailSeat.item !== null && trailSeat.item.cutting
    /// A fact about the row in the left menu's far column — the branch a worktree has out
    /// (`NavRowBody.branchSeat`). Empty draws none.
    property string sideName: ""
    /// That name's width, held under the name ceiling (`Theme.nameMaxChars`), and whether it was cut — there or by the
    /// window.
    readonly property real sideWidth: sideSeat.item === null ? 0
        : Math.min(sideSeat.item.wantWidth, sideSeat.item.markRoom + sideSeat.item.ceilingWidth)
    readonly property bool sideCut: sideSeat.item !== null && sideSeat.item.cut
    /// The step in front of `codeName`: a word's after the row's words; none where the name opens the row, so it starts
    /// where the words would, as a name opening a sentence does. The mark is a sign on its name, so nothing stands
    /// between it and the name but its seat's air (デザイン規約 §アイコンの席 の修飾).
    readonly property real markWordGap: menuItem.words !== "" ? Theme.spaceXs : 0
    /// Where the row's words stand, in the row's y: every mark ahead of them takes their line for its box
    /// (デザイン規約 §アイコンの席 の文頭記号). Read off the label, since the layout and an anchor round a half pixel
    /// apart.
    readonly property real wordsTop: menuItem.contentItem ? menuItem.contentItem.y + itemLabel.y : 0
    /// Where the row's words stand, in its layout — there with no words too: the command and a name set as code stand
    /// on it. Centred each on its own box, a code face's line box stands its baseline elsewhere (Cascadia Mono a pixel
    /// over Noto Sans JP at 14px on Windows).
    readonly property real wordsBase: itemLabel.y + itemLabel.baselineOffset

    /// The width this row asks of the menu's shared chip column: its chip's glyphs, even where the chip ends the row —
    /// the column has to clear the widest command (デザイン規約 §git 用語のコード表記).
    readonly property real codeColSeat: menuItem.code !== "" ? codeLabel.implicitWidth : 0

    /// Whether the row's words bid their whole width. Off for a row whose words carry data (`Unset upstream` and the
    /// upstream it names): the names bid at most as many characters as the graph's chip keeps (`codeBidRuler`), on top
    /// of the words round them — capped whole, the sentence would leave a card of such rows alone too narrow for any
    /// name —, and give way past that into the hover
    /// (デザイン規約 §メニュー). Not zero: a sparse menu at `menuMinW` with a wide frozen chip column would leave the
    /// name no width. A name behind its mark (`codeName`) bids the same of its own accord.
    property bool growsForText: true
    /// The row is one name (a repository, a worktree) — its words, or its code name (`codeName`): it bids at most the
    /// name ceiling (`Theme.nameMaxChars`) in the face it is drawn in and gives way in the middle, as a name in a
    /// sentence does (`refCuts`). Not the chip's characters: a card of names alone would shrink to them.
    property bool textNames: false

    /// Why this row cannot be chosen right now. Greyed like a disabled row (§無効) but still hoverable, since the line
    /// is the point (デザイン規約 §メニュー の削除の表) — not `enabled: false`: a disabled `Control` takes no hover, so it
    /// could not show the reason's tooltip. Presses, holds and keys do nothing. A row of the type says the type's `why`,
    /// in the words `Words.menuWhy` gives it; a row outside the type sets its own. Headless: `delete-blocked-tip`.
    property string blockedReason: menuItem.word !== "" ? Words.menuWhy(menuItem.why, menuItem.namesForWhy) : ""
    /// `whyNames`, with what the menu names for every row of the level (`AppMenu.opName`).
    readonly property var namesForWhy: Object.assign(
        { "op": menuItem.menu !== null && menuItem.menu.opName !== undefined ? menuItem.menu.opName : "" },
        menuItem.whyNames)
    /// The row's own reason holds it: for a row of the type its `why` — the words only say it, and words that come out
    /// empty (a name the reason seats, not handed) leave the row greyed all the same —, for any other its words.
    readonly property bool ownBlocked: menuItem.word !== "" ? menuItem.why !== "" : menuItem.blockedReason !== ""
    /// Whether pressing this row starts git — itself, or through the box or bar it opens — which is what the menu's
    /// held doors hold back (`AppMenu.heldReason`). A row that only reads what is on screen (`CopyPathMenu`'s) is never
    /// held.
    property bool startsCommand: true
    /// The same, said once for the whole menu (`AppMenu.heldReason`). A card's title row skips it: the rows inside
    /// carry the line (the card holds and waits on its own), and the title greys with them (`cardOut`).
    readonly property string menuHeldReason:
        menuItem.subMenu || !menuItem.startsCommand ? ""
        : menuItem.menu !== null && menuItem.menu.heldReason !== undefined ? menuItem.menu.heldReason : ""
    /// What a row that stopped applying while its menu stood says (`withdrawn`) — under a command that ran, or a change
    /// made outside: the menu is what went stale (user decision — ask before changing).
    readonly property string withdrawnWhy: qsTr("This menu is out of date — open it again")
    /// A row out of offer says only that; else the row's own reason wins over the menu's where it has words: it is
    /// about the ref the row names, the more particular line.
    readonly property string blockedWhy:
        menuItem.withdrawn ? menuItem.withdrawnWhy
        : menuItem.ownBlocked && menuItem.blockedReason !== "" ? menuItem.blockedReason : menuItem.menuHeldReason
    readonly property bool blocked: menuItem.withdrawn || menuItem.ownBlocked || menuItem.menuHeldReason !== ""
    /// The row's hover says why it cannot be chosen: blocked, with words for it — a reason that comes to none asks for
    /// no box with nothing in it.
    readonly property bool saysWhy: menuItem.blockedWhy !== ""
    /// A title row whose card has rows on show and none that can be pressed: greyed with them, but it still opens the
    /// card, where each row says why (user decision — ask before changing). So it is not `blocked` — it has no reason
    /// of its own to hover with, and a press or a key opens the card as on any title row. Not over a card of places
    /// to go to (`AppMenu.greysWithRows`).
    readonly property bool cardOut: menuItem.subMenu !== null && menuItem.subMenu.liveRows !== undefined
                                    && menuItem.subMenu.greysWithRows !== false
                                    && menuItem.subMenu.offeredRows > 0 && menuItem.subMenu.liveRows === 0
    /// The row cannot be chosen — not `doable`, `blocked`, or a title row over a card of such rows (`cardOut`): its
    /// words grey to the last letter, its marks with them (デザイン規約 §無効).
    readonly property bool greyed: !menuItem.doable || menuItem.blocked || menuItem.cardOut
    /// A name inside the row's own reason (`blockedReason`) that wears its mark — a worktree's folder, or a branch's
    /// name —, seated by the row for the reason that names it; empty for none.
    property string reasonMarkWord: ""
    /// The mark that name wears: the house for the repository's own worktree, the tree for another, a branch's.
    property string reasonMarkKind: "tree"
    /// The names in the row's own reason seated by the caller, where there are several or a ref's, as the tip's field
    /// takes them (`Words.listMarks`, `TipAsk.marksNow`). Wins over `reasonMarkWord`. Pictured by the overlay of
    /// `delete-blocked-tip feature/topic-a --preset worktrees`.
    property var reasonMarks: []
    /// The word the tooltip stands the worktree's mark against (`TipAsk.markWordNow`, デザイン規約 §ref の種別
    /// 「ツールチップと見出し(報せ・質問・ダイアログ)は字の中」): the folder in a turned-down row's reason. A row's own
    /// names, the folder among them, are `tipMarks`.
    readonly property string tipMarkWord: menuItem.saysWhy ? menuItem.reasonMarkWord : ""
    /// …and which mark (`TipAsk.markKindNow`).
    readonly property string tipMarkKind: menuItem.saysWhy ? menuItem.reasonMarkKind : ""
    /// The names the hover's whole line says (`tip.words`), each behind its mark, seated part by part as that line
    /// joins them — the sentence's (`sentence`), the code name, the worktree after the words, the far column's
    /// branch (`TipAsk.marksNow` reads them off the row).
    readonly property var tipMarks: {
        if (menuItem.saysWhy)
            return menuItem.blockedWhy === menuItem.blockedReason ? menuItem.reasonMarks : []
        if (menuItem.leadAlone)
            return []
        const marks = []
        let at = menuItem.code !== "" ? menuItem.code.length + 1 : 0
        if (menuItem.words !== "") {
            let shift = 0
            for (const seat of menuItem.refSeats) {
                const mark = seat.key === 1 ? menuItem.refMark : menuItem.refMark2
                const name = seat.key === 1 ? menuItem.refName : menuItem.refName2
                if (mark !== "")
                    marks.push([at + seat.at + shift, mark, seat.key === 1 ? menuItem.refTint : menuItem.refTint2,
                                name.length])
                shift += name.length - 2
            }
            at += menuItem.words.length + 1
        }
        const runs = [[menuItem.codesName ? menuItem.codeName : "", menuItem.nameMark],
                      [menuItem.trail, "tree"], [menuItem.sideName, "branch"]]
        for (const run of runs) {
            if (run[0] === "")
                continue
            marks.push([at, run[1], undefined, run[0].length])
            at += run[0].length + 1
        }
        return marks
    }

    /// Automation: show the tooltip with no pointer behind it, through the binding the hover drives
    /// (verify-ui §hover の絵の撮り方).
    property bool tipForced: false
    /// A card's title row that opens nothing, saying why of its own (`AppMenu.titleReason`). It lights and becomes the
    /// current row under the hand as any greyed row does (§無効), but **not by Qt's hover**: the row Qt's hover makes
    /// current has its card opened after a delay (`QQuickMenuPrivate::onItemHovered` starts the timer, `timerEvent`
    /// opens `currentItem->subMenu()`, v6.12.0). So it takes no hover, and its own handler (`handOn`) makes it current
    /// (`takeCurrent`) and asks its tip; the key that opens a card is dropped (`Keys.onPressed`). Any other row keeps
    /// `Control`'s own `hoverEnabled`.
    property bool opensNothing: false
    Binding on hoverEnabled {
        when: menuItem.opensNothing
        value: false
        restoreMode: Binding.RestoreBindingOrValue
    }
    /// What Qt's hover does for any other row: makes this row current — which lights it and stops the open timer
    /// another row left running (`QQuickMenuPrivate::setCurrentIndex`) — and closes the card of the row current before.
    function takeCurrent() {
        const menu = menuItem.menu
        if (menu === null || menu.itemAt(menu.currentIndex) === menuItem)
            return
        const left = menu.itemAt(menu.currentIndex)
        for (let i = 0; i < menu.count; i++) {
            if (menu.itemAt(i) === menuItem)
                menu.currentIndex = i
        }
        if (left && left.subMenu)
            left.subMenu.close()
    }
    onHandOnChanged: {
        if (menuItem.opensNothing && menuItem.handOn)
            menuItem.takeCurrent()
    }

    /// Pressed this many times, for a row that would otherwise have to raise a question of its own (デザイン規約
    /// §回数押し). Zero is an ordinary row. Such a row reports no click (`rowPress`).
    property int holdPresses: 0
    /// What the presses are aimed at besides their count (`HoldDriver.premise`): everything the press acts on, and
    /// every answer the row's tone and note come from. The menu stands again on a newer reading with the card up
    /// (`AppMenu.holdShape`), so a held row that one of those can move names it here — moved part way, the presses so
    /// far count for nothing (rules-refs/app-ui.md「回数押しか否かは最初の押下で確定する」). Empty for a row nothing
    /// re-points.
    property string premise: ""
    /// Pressing this row raises a question: a `!` in the row-head seat (デザイン規約 §進行中の操作から出る). A row
    /// asks or holds, never both — a row that asks is confirmed on the bar it raises.
    property bool asks: false
    /// The row's press count, built with its mark on a row that has presses, a gesture still under way or dropped
    /// presses still being told (`holdSeat`); null on any other — a card builds a row per branch.
    readonly property HoldDriver holdDrive: holdSeat.item !== null ? holdSeat.item.holdDrive : null
    /// How far into the presses the row has got, 0 to 1.
    readonly property real holdProgress: menuItem.holdDrive !== null ? menuItem.holdDrive.progress : 0
    /// The count the gesture under way was given (`HoldDriver.armedPresses`; the live one between gestures). Anything
    /// the row dresses from the same answer reads this, so it cannot change between presses
    /// (rules-refs の「回数押しか否かは最初の押下で確定する」の行).
    readonly property int armedPresses:
        menuItem.holdDrive !== null ? menuItem.holdDrive.armedPresses : menuItem.holdPresses
    /// A gesture is under way, the fill's slide back included (`HoldDriver.gesturing`) — the latch for a row dressed
    /// from an answer other than the count (`BranchBothDeleteRow`, the delete table's `Delete both`).
    readonly property bool gesturing: menuItem.holdDrive !== null && menuItem.holdDrive.gesturing
    /// What a confirmed row wears — word, chip, mark and fill. `warning`: what the row throws away is brought back from
    /// the discard record. **A row that cannot be brought back names `danger` itself**, and a plain delete
    /// `textPrimary` (デザイン規約 §回数押し の色の表) — so a new row never takes the stronger warning by leaving this out.
    /// The default is no reason to change what a row shows: each row's colour follows the table (user decision — ask
    /// before changing).
    property color holdTone: Theme.warning
    /// [`closeMenu`] asked under the floor: the menu goes when it has passed.
    property bool closesAfterFloor: false
    /// Pressed through: the handler runs the row now, at the last press, while what the presses were for still holds.
    /// The menu stays for the floor — the handler closes it with [`closeMenu`], never the menu's own `dismiss()`.
    /// A plain row's click emits `triggered` alone and the card closes, so its work goes on `onTriggered`.
    signal held()
    /// Closes the menu this row is in, every level of it (Qt's `dismiss()`): at once, or — under a row just pressed
    /// through — once its floor has passed, so the full fill is seen (デザイン規約 §回数押し). A menu closed some other
    /// way meanwhile is not closed again: what opens next is not this row's. Where only this row's level went (the
    /// hand moving onto another row of the menu above), the rest stays: the hand is in it.
    function closeMenu() {
        if (menuItem.menu === null)
            return
        if (menuItem.holdDrive !== null && menuItem.holdDrive.settling) {
            menuItem.closesAfterFloor = true
            return
        }
        menuItem.menu.dismiss()
    }
    /// Automation: run the row to its end — every press at once where it takes several, the click where not, which
    /// takes the menu down, every level of it, as a hand's does (`QQuickMenuPrivate::onItemTriggered`). On a row a hand
    /// could press: present, not greyed, its menu up. Answers whether it went in, so a run that met the row out of
    /// reach presses again, or ends, rather than waiting on what nothing pressed (`AutoActDriver.pressRow`). A row
    /// of a card opened under a write can still be grey once the run's `wroteAndSettled()` is true: the card waits on
    /// every write of the window's out whose footprint meets it, not that write alone (`MenuLines`). A refused press
    /// has armed the write's watch again, so the retry must not read the earlier write's passage afresh — latch it
    /// (`AutoActRefVerbs`' `forceDeleteTimer`).
    function completeHold() {
        if (!menuItem.present || menuItem.greyed || (menuItem.menu !== null && !menuItem.menu.visible))
            return false
        if (menuItem.holdPresses > 0)
            menuItem.holdDrive.runOut()
        else
            menuItem.click()
        return true
    }
    // Blocked under a hand: the hold under way blanks rather than running out to fire, as a row blocked from the start
    // drops the press (`rowPress`).
    onBlockedChanged: if (menuItem.blocked && menuItem.holdDrive !== null) menuItem.holdDrive.blank()
    readonly property bool holding: menuItem.holdProgress > 0
    /// The presses' fill, or the red pushing back presses dropped under the hand (`HoldDriver.spoilPainted`), is on the
    /// row: what stands over it lifts.
    readonly property bool overFill:
        menuItem.holding || menuItem.holdDrive !== null && menuItem.holdDrive.spoilPainted
    /// Presses just dropped under the hand (`HoldDriver.spoiled`). The press count stays built while that is told
    /// (`holdSeat`), on a row the drop left with no count too (`BranchPushRow` no longer overwriting). Written by the
    /// count as it changes, not read off it: the seat that builds the count would hang on what it builds.
    property bool spoiled: false
    /// …on a row that can still be pressed: said at once in the row's tip, over whatever else it says, as a toolbar
    /// button says it (`ActionButton.tipLead`), and by a `!` off the end of the row's words.
    readonly property bool alertShown: menuItem.spoiled && !menuItem.greyed
    /// That line is all the tip says: the row has nothing of its own to say on hover (`tipWanted`).
    readonly property bool leadAlone: menuItem.alertShown && !menuItem.tipWanted
    // …and shaken, as a toolbar button shakes (`HoldDriver.spoilShift`).
    transform: Translate {
        x: menuItem.holdDrive !== null ? menuItem.holdDrive.spoilShift : 0
    }

    /// The row-head seat of this row's card (`AppMenu.leadSeat`).
    readonly property real leadSeat:
        menuItem.menu !== null && menuItem.menu.leadSeat !== undefined ? menuItem.menu.leadSeat : 0

    // The row's air either side of its words: the step the left menu keeps between a mark and its name (デザイン規約
    // §メニュー). The card's own `spaceXs` outside it only keeps a highlight off the rounded corners.
    padding: Theme.spaceXs

    /// Where a heading's mark box stands. On a card with the row-head seat (`leadSeat`) the box is centred on the seat
    /// as the `!` is — both stand at a row's head, so one column — and the words start on the other rows' x: the seat
    /// is the box's width, so the widest heading mark, the cloud, stands inside the row's wash (`tst_menuedge.qml`,
    /// which counts ink outside the row by pixel and waits for a Canvas mark's `inked` before taking it); a seat
    /// narrower than the box puts the cloud outside the row. On a card without it the ink starts where the other rows
    /// start their words (the row's padding), so the card's left edge reads as one column, and the words start past
    /// the heading mark's seat (`headSeat`).
    readonly property real markX: menuItem.leadSeat > 0 || headMarkSeat.item === null
                                  ? (menuItem.leadSeat - Theme.iconMd) / 2
                                  : menuItem.padding - headMarkSeat.item.inkLeft

    // On a card that keeps the heading seat, every row's words start past it, marked or not (`NameCell`'s spacing).
    leftPadding: menuItem.headingSeat > 0 ? menuItem.padding + menuItem.headingSeat
               : menuItem.seated && !menuItem.titled ? menuItem.seatX + NavColumns.toWords
               : menuItem.heads
                 ? (menuItem.leadSeat > 0 ? menuItem.padding + menuItem.leadSeat
                    : menuItem.padding + menuItem.headSeat + Theme.spaceXs)
               : menuItem.padding + menuItem.leadSeat
    /// How far the words move up to stand their capitals' middle on the row's middle, not their line box's
    /// (`WordFace.capitalDrop`, as a band's caption does — `NavHeader.capsLift`; デザイン規約 §メニュー): the UI faces
    /// keep room over the letters for accents and kanji, so a line box centred in the row stands the words low and the
    /// air over them reads wider than the air under them — plainest on a card of one row. The content moves whole, its
    /// row's height kept, so every mark, chip and count set off the words goes with them; the wash and the `>` stay on
    /// the row.
    readonly property real capsLift: -WordFace.capitalDrop(itemLabel)
    topPadding: menuItem.capsLift
    bottomPadding: -menuItem.capsLift
    // A row this menu is not showing takes no room: the list lays rows out by height, so an invisible row that keeps
    // one leaves a hole.
    implicitHeight: menuItem.present ? Theme.rowHeight : 0
    implicitWidth: (!menuItem.growsForText
                    ? Math.min(menuItem.wordsWant,
                               // The sentence, not `refSeats`: those carry the names as cut, off this width.
                               (menuItem.sentence.indexOf("%1") >= 0 || menuItem.sentence.indexOf("%2") >= 0
                                ? Math.ceil(menuItem.refFixedWidth) : 0)
                               + Math.ceil(codeBidRuler.advanceWidth))
                    : menuItem.textNames
                    ? Math.min(menuItem.wordsWant, Math.ceil(nameCapRuler.advanceWidth) + itemLabel.rightPadding)
                    : menuItem.wordsWant)
                   + menuItem.besideWords
    /// Everything the row bids beside its words. The words' room is the row less this (`refRoom`) — read off the
    /// bids, never off the words' own label: that one's width answers its text, which the room cuts, and the loop
    /// closes wherever the layout answers in the same pass (a conflict row's menu). **Every item is bid in whole
    /// pixels, the words too (`wordsWant`)**, as the layout spends them: the row's `RowLayout` takes each item of a
    /// fixed width out of the row rounded up — an implicit width widens the item, an explicit `Layout.preferredWidth`
    /// (the far column, the worktree after the words) keeps the item's width in a cell rounded up —, and a sum rounded
    /// once comes up the fractions short, taken from what fills the rest: the words or the code name elide (a Linux
    /// font's `rebase --interactive` + `from here up` + its note, `worktree remove` + folder; `tst_menufit`).
    ///
    /// Each item bids beside its own layout (`bid`): its width and the step it stands off its neighbour, the step the
    /// one its `Layout` margin takes — one number, so the bid and the row cannot part. Everything drawn after the words
    /// bids too, or the row that sets the menu's width cuts its own name; each asks what the row holds, not `visible`:
    /// a closed card's rows answer false, and the card is measured before it opens.
    readonly property real besideWords: codeChip.bid + codeNameSeat.bid + noteLabel.bid + sideSeat.bid + trackSeat.bid
                                        + badgeSeat.bid + trailSeat.bid + menuItem.leftPadding + menuItem.rightPadding
    font.pixelSize: Theme.fontMd
    // Everything the row says, its tag last as it is drawn: the tag is part of what the row runs (`note`) or costs
    // (`warning`).
    Accessible.name: [menuItem.tipLine, menuItem.tag].filter(part => part !== "").join(" ")
    Accessible.description: menuItem.holdPresses > 0 ? Words.pressToActivate(menuItem.holdPresses) : ""

    // The one colour the row's chip and sentence follow, so the chip cannot disagree with its sentence. A held row wears
    // its tone before it is touched at all (デザイン規約 §状態).
    readonly property color wordColor: menuItem.greyed ? Theme.textMuted
                                     : menuItem.overFill ? Theme.textOnAccent
                                     : menuItem.armedPresses > 0 ? menuItem.holdTone : Theme.textPrimary
    /// The row cannot be pressed: the grey words say it is off, and the press mark keeps the tone it wears when the row
    /// can be pressed, a step down — what pressing it would cost (デザイン規約 §回数押しの色). Not over a fill: there the
    /// mark lifts with the words, and a step down would sink into the fill's own dimmed step.
    readonly property bool holdOff: menuItem.greyed && !menuItem.holding
    /// The press mark's colour: the words', or while [`holdOff`] the row's tone (`HoldIcon.off` steps it down).
    readonly property color holdInk: menuItem.holdOff ? menuItem.holdTone : menuItem.wordColor
    /// The colour each name in the row takes (`Words.nameInk`): plain, or its own where it says where the reader is —
    /// on a held row's tone too, which the name's ground keeps it apart from — and the row's on a greyed row or under
    /// the fill, which take everything on them (デザイン規約 §メニュー「文の中に入った名前も、色は名前のもの」).
    readonly property color refColor: Words.nameInk(menuItem.wordColor, menuItem.refTint)
    readonly property color refColor2: Words.nameInk(menuItem.wordColor, menuItem.refTint2)
    readonly property color codeNameColor: Words.nameInk(menuItem.wordColor, undefined)
    /// The room the sentence is drawn in: where it is narrower than the sentence, its names give way — in the middle,
    /// a remote's at its end (デザイン規約 §寸法「upstream 名(remote-tracking 名)だけは末尾で切る」) — never the words round them (a
    /// `from ☁origin` cut off reads as nothing), and never with a cut mark in another colour than the name it cuts. -1
    /// while the row has not been laid out.
    readonly property real refRoom: menuItem.width > 0
                                    ? menuItem.width - menuItem.besideWords - itemLabel.rightPadding - 1 : -1
    /// What the sentence asks for whole, names uncut but for the name ceiling — what the row bids, so a cut never
    /// shrinks the menu that caused it. Whether there are seats is the sentence's to say, not `refSeats`', which
    /// carry the names as cut. In whole pixels, as the layout hands the label its width (`besideWords`).
    readonly property real wordsWant:
        Math.ceil(menuItem.sentence.indexOf("%1") >= 0 || menuItem.sentence.indexOf("%2") >= 0
                  ? menuItem.refWant + itemLabel.rightPadding : itemLabel.implicitWidth)
    readonly property real refWant: Math.ceil(menuItem.refFixedWidth
                                              + (menuItem.sentence.indexOf("%1") >= 0 ? menuItem.refHeld(1) : 0)
                                              + (menuItem.sentence.indexOf("%2") >= 0 ? menuItem.refHeld(2) : 0))
                                    + 1
    /// The sentence's rulers (`refInk`), built with its names' marks and grounds on a row whose words hold a name —
    /// null on any other, and every reading below answers as for a sentence with no seats.
    readonly property Item refRulers: refInk.item
    /// The sentence without its names, rooms and all.
    readonly property real refFixedWidth: menuItem.refRulers !== null ? menuItem.refRulers.fixed.advanceWidth : 0
    /// The name the sentence seats at `%1` or `%2` (`key`), as drawn and measured (`refNameInk`): null for a seat the
    /// sentence does not have, or on a row with no sentence.
    function refInkOf(key) {
        const rulers = menuItem.refRulers
        return rulers === null ? null : key === 1 ? rulers.name1 : rulers.name2
    }
    /// A name's width held under the name ceiling (`Theme.nameMaxChars`): a menu grows with its words, and its own
    /// ceiling (the window's edge) is far past where a name stops being read.
    function refHeld(which) {
        const ink = menuItem.refInkOf(which)
        return ink === null ? 0 : Math.min(ink.whole.advanceWidth, codeCapRuler.advanceWidth)
    }
    /// How wide each name is cut to (-1: whole): held under the ceiling, then, where the room is short, the longer
    /// gives way first, down to an even share.
    readonly property var refCuts: {
        const ink1 = menuItem.refInkOf(1)
        const ink2 = menuItem.refInkOf(2)
        const has1 = ink1 !== null
        const has2 = ink2 !== null
        if (!has1 && !has2)
            return [-1, -1]
        let w1 = has1 ? menuItem.refHeld(1) : 0
        let w2 = has2 ? menuItem.refHeld(2) : 0
        const room = menuItem.refRoom < 0 ? Number.MAX_VALUE
                   : Math.max(0, menuItem.refRoom - menuItem.refFixedWidth)
        if (w1 + w2 > room) {
            const small = Math.min(w1, w2)
            if (!has1 || !has2) {
                w1 = has1 ? room : 0
                w2 = has2 ? room : 0
            } else if (2 * small <= room) {
                if (w1 > w2)
                    w1 = room - w2
                else
                    w2 = room - w1
            } else {
                w1 = room / 2
                w2 = room / 2
            }
        }
        return [has1 && w1 < ink1.whole.advanceWidth ? w1 : -1, has2 && w2 < ink2.whole.advanceWidth ? w2 : -1]
    }
    /// Each name as drawn: whole, or as cut (`refCuts`).
    readonly property string refShown: menuItem.refInkOf(1) !== null ? menuItem.refInkOf(1).shown : menuItem.refName
    readonly property string refShown2: menuItem.refInkOf(2) !== null ? menuItem.refInkOf(2).shown : menuItem.refName2
    /// A name was cut: the hover gives the whole line back.
    readonly property bool refCut: menuItem.refCuts[0] >= 0 || menuItem.refCuts[1] >= 0
    /// The sentence's name seats in its own order — a translation may put `%2` first: `{at, name, tint, room, key,
    /// cut}`, `room` the mark's (`refRoom1` / `refRoom2`), `cut` where the name's `…` stands in it (-1: whole).
    readonly property var refSeats: {
        const seats = []
        for (const key of [1, 2]) {
            const at = menuItem.sentence.indexOf("%" + key)
            const ink = menuItem.refInkOf(key)
            if (at < 0 || ink === null)
                continue
            seats.push({ at: at, name: ink.laid.text, tint: ink.color, room: ink.room, key: key, cut: ink.laid.at })
        }
        return seats.sort((a, b) => a.at - b.at)
    }
    /// Those words as rich-text markup, in one label so the line measures and hovers like any row's: the words in the
    /// row's face, each name as code behind its mark's room (`Words.codeMarkup`, `Words.inked`). Rich text, as a name's
    /// face is not one styled text can set — its `<font>` takes `color` and `size` only (Qt's `qquickstyledtext.cpp`) —
    /// and rich text cannot elide, so the names give way first (`refCuts`). Every piece is
    /// escaped: the name is the repository's (a branch called `<b>`), and spaces go as `&nbsp;` because rich text folds
    /// a run of them (`encode::markup`).
    readonly property string refWords: {
        if (menuItem.refSeats.length === 0)
            return ""
        let out = ""
        let from = 0
        for (const seat of menuItem.refSeats) {
            out += menuItem.inked(menuItem.sentence.substring(from, seat.at)) + Words.inked(seat.room)
                 + Words.codeMarkup(seat.name, seat.tint, seat.cut)
            from = seat.at + 2
        }
        return out + menuItem.inked(menuItem.sentence.substring(from))
    }
    /// Where each name begins in the label, its room before it: the words and rooms ahead of it in the row's face, a
    /// name ahead of it in the code face — as the markup lays them (`refRulers`' `head` / `between`, the name's own
    /// `shownRuler`). A name ahead measured in the row's face would set the second mark over that mono name.
    readonly property real refLead1: menuItem.leadOf(1)
    function leadOf(key) {
        const rulers = menuItem.refRulers
        if (rulers === null)
            return 0
        const seats = menuItem.refSeats
        if (seats.length === 0 || seats[0].key === key)
            return rulers.head.advanceWidth
        const first = menuItem.refInkOf(seats[0].key)
        return seats.length > 1 && first !== null
               ? rulers.head.advanceWidth + first.shownRuler.advanceWidth + rulers.between.advanceWidth : 0
    }
    function inked(words) {
        return words.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/ /g, "&nbsp;")
    }

    /// The row's line as the hover gives it back (`tip`) — the chip, the words (the sentence with its names), the code
    /// name, the worktree after them, the far column's branch —, the tag after it left off: no cut takes it. `words`
    /// alone is often nothing (a chip's row: `apply`) or the end of it (`squash` `into parent`).
    readonly property string tipLine: [menuItem.code, menuItem.words, menuItem.codeName, menuItem.trail,
                                       menuItem.sideName].filter(part => part !== "").join(" ")
    /// The row's ask for the window's tooltip (`TipAsk`), for the harness and the tests to read. The names behind
    /// their marks and the one word a mark stands against are the row's own (`tipMarks`, `tipMarkWord`), read off the
    /// row by the seat.
    readonly property alias tip: rowTip
    /// The row has something of its own to say on hover: why it cannot be chosen, or what a cut left out.
    readonly property bool tipWanted: menuItem.saysWhy || itemLabel.cutWords || menuItem.refCut || menuItem.trailCut
                                      || menuItem.sideCut || menuItem.nameCut
    readonly property TipAsk rowTip: TipAsk {
        id: rowTip
        target: menuItem
        // A blocked row's line comes before the elision's: one tooltip, one delay.
        // A title row that opens nothing takes no hover, and asks by its handler (`opensNothing`).
        asked: ((menuItem.opensNothing ? menuItem.handOn : menuItem.hovered) || menuItem.tipForced)
               && (menuItem.tipWanted || rowTip.lead !== "")
        // The whole line, code name included — a cut name is what the hover is there to give back, behind a chip too
        // (`worktree remove`). Nothing under a lead on a row that has nothing of its own to say.
        words: menuItem.saysWhy ? menuItem.blockedWhy : menuItem.leadAlone ? "" : menuItem.tipLine
        lead: menuItem.alertShown ? Words.pressesCancelled : ""
        // Out of the menu, never over its other rows — on the right first, where a sub-menu opens, so a parent menu
        // on the left stays readable.
        rowSide: "right"
    }

    // The marks ahead of the words are built only on the rows that wear them (rules-refs の「行のデリゲートが見せない部品は
    // 消す」): a card builds a row per branch, and a row is a heading, a held row, a row that asks or none of them. Each
    // seat stands at the row's origin unsized, so its mark keeps the row's x and y.
    //
    // The press mark, in the row-head seat (`leadSeat`): the head of the row's words, as tall as their capitals and on
    // their middle (デザイン規約 §アイコンの席 の文頭記号). It carries the row's press count (`holdDrive`), so its Loader
    // stays while a gesture is under way and until the closing asked under the floor has run — a count gone to zero
    // under a hand still has its release, its fill's slide back and the menu's going to answer (`HoldDriver.gesturing`
    // ends at `settle()`, before `landed`): once the Loader has let it go, the handlers on what it loaded no longer run
    // (`tst_lastpress`'s count gone on the floor). It stays too while dropped presses are told (`spoiled`): the count
    // is what says it.
    Loader {
        id: holdSeat
        active: menuItem.holdPresses > 0 || menuItem.gesturing || menuItem.closesAfterFloor || menuItem.spoiled
        sourceComponent: HoldIcon {
            id: rowHold
            // The row runs at the last press; only the menu's going waits out the floor (`closeMenu`).
            readonly property HoldDriver holdDrive: HoldDriver {
                id: holdDrive
                holdPresses: menuItem.holdPresses
                premise: menuItem.premise
                // Last: the seat may go with it.
                onSpoiledChanged: menuItem.spoiled = holdDrive.spoiled
                onFinished: {
                    if (menuItem.menu !== null && menuItem.menu.notePressed !== undefined)
                        menuItem.menu.notePressed(menuItem.word)
                    menuItem.held()
                }
                onLanded: {
                    if (!menuItem.closesAfterFloor)
                        return
                    // Taken before the flag goes, which may take the seat with it.
                    const menu = menuItem.menu
                    menuItem.closesAfterFloor = false
                    menu.dismiss()
                }
            }
            // Centred on the seat, where the `!` and a heading's mark stand.
            x: Math.round((menuItem.leadSeat - rowHold.width) / 2)
            y: WordFace.drawnCapitalTop(menuItem.wordsTop + itemLabel.baselineOffset, rowHold.size, rowHold.height)
            size: itemLabel.font.pixelSize
            progress: menuItem.holdProgress
            presses: menuItem.armedPresses
            tint: menuItem.holdInk
            off: menuItem.holdOff
            visible: menuItem.armedPresses > 0
        }
    }
    // The `!` of a row that asks, sharing the row-head seat with the hold mark — a row is one or the other (`asks`).
    // Ahead of the words it heads them (デザイン規約 §アイコンの席 の文頭記号): drawn to their letters and centred on
    // their capitals' middle, its box their line (`wordsTop`).
    Loader {
        active: menuItem.asks
        sourceComponent: NavIcon {
            x: 0
            y: menuItem.wordsTop
            kind: "bang"
            set: "lead"
            size: itemLabel.font.pixelSize
            wordBase: itemLabel.baselineOffset
            tint: Theme.warning
            // The seat's width, so the `!` stands in its middle as the hold mark does — never sizeless while the menu
            // has no seat yet: a canvas born without a size is never asked to paint once one arrives (`GoneBadge`).
            width: Math.max(Theme.iconSm, menuItem.leadSeat)
            height: itemLabel.height
            // Only on a row that can be pressed; a blocked row says `blockedWhy` instead.
            visible: menuItem.armedPresses <= 0 && !menuItem.blocked
        }
    }
    // Presses just dropped under the hand (`alertShown`): a `!` on the right shoulder of the row's words as drawn
    // (`drawnEnd`) — over a chip's ground, as a toolbar button's stands on its word; on the line's top over words with
    // no chip — half a gap inside the menu's frame: held off its right line. Not off its top line: the paddings stand a
    // row at rest under it, and a row the card scrolls under it takes its `!` along, the list cutting both alike.
    // Worked out by the mark, built only while it stands: on the row, every row of a card would pay for it.
    Loader {
        active: menuItem.alertShown
        sourceComponent: WordShoulderMark {
            id: dropMark
            /// Where the row's words end as drawn, in the row's x — the code name's where the row ends in one; else the
            /// sentence's: the name ending it, the pieces of the words cut (`wordsCut`), or the words' own end; else
            /// the command chip's word — and whether a code ground stands under that end (`WordShoulderMark.bare`).
            readonly property var drawnEnd: {
                const content = menuItem.contentItem
                if (content === null)
                    return { x: 0, ground: false }
                if (codeNameSeat.item !== null)
                    return { x: content.x + codeNameSeat.x + codeNameSeat.item.drawnWidth, ground: true }
                if (menuItem.words === "")
                    return { x: content.x + codeChip.x + codeLabel.x + codeLabel.implicitWidth, ground: true }
                if (wordsCut.item !== null)
                    return { x: wordsCut.x + wordsCut.item.inkWidth, ground: false }
                const seats = menuItem.refSeats
                const last = seats.length > 0 ? seats[seats.length - 1] : null
                const ink = last !== null && last.at + 2 === menuItem.sentence.length
                    ? menuItem.refInkOf(last.key) : null
                if (ink !== null)
                    return { x: content.x + itemLabel.x + ink.lead + ink.shownRuler.advanceWidth, ground: true }
                return { x: content.x + itemLabel.x + itemLabel.leftPadding + Math.ceil(itemLabel.contentWidth),
                         ground: false }
            }
            tint: menuItem.overFill ? Theme.textOnAccent : Theme.warning
            wordEnd: dropMark.drawnEnd.x
            bare: !dropMark.drawnEnd.ground
            wordBaseline: menuItem.wordsTop + itemLabel.baselineOffset
            size: itemLabel.font.pixelSize
            lineTop: dropMark.drawnEnd.ground ? NaN : menuItem.wordsTop
            // The menu's right line's left, past its padding; none outside a menu.
            frameRight: menuItem.menu !== null ? menuItem.width + menuItem.menu.rightPadding - Theme.borderWidth
                                               : Number.POSITIVE_INFINITY
        }
    }
    // A heading's mark, its box at `markX`: a step over the heading's capitals.
    Loader {
        id: headMarkSeat
        active: menuItem.heads && (menuItem.titled || !menuItem.seated)
        sourceComponent: NavIcon {
            x: menuItem.markX
            y: menuItem.wordsTop
            set: "head"
            size: itemLabel.font.pixelSize
            wordBase: itemLabel.baselineOffset
            width: Theme.iconMd
            height: itemLabel.height
            kind: menuItem.heads ? menuItem.markKind : "branch"
            tint: menuItem.greyed ? Theme.textMuted : menuItem.markTint
        }
    }
    // A mark about the row (`headed: false`), in the left menu's seat and drawn the way that seat draws it
    // (`NameCell`), centred on the seat in its mark box, at the row words' scale on their capitals' middle
    // (`set: "lead"`, 規約 §アイコンの席 の ①). A heading's mark is `headMarkSeat`'s, not this one.
    Loader {
        active: menuItem.heads && !menuItem.titled && menuItem.seated
        sourceComponent: NavIcon {
            x: menuItem.seatX - NavColumns.markHang
            y: menuItem.wordsTop
            set: "lead"
            size: itemLabel.font.pixelSize
            wordBase: itemLabel.baselineOffset
            width: NavColumns.markBox
            height: itemLabel.height
            kind: menuItem.heads ? menuItem.markKind : "branch"
            tint: menuItem.greyed ? Theme.textMuted : menuItem.markTint
        }
    }

    contentItem: RowLayout {
        // Steps are written on the items: the code name takes a word's step (`markWordGap`), not the `spaceSm`
        // between two things the row says, and a shared spacing could not tell them apart.
        spacing: 0
        // The chip takes the menu's shared chip column (never less than its glyphs), so every row's words start on one
        // x; its tint hangs outside the glyphs into the padding and the gap (デザイン規約 §git 用語のコード表記).
        Item {
            id: codeChip
            /// The step to the words after it, and what the row bids for it (`besideWords`).
            readonly property real step: Theme.spaceSm
            readonly property real bid: menuItem.code !== "" ? Math.ceil(codeChip.implicitWidth) + codeChip.step : 0
            visible: menuItem.code !== ""
            // An invisible item leaves the layout margin and all, so the step on it goes with it.
            Layout.rightMargin: codeChip.step
            implicitWidth: {
                const own = codeLabel.implicitWidth
                if (!menuItem.menu)
                    return own
                const col = menuItem.menu.codeColW
                return col !== undefined ? Math.max(col, own) : own
            }
            implicitHeight: codeLabel.implicitHeight
            // On the word's own width in every row: the column's spare stays bare. Built on a row with a chip; the
            // loader stands at the chip's head, so the ground keeps the chip's coordinates.
            Loader {
                active: menuItem.code !== ""
                sourceComponent: CodeGround {
                    wordStart: codeLabel.x
                    wordEnd: codeLabel.x + codeLabel.width
                    // Height off the glyph size and place off the baseline, not the label: the mono line box differs
                    // per OS and stands taller than the UI-family sentence (デザイン規約 §git 用語のコード表記).
                    wordBaseline: codeLabel.y + codeLabel.baselineOffset
                    size: codeLabel.font.pixelSize
                }
            }
            PlainTextLabel {
                id: codeLabel
                anchors.left: parent.left
                y: menuItem.wordsBase - codeChip.y - codeLabel.baselineOffset
                text: menuItem.code
                // A command's face: `push --delete` one word on one ground (`WordFace.commandFont`).
                font: WordFace.commandFont(menuItem.font.pixelSize, Font.Normal)
                color: menuItem.wordColor
            }
        }
        Label {
            id: itemLabel
            // The width goes to the code name where there is one; these words are the fixed part before it.
            Layout.fillWidth: !menuItem.codesName
            // A name for words is drawn no further than the name ceiling, however wide another row makes the card.
            Layout.maximumWidth: menuItem.textNames ? Math.ceil(nameCapRuler.advanceWidth) + itemLabel.rightPadding
                                                    : Number.POSITIVE_INFINITY
            // `words` stays the plain sentence either way: the tooltip and accessibility read that.
            text: menuItem.refWords !== "" ? menuItem.refWords : menuItem.words
            // Written out: a group `font:` assignment and `font.weight` on one Label fail to load ("already assigned").
            font.family: Theme.uiFamily
            font.pixelSize: menuItem.font.pixelSize
            // Pinned: rows carry text nobody here chose (a branch called `<b>`), and AutoText guesses at markup. The
            // one markup line is `refWords`, escaped on the way in.
            textFormat: menuItem.refWords !== "" ? Text.RichText : Text.PlainText
            // The row's words start at its words' column whatever letter they open with, a name's written right to left
            // included.
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            // Clear of the card's arrow (`arrow`) at the right edge (the note, when there is one, sits last instead).
            rightPadding: !noteLabel.visible && menuItem.subMenu && menuItem.arrow
                          ? menuItem.arrow.width + Theme.spaceXs : 0
            // A heading takes the sidebar section band's weight, not its ink: a row that opens a card to its right —
            // title row or folder row — is never drawn darker than the rows beside it, in the same `textPrimary`
            // (user decision — ask before changing). The left menu's own folded headings and folder rows (∨) stay
            // `textSecondary`.
            font.weight: menuItem.titled ? Theme.fontWeightStrong : menuItem.font.weight
            // Unseen while the words are cut: the label keeps the whole words for every width read off it, and the cut
            // is drawn over it with the cut mark (`wordsCut`). By its opacity, not a clear colour: an emoji keeps its
            // own colours whatever the text's, and would stand under the cut words a piece off its own.
            color: menuItem.wordColor
            opacity: itemLabel.cutWords ? 0 : 1
            /// Plain words wider than the label's room, cut: a name in its middle (`textNames`), words at their end.
            /// A row of `refWords` is never cut here: its names give way first (`refCuts`). The label's own
            /// `implicitWidth` is the whole words, whatever room it is given.
            readonly property bool cutWords: menuItem.refWords === "" && itemLabel.implicitWidth > itemLabel.width + 0.5
            TextMetrics {
                id: refSpace
                font: itemLabel.font
                text: "\u00a0"
            }
            // The name ceiling: in the row's face for words that are one name (`textNames`), in the code face for the
            // names set as code — each laid out only on a row that reads it.
            TextMetrics {
                id: nameCapRuler
                font: itemLabel.font
                text: menuItem.textNames ? "n".repeat(Theme.nameMaxChars) : ""
            }
            TextMetrics {
                id: codeCapRuler
                font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                text: menuItem.sentence !== "" || menuItem.codesName ? "n".repeat(Theme.nameMaxChars) : ""
            }
            // A name's bid beside words: as many characters as the graph's chip keeps (`Metrics.labelColChars`), in
            // the code face the names are set in.
            TextMetrics {
                id: codeBidRuler
                font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                text: !menuItem.growsForText || menuItem.codesName ? "n".repeat(Metrics.labelColChars) : ""
            }
            // The names' rulers, marks and code grounds, built on a row whose words hold a name (`sentence`). Under
            // the words: a ground lies beneath the name it holds, and a mark stands in a room the words leave it.
            Loader {
                id: refInk
                anchors.fill: parent
                z: -1
                active: menuItem.sentence !== ""
                sourceComponent: Item {
                    /// The rulers the row's readings take the sentence's measure with (`refRulers`), and each name the
                    /// sentence seats (`refInkOf`).
                    readonly property TextMetrics head: refHead
                    readonly property TextMetrics between: refBetween
                    readonly property TextMetrics fixed: refFixedRuler
                    readonly property FontMetrics code: codeFace
                    readonly property Item name1: refName1Seat.item
                    readonly property Item name2: refName2Seat.item
                    /// The markup ahead of the names in the row's face (`leadOf`): the words and room before the first,
                    /// and the words and room between it and the second.
                    TextMetrics {
                        id: refHead
                        font: itemLabel.font
                        text: menuItem.refSeats.length > 0
                              ? menuItem.sentence.substring(0, menuItem.refSeats[0].at) + menuItem.refSeats[0].room
                              : ""
                    }
                    TextMetrics {
                        id: refBetween
                        font: itemLabel.font
                        text: menuItem.refSeats.length > 1
                              ? menuItem.sentence.substring(menuItem.refSeats[0].at + 2, menuItem.refSeats[1].at)
                                + menuItem.refSeats[1].room : ""
                    }
                    /// The code face at the row's size, for where a name's ink ends (`CodeGround`).
                    FontMetrics {
                        id: codeFace
                        font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                    }
                    TextMetrics {
                        id: refFixedRuler
                        font: itemLabel.font
                        text: menuItem.sentence.replace("%1", menuItem.refRoom1).replace("%2", menuItem.refRoom2)
                    }
                    // Each name, from one definition (`refNameInk`), built only for a seat the sentence has.
                    Loader {
                        id: refName1Seat
                        /// The seat it fills: `%1`.
                        readonly property int key: 1
                        anchors.fill: parent
                        active: menuItem.sentence.indexOf("%1") >= 0
                        sourceComponent: refNameInk
                    }
                    Loader {
                        id: refName2Seat
                        /// The seat it fills: `%2`.
                        readonly property int key: 2
                        anchors.fill: parent
                        active: menuItem.sentence.indexOf("%2") >= 0
                        sourceComponent: refNameInk
                    }
                    // One name the sentence seats, at its loader's `key`: in the code face whole, as cut (`refCuts`),
                    // as drawn (`leadOf`, the ground) and a cut name's head (the cut mark's x) — **whole and cut on two
                    // rulers**: a `TextMetrics` signals one change for all it answers, so a cut read back off the
                    // ruler it writes reads its own answer and loops. Then its code ground, off the name as the markup
                    // lays it: its room's head where it wears a mark, and the cut mark where it was cut at its end
                    // (`CodeGround`); its mark, in the middle of the room the markup opened in front of it: a sign on
                    // the name, its box the words' line (デザイン規約 §アイコンの席 の修飾), so a card's marks share one
                    // upright axis (§メニュー); and a cut name's mark, over its clear `…` (`Words.codeMarkup`) in that
                    // glyph's face, so in its room, on the row's baseline in the name's ink. In the name's own colour,
                    // mark and cut — a remote's at its end. Its ground and marks go where the words are cut before it.
                    Component {
                        id: refNameInk
                        Item {
                            id: nameInk
                            readonly property int key: nameInk.parent !== null ? nameInk.parent.key : 0
                            readonly property string name: nameInk.key === 1 ? menuItem.refName : menuItem.refName2
                            readonly property string mark: nameInk.key === 1 ? menuItem.refMark : menuItem.refMark2
                            readonly property color color: nameInk.key === 1 ? menuItem.refColor : menuItem.refColor2
                            /// The room the markup opens in front of the name for its mark (`refRoom1` / `refRoom2`).
                            readonly property string room: nameInk.key === 1 ? menuItem.refRoom1 : menuItem.refRoom2
                            /// The width it is cut to, -1 whole (`refCuts`); the name as drawn; where its `…` stands
                            /// in that (-1: whole).
                            readonly property real cutWidth: menuItem.refCuts[nameInk.key - 1]
                            readonly property string shown: nameInk.cutWidth < 0 ? nameInk.name : cutRuler.elidedText
                            readonly property int cutAt: nameInk.cutWidth < 0 ? -1
                                                         : WordFace.cutPoint(nameInk.name, nameInk.shown)
                            /// The name as the markup holds it, and where its `…` stands in that and from the name's
                            /// left edge: one holding a letter written right to left between the marks that part it
                            /// from the words round it — the row's words are read from the left, whatever letter the
                            /// name opens with — and cut in a run of its own direction (`Bidi.turnedLine`).
                            readonly property var laid: Bidi.rightToLeft.test(nameInk.shown)
                                ? Bidi.turnedLine(cutHead.font, nameInk.shown, nameInk.cutAt, true)
                                : { text: nameInk.shown, at: nameInk.cutAt, left: cutHead.advanceWidth }
                            /// Where it begins in the label, its room before it (`leadOf`), and whether the label's
                            /// room reaches it.
                            readonly property real lead: menuItem.leadOf(nameInk.key)
                            readonly property bool reached: nameInk.lead < itemLabel.width - itemLabel.rightPadding
                            readonly property TextMetrics whole: wholeRuler
                            readonly property TextMetrics shownRuler: shownCode
                            anchors.fill: parent
                            TextMetrics {
                                id: wholeRuler
                                font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                                text: nameInk.name
                            }
                            TextMetrics {
                                id: cutRuler
                                font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                                text: nameInk.name
                                elide: WordFace.nameElide(nameInk.mark)
                                elideWidth: Math.max(0, nameInk.cutWidth)
                            }
                            TextMetrics {
                                id: shownCode
                                font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                                text: nameInk.shown
                            }
                            TextMetrics {
                                id: cutHead
                                font: WordFace.nameFont(itemLabel.font.pixelSize, Font.Normal)
                                text: nameInk.cutAt >= 0 ? nameInk.shown.substring(0, nameInk.cutAt) : ""
                            }
                            CodeGround {
                                visible: nameInk.shown !== "" && nameInk.reached
                                wordStart: nameInk.lead
                                wordEnd: nameInk.lead + shownCode.advanceWidth
                                seatStart: nameInk.room !== "" ? nameInk.lead - menuItem.refCell : NaN
                                name: nameInk.shown
                                face: codeFace
                                cutMarkAt: nameInk.cutAt === nameInk.shown.length - 1 ? nameCutMark.x : NaN
                                cutRuler: nameCutMark.ruler
                                wordBaseline: itemLabel.baselineOffset
                                size: itemLabel.font.pixelSize
                            }
                            NavIcon {
                                id: nameMark
                                visible: nameInk.room !== "" && nameInk.reached
                                x: Math.round(nameInk.lead - menuItem.refCell)
                                y: 0
                                width: menuItem.refCell
                                height: itemLabel.height
                                set: "sign"
                                size: itemLabel.font.pixelSize
                                wordBase: itemLabel.baselineOffset
                                nameAir: WordFace.nameAir(codeFace, nameInk.shown)
                                kind: nameInk.mark !== "" ? nameInk.mark : "branch"
                                tint: nameMark.inkBeside(nameInk.color)
                            }
                            CutMark {
                                id: nameCutMark
                                visible: nameInk.cutAt >= 0 && nameInk.reached
                                x: nameInk.lead + (nameInk.cutAt >= 0 ? nameInk.laid.left : 0)
                                y: itemLabel.baselineOffset - baselineOffset
                                font: codeFace.font
                                color: nameInk.color
                            }
                        }
                    }
                }
            }
        }
        // `nameMark` + `codeName`: the name as code, its mark on the same ground in the middle of the room a sentence
        // opens (`refCell`), so a card's names start on one x and its marks stand on one axis (デザイン規約 §メニュー);
        // with no mark, the name alone. A word's step after the row's words; with none, where the words would start
        // (`markWordGap`). Built on a row that ends in one.
        Loader {
            id: codeNameSeat
            /// What the row bids for it (`besideWords`): its step, and the name as data — at most the graph chip's
            /// characters, eliding past them (デザイン規約 §メニュー) — the name ceiling where it is the row's one name.
            readonly property real bid: codeNameSeat.item !== null
                ? menuItem.markWordGap
                  + Math.ceil(codeNameSeat.item.markRoom
                              + Math.min(codeNameSeat.item.wantWidth - codeNameSeat.item.markRoom,
                                         menuItem.textNames ? Math.ceil(codeCapRuler.advanceWidth)
                                                            : Math.ceil(codeBidRuler.advanceWidth))) : 0
            active: menuItem.codesName
            visible: menuItem.codesName
            Layout.fillWidth: menuItem.codesName
            Layout.leftMargin: menuItem.codesName ? menuItem.markWordGap : 0
            // Bid at the graph chip's characters — the name ceiling where it is the row's one name (`besideWords`) —
            // drawn as far as the card lets it, up to the name ceiling, and cut to what it is given.
            Layout.maximumWidth: codeNameSeat.item !== null
                                 ? codeNameSeat.item.markRoom + Math.ceil(codeCapRuler.advanceWidth) : 0
            Layout.preferredHeight: codeNameSeat.implicitHeight
            sourceComponent: CodeChip {
                id: codeNameChip
                spells: "name"
                // On the words' baseline (`wordsBase`), not centred on its own box.
                y: menuItem.wordsBase - codeNameSeat.y - codeNameChip.baselineOffset
                cutToWidth: true
                word: menuItem.codeName
                mark: menuItem.nameMark
                markCell: menuItem.refCell
                size: menuItem.font.pixelSize
                tint: menuItem.codeNameColor
            }
        }
        // The run's spare width, at its end: a row with room past the name's ceiling hands none of it out in front of
        // the name. Without it the RowLayout hands part of that room out before the name, which moves 2px right
        // (`tst_codenames`).
        Item {
            visible: menuItem.codesName
            Layout.fillWidth: true
        }
        // `sideName`, pushed to the right end by the words — or the code name's spare width — taking the rest, a
        // column's step off them: at a word's step the two read as one run. A branch, so as code behind the branch mark
        // (デザイン規約 §ref の種別「文の中の名前」), a step down with the column (`Words.nameInk`, `textSecondary` —
        // user decision; the left menu's own WORKTREES column stays words); held under the name ceiling and cut in the
        // middle past it (`sideCut`). Built on a row that has one.
        Loader {
            id: sideSeat
            /// The column's step off the words, and what the row bids for it (`besideWords`).
            readonly property real step: Theme.spaceLg
            readonly property real bid: menuItem.sideName !== "" ? Math.ceil(menuItem.sideWidth) + sideSeat.step : 0
            active: menuItem.sideName !== ""
            visible: menuItem.sideName !== ""
            Layout.leftMargin: sideSeat.step
            Layout.alignment: Qt.AlignVCenter
            Layout.preferredWidth: menuItem.sideWidth
            Layout.preferredHeight: sideSeat.implicitHeight
            sourceComponent: CodeChip {
                id: sideChip
                spells: "name"
                /// The name ceiling in the chip's face (`sideWidth`).
                readonly property real ceilingWidth: Math.ceil(sideCapRuler.advanceWidth)
                cutToWidth: true
                word: menuItem.sideName
                mark: "branch"
                size: Theme.fontSm
                tint: Words.nameInk(menuItem.greyed ? menuItem.wordColor : Theme.textSecondary)
                TextMetrics {
                    id: sideCapRuler
                    font: WordFace.nameFont(sideChip.size, Font.Normal)
                    text: "n".repeat(Theme.nameMaxChars)
                }
            }
        }
        // Ahead / behind, in the left menu's seat and order (`NavRowBody`'s `trackSeat`). Built on a row that has a
        // count to say.
        Loader {
            id: trackSeat
            /// The step off what stands before it, and what the row bids for it (`besideWords`).
            readonly property real step: Theme.spaceSm
            readonly property real bid: menuItem.tracked ? Math.ceil(trackSeat.implicitWidth) + trackSeat.step : 0
            active: menuItem.tracked
            visible: menuItem.tracked
            Layout.leftMargin: trackSeat.step
            Layout.alignment: Qt.AlignVCenter
            sourceComponent: HeadTrack {
                counts: menuItem.counts
            }
        }
        // …and the badge after it, as the left menu's row ends (`NavRowBody`'s `remoteSeat`). Built on a row that
        // wears one.
        Loader {
            id: badgeSeat
            /// The step off what stands before it, and what the row bids for it (`besideWords`).
            readonly property real step: Theme.spaceXs
            readonly property real bid: menuItem.badged ? Math.ceil(badgeSeat.implicitWidth) + badgeSeat.step : 0
            active: menuItem.badged
            visible: menuItem.badged
            Layout.leftMargin: badgeSeat.step
            Layout.alignment: Qt.AlignVCenter
            Layout.preferredHeight: Theme.iconSm
            sourceComponent: GoneBadge {
                size: itemLabel.font.pixelSize
                wordBase: itemLabel.y + itemLabel.baselineOffset - badgeSeat.y
                pullRequest: menuItem.badgePr
                gone: menuItem.badgeGone
            }
        }
        // `trail`: the tree mark and folder as one run, the tab's own (`TabTreeMark`) — the mark a sign on the
        // folder's name (デザイン規約 §アイコンの席 の修飾). Built on a row that has one.
        Loader {
            id: trailSeat
            /// What the row bids for it (`besideWords`): its run as capped, no step — the run holds its own.
            readonly property real bid: trailSeat.item !== null ? Math.ceil(trailSeat.item.cappedWidth) : 0
            active: menuItem.trail !== ""
            visible: menuItem.trail !== ""
            Layout.preferredWidth: trailSeat.item !== null ? trailSeat.item.cappedWidth : 0
            Layout.preferredHeight: trailSeat.implicitHeight
            sourceComponent: TabTreeMark {
                name: menuItem.trail
                gap: Theme.spaceXs
            }
        }
        PlainTextLabel {
            id: noteLabel
            /// The row's own step, for the same reason the chip's is on the chip, and what the row bids for the note
            /// (`besideWords`).
            readonly property real step: Theme.spaceSm
            readonly property real bid: menuItem.tag !== "" ? Math.ceil(noteLabel.implicitWidth) + noteLabel.step : 0
            visible: menuItem.tag !== ""
            Layout.leftMargin: noteLabel.step
            text: menuItem.tag
            verticalAlignment: Text.AlignVCenter
            rightPadding: menuItem.subMenu && menuItem.arrow ? menuItem.arrow.width + Theme.spaceXs : 0
            color: menuItem.noteColor
            font.pixelSize: Theme.fontSm
        }
    }
    // The words cut over their label (`cutWords`), with the cut mark (`CutName`, closed up): beside the label, not in
    // it, as the label's opacity would take them too.
    Loader {
        id: wordsCut
        active: itemLabel.cutWords
        x: menuItem.contentItem.x + itemLabel.x + itemLabel.leftPadding
        y: menuItem.contentItem.y + itemLabel.y
        width: itemLabel.width - itemLabel.leftPadding - itemLabel.rightPadding
        height: itemLabel.height
        sourceComponent: CutName {
            closed: true
            cutAt: menuItem.textNames ? "middle" : "end"
            text: menuItem.words
            color: menuItem.wordColor
            pixelSize: itemLabel.font.pixelSize
            weight: itemLabel.font.weight
        }
    }

    // A row that opens a card ends in `>` (user decision — ask before changing): `chevron` as drawn, never a filled
    // triangle — the mark the left menu's fold and `AppCombo` turn down, with the same meaning, "opening shows what is
    // inside" (規約 §QML 実装ルール「1 つの印は 1 つの意味しか持たない」). A mark standing apart from words
    // (§アイコンの席 ④): `iconSm`, `textSecondary` (`textMuted` when greyed), centred on the row. Its ink ends where the
    // right-set words of other rows end (a note, a track): on the right padding (user decision). The item is the mark's
    // ink and nothing more, so the words of such a row stop a word's step short of the ink (user decision), as a
    // heading's start one past its mark's (デザイン規約 §余白「印が自分で持っている余白は、隣の詰めに数える」) — where
    // that row is a card's widest, the card's width is measured off it, and its two sides mirror (edge → mark → words /
    // words → `>` → edge).
    // The mark is built only on the rows that wear it (rules-refs の「行のデリゲートが見せない部品は消す」): a card builds a
    // row per branch.
    arrow: Item {
        x: menuItem.width - width - menuItem.rightPadding
        y: (menuItem.height - height) / 2
        width: arrowSeat.item ? arrowSeat.item.inkWidth : 0
        height: Theme.iconSm
        Loader {
            id: arrowSeat
            active: menuItem.subMenu !== null
            x: parent.width - (arrowSeat.item ? arrowSeat.item.inkRight : 0)
            anchors.verticalCenter: parent.verticalCenter
            sourceComponent: NavIcon {
                width: Theme.iconSm
                height: Theme.iconSm
                kind: "chevron"
                tint: menuItem.greyed ? Theme.textMuted : Theme.textSecondary
            }
        }
    }

    background: Rectangle {
        radius: Theme.radiusSm
        // Every row hovers to the same wash, held rows included (デザイン規約 §メニュー).
        color: menuItem.highlighted ? Theme.bgHover : "transparent"
        // Out over the card's side padding to its frame, so the mark at the row's edge has as much fill on its left as
        // its word's step gives it on its right (デザイン規約 §回数押し). Built with the press count (`holdSeat`), in an
        // item the seat sizes to the row: the fill sizes itself off its parent, and a seat sizes what it loads.
        Loader {
            anchors.fill: parent
            active: menuItem.holdDrive !== null
            sourceComponent: Item {
                HoldFill {
                    progress: menuItem.holdProgress
                    tone: menuItem.holdTone
                    dimmed: menuItem.holdDrive !== null && menuItem.holdDrive.dimmed
                    bleed: menuItem.menu !== null ? menuItem.menu.leftPadding - Theme.borderWidth : 0
                    kept: menuItem.holdDrive !== null ? menuItem.holdDrive.spoilKept : 0
                    sweep: menuItem.holdDrive !== null ? menuItem.holdDrive.spoilSweep : 0
                    sweepFade: menuItem.holdDrive !== null ? menuItem.holdDrive.spoilSweepFade : 0
                }
            }
        }
        // Under the hand, a heading is underlined in its mark's colour across the row, at its foot: the wash says
        // where the hand is, the line what is about to open. Headings only — a mark about the row names no card.
        Rectangle {
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            height: Theme.borderWidth
            visible: menuItem.titled && (menuItem.hovered || menuItem.highlighted)
            color: menuItem.greyed ? Theme.textMuted : menuItem.markTint
        }
    }

    // Every entry below reaches the press count only where the row has one (`holdDrive`): a row with no presses has
    // no gesture to count, end or take back.
    Connections {
        target: menuItem.menu
        // Whoever closed the menu, the row's completion went with it, and what a drop said: the menu raised next stands
        // on what is there then.
        function onAboutToHide() {
            menuItem.closesAfterFloor = false
            const drive = menuItem.holdDrive
            if (drive === null)
                return
            // Either can take the seat with the driver: settled under a telling, which keeps it, and that let go last.
            const told = drive.spoiled
            drive.settle()
            if (told)
                drive.unspoil()
        }
    }
    // The hand left the row part way through its presses: back to zero (`HoldDriver.hoverEnded`, which a finger's lift
    // is not).
    onHoveredChanged: if (!menuItem.hovered && menuItem.holdDrive !== null) menuItem.holdDrive.hoverEnded()
    // Takes the press before the MenuItem can emit `triggered`, which would run the row and close the menu on the
    // first press. It accepts no hover, so the row still highlights like any other.
    MouseArea {
        id: rowPress
        anchors.fill: parent
        // A blocked row takes the press and drops it, or the row underneath would run and close the menu.
        // `armedPresses`, not the live count: disabling the area mid-gesture would lose the release.
        enabled: menuItem.blocked || (menuItem.armedPresses > 0 && menuItem.enabled)
        onPressed: if (!menuItem.blocked && menuItem.holdDrive !== null) menuItem.holdDrive.begin(rowPress)
        onReleased: if (menuItem.holdDrive !== null) menuItem.holdDrive.letUp()
        onCanceled: if (menuItem.holdDrive !== null) menuItem.holdDrive.letUp()
        // Dragged off the row: as the hand leaving it, judged on the press's way against the row as it stood when
        // pressed (`HoldDriver.moved`).
        onPositionChanged: if (menuItem.holdDrive !== null) menuItem.holdDrive.moved()
    }
    // Keyboard: press Space or Enter on the row, as many times (デザイン規約 §回数押し). Accepting the key keeps the
    // menu from triggering the row outright.
    Keys.onPressed: event => {
        // A blocked row takes the key that would run it and drops it — the keys that stand in for a press
        // (`HoldDriver.holdKey`), asked here of a row with no press count too.
        if (menuItem.blocked) {
            event.accepted = event.key === Qt.Key_Space || event.key === Qt.Key_Return || event.key === Qt.Key_Enter
                             || (menuItem.opensNothing && event.key === Qt.Key_Right)
            return
        }
        if (menuItem.holdDrive !== null)
            menuItem.holdDrive.pressKey(event)
    }
    Keys.onReleased: event => {
        if (menuItem.holdDrive !== null)
            menuItem.holdDrive.releaseKey(event)
    }
    // A key let go after the focus has moved is answered somewhere else (`HoldDriver.focusLost`).
    onActiveFocusChanged: if (!menuItem.activeFocus && menuItem.holdDrive !== null) menuItem.holdDrive.focusLost()

    HoverHandler {
        id: rowHand
    }
}
