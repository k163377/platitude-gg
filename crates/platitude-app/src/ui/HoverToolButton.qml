import QtQuick
import QtQuick.Controls.Fusion
import platitude.ui
import platitude.ui.input
import platitude.ui.words

// ToolButton wearing the flat hover wash as its `background`, in place of Fusion's ButtonPanel (デザイン規約
// §QML 実装ルール): Fusion's `ToolButton` puts the panel up on hover / down / checked, and `bgHover` laid over it is no
// flat wash; laid as a child, the wash would sit over the `contentItem`'s mark. The background keeps the panel's
// implicit 20, so no button changes size by being flattened. A state of two is told by the mark alone, its tint and
// its shape (規約 §暗く落とした段, `NavEye`'s `eye-off`).
//
// Disabled, it still takes hover (it says `hoverEnabled: true`) and `TipAsk.asked` reads only `tip`, `tipLead` and
// `lit`: a button is silenced while it cannot be pressed by an empty `tip` and `tipLead` — `BandFetchButton`'s tip is
// that shape (headless: the `fetch-tip` pair), `ActionButton`'s lead too. When to be silent and when to say why: 規約
// §無効.
//
// Its words are `words`, drawn here as written; Qt's `text` holds the access key alone (`Words.keyMark`), and this
// root is its one writer (rules-refs/app-ui.md の `&` の行).
ToolButton {
    id: hoverToolButtonSelf
    /// What the button says, drawn and read out as written — a name's `&` included. A face of the caller's own may
    /// draw it (a chip). A button whose face is a mark has none: it is named where it is placed.
    property string words: ""
    /// The letter or digit Alt + it presses the button with; empty for none. Written as a literal where the button is
    /// placed, never made from its words.
    property string accessKey: ""
    /// One press would run what the button does. A button that can be pressed without running — a wait, a count of
    /// presses (`ActionButton`) — says false meanwhile, and the key goes with it: Qt's key clicks past the gates a
    /// press goes through.
    property bool pressRuns: true
    /// The key Qt is handed: `accessKey` while one press would run, and never on a button that toggles — Qt hands the
    /// key to `trigger()`, which clicks without toggling (`QQuickAbstractButton::event`).
    readonly property string liveKey: hoverToolButtonSelf.enabled && hoverToolButtonSelf.pressRuns
                                      && !hoverToolButtonSelf.checkable ? hoverToolButtonSelf.accessKey : ""
    /// Zero on controls that fill a band or cell edge to edge, beside square washes.
    property real washRadius: Theme.radiusSm
    /// The wash, for a caller whose own `background` replaces this one whole and must paint it itself — one that does
    /// not is a button that answers the pointer with nothing. Pressed has its own step: with no panel under it,
    /// dropping the wash on press would answer a held finger with nothing.
    readonly property color washColor:
        !hoverToolButtonSelf.enabled ? "transparent"
        : hoverToolButtonSelf.down ? Theme.bgPressed
        : hoverToolButtonSelf.lit || hoverToolButtonSelf.visualFocus || hoverToolButtonSelf.standing ? Theme.bgHover
        : "transparent"
    /// What this button opened is standing: the wash stays, so the card still hangs off something lit (as
    /// `AppMenuButton`'s does).
    property bool standing: false

    /// Headless stand-in for the pointer; read only through `lit` (by `washColor` and the tip's `asked`, where
    /// `hovered` would be read), so a run lights what a hand lights. The one way a tooltip's words can be photographed:
    /// `fetch-hover <failures>`, `push-hover`; `publish-tip` the same through `AskBar.pointedAt`.
    property bool pointedAt: false
    /// A hand is on this button: a real hover (not the offscreen cursor parked in the corner — `Hand.away`) or the
    /// stand-in.
    readonly property bool lit:
        (hoverToolButtonSelf.hovered && !Hand.away) || hoverToolButtonSelf.pointedAt
    /// Automation: the tip is actually up (after `tipDelayMs`), not merely asked for — the window's box standing on
    /// this button (`TipAsk.shown`), not a tip string being there (`TopBar.fetchTipShown`).
    readonly property bool tipShown: buttonTip.shown

    // Said out loud: a `Control`'s default (the theme's `useHoverEffects` hint) is false offscreen, while the rows' and
    // cells' `HoverHandler`s ask no hint — unsaid, only one of the two in a band answers the hand.
    hoverEnabled: true
    text: Words.keyMark(hoverToolButtonSelf.liveKey)
    // Said, so Qt does not name the button after `text` (the key's letter alone). A mark's button writes its name over
    // this where it is placed, held in every state (rules-refs/app-ui.md「ボタンは名前を持つ」).
    Accessible.name: hoverToolButtonSelf.words

    /// The one thing the face had no room to say (デザイン規約 §hover のツールチップ); empty shows none.
    property string tip: ""
    /// A line said over `tip` for something that just happened to the button (`TipAsk.lead`).
    property string tipLead: ""
    /// A word inside `tip` that is a place to go, and the name the page answers for it (`RepoPage.tipLinkAsked`).
    /// `tip` stays plain text (git-printed names can hold `<`); the window's tip draws this word as the anchor.
    property string tipPlace: ""
    property string tipHref: ""
    /// Whether a hand on it asks for the tip. A part of a row that reads its hand by place (`NavItemDelegate`) says
    /// false while that hand is not on the row: Qt's own hover goes through what stands over the row and takes none
    /// (`HeadPinRow`).
    property bool asksTip: true

    readonly property TipAsk buttonTip: TipAsk {
        id: buttonTip
        target: hoverToolButtonSelf
        asked: (hoverToolButtonSelf.tip !== "" || hoverToolButtonSelf.tipLead !== "") && hoverToolButtonSelf.lit
               && hoverToolButtonSelf.asksTip
        words: hoverToolButtonSelf.tip
        lead: hoverToolButtonSelf.tipLead
        place: hoverToolButtonSelf.tipPlace
        href: hoverToolButtonSelf.tipHref
    }

    // Let go off screen (デザイン規約 §矢印で履歴を辿る「画面から退いたペインはキーボードを手放す」): a press leaves the
    // keyboard on the button, and Qt keeps active focus on an item it made invisible — a `✕` that took its pane away
    // would go on hearing Space and Enter, and press again. Net: `tst_recoverpane`.
    onVisibleChanged: {
        if (!hoverToolButtonSelf.visible)
            hoverToolButtonSelf.focus = false
    }

    background: Rectangle {
        implicitWidth: Theme.iconLg
        implicitHeight: Theme.iconLg
        radius: hoverToolButtonSelf.washRadius
        color: hoverToolButtonSelf.washColor
    }
    // The words centred in the button's font and `buttonText`, as Fusion's `IconLabel` lays a button's text alone, but
    // drawn as written — the style's label reads `&` as the key's mark — and whole: no button is narrower than its
    // words, where the style's label cuts them at the end. A button with a mark brings its own.
    contentItem: PlainTextLabel {
        text: hoverToolButtonSelf.words
        font: hoverToolButtonSelf.font
        color: hoverToolButtonSelf.palette.buttonText
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
