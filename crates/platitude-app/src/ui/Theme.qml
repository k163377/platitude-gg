// Design tokens — the values, and beside each one the reason it is that value. デザイン規約.md says which token a
// place uses; its 値 cells are generated from here (`cargo xtask docs --sync`).
//
// The set is complete on purpose: a token no code uses yet still belongs here.
//
// Three tiers, in this order (規約 §トークンの三層).
pragma Singleton

import QtQuick

QtObject {
    // ================================================================
    // 1. 基礎(全ページ共通)
    // ================================================================

    // ---- colors: backgrounds ----
    readonly property color bgBase: "#020617"
    readonly property color bgSurface: "#020617"
    readonly property color bgElevated: "#0F172A"
    // The operation panel, a second row of chrome that has to read as one. Halfway between `bgElevated` and
    // `borderSubtle`: a whole step up makes it the brightest wide surface in the window, louder than every graph row.
    readonly property color bgRaised: "#17202F"
    readonly property color bgSelected: "#172554"
    readonly property color bgHover: "#14FFFFFF"
    readonly property color bgPressed: "#1FFFFFFF"

    // ---- colors: borders ----
    readonly property color borderSubtle: "#1E293B"
    readonly property color borderDefault: "#334155"
    readonly property color borderStrong: "#475569"
    readonly property color borderFocus: "#3B82F6"

    // ---- colors: scroll bar (the style's own bar — thumb ink, drawn over the content) ----
    // One ink, landing on palette steps over `bgSurface` (デザイン規約 §スクロールバー). Fusion draws the thumb at
    // `opacity 0.75`, so the effective alpha is 0.75 of the one here (and the idle bar a further 3/10 of that).
    readonly property color scrollBarThumb: "#867D9CB4"
    readonly property color scrollBarThumbHeld: "#B47D9CB4"

    // ---- colors: text ----
    readonly property color textPrimary: "#E2E8F0"
    readonly property color textSecondary: "#94A3B8"
    readonly property color textMuted: "#64748B"
    readonly property color textOnAccent: "#FFFFFF"
    readonly property color textLink: "#60A5FA"

    // ---- colors: accent ----
    readonly property color accent: "#3B82F6"
    readonly property color accentHover: "#60A5FA"
    readonly property color accentPressed: "#2563EB"
    readonly property color accentMuted: "#172554"

    // ---- colors: states ----
    // Told apart by "does it reach past me / is it stuck" -- see デザイン規約 §状態.
    readonly property color success: "#16A34A"
    readonly property color warning: "#D97706"
    readonly property color danger: "#EF4444"

    // ---- colors: dimmed (state, hue kept) ----
    // Two steps down each source's Tailwind ramp. Frames, icons and marks only, and one to a place
    // (デザイン規約 §暗く落とした段).
    readonly property color accentDim: "#1D4ED8"
    readonly property color refTagDim: "#A21CAF"
    readonly property color successDim: "#166534"
    readonly property color warningDim: "#92400E"
    readonly property color dangerDim: "#B91C1C"

    // ---- typography ----
    readonly property int fontSm: 12
    readonly property int fontSmLine: 16
    readonly property int fontMd: 14
    readonly property int fontMdLine: 20
    // Off the ramp on purpose: the size editors set source at (IntelliJ's default, JetBrains Mono 13). Not `fontLg`
    // (user decision — ask before changing): 16 stands 3px over the 12–14 UI round it, and Japanese text set full-width
    // at that size reads heavy.
    readonly property int fontCode: 13
    // Off the ramp, for the graph row's ref chip only (デザイン規約 §タイポグラフィ): `fontSm` reads as meta, and
    // `fontMd` stands level with the subject.
    readonly property int fontChip: 13
    readonly property int fontChipLine: 16
    readonly property int fontLg: 16
    readonly property int fontLgLine: 24
    readonly property int fontXl: 20
    readonly property int fontXlLine: 28
    // The one loosening in the app (デザイン規約 §タイポグラフィ). Sub-pixel on purpose: past about this the letters read
    // as a different face rather than the same word set wider.
    readonly property real tracking: 0.5
    // The one weight past Normal (デザイン規約 §タイポグラフィ; user decision — ask before changing). Bold on Ubuntu:
    // Noto Sans CJK JP's Medium comes only with fonts-noto-cjk-extra, so DemiBold draws Medium on one machine and Bold
    // on the next (only Regular and Bold are on both) — and Yu Gothic UI's Semibold carries its Bold's outlines, so
    // Bold is the weight Windows shows. Ink at 14px against Regular, one Qt: Windows' Semibold ×1.36, Ubuntu's Bold
    // ×1.38, Medium ×1.19.
    readonly property int fontWeightStrong: Qt.platform.os === "linux" ? Font.Bold : Font.DemiBold
    // Families each OS ships that also carry Japanese (デザイン規約 §タイポグラフィ).
    readonly property var fontFamilyUi: ["Yu Gothic UI", "Hiragino Sans", "Noto Sans CJK JP", "Noto Sans JP",
                                         "Noto Sans", "DejaVu Sans"]
    readonly property var fontFamilyMono: ["Cascadia Mono", "Consolas", "Menlo", "Noto Sans Mono CJK JP",
                                           "Noto Sans Mono", "DejaVu Sans Mono"]

    // The QML font value type has no `families` list, so the chains above are resolved once against the installed
    // fonts. Empty string → Qt's default font.
    readonly property string uiFamily: _pickFamily(fontFamilyUi)
    readonly property string monoFamily: _pickFamily(fontFamilyMono)
    function _pickFamily(preferred) {
        const available = Qt.fontFamilies()
        for (let i = 0; i < preferred.length; i++) {
            if (available.indexOf(preferred[i]) !== -1)
                return preferred[i]
        }
        return ""
    }

    // ---- spacing (4px grid) ----
    readonly property int spaceXs: 4
    readonly property int spaceSm: 8
    readonly property int spaceMd: 12
    readonly property int spaceLg: 16
    readonly property int spaceXl: 24
    readonly property int spaceXxl: 32

    // ---- strokes, corners, icon squares ----
    readonly property int borderWidth: 1
    readonly property int radiusSm: 2
    readonly property int radiusMd: 4
    readonly property int iconXs: 10
    readonly property int iconSm: 12
    readonly property int iconMd: 16
    readonly property int iconLg: 20
    readonly property int iconXl: 24
    // Not a step: what a mark on another's shoulder never shrinks under. Its size is worked out from the mark it sits
    // on — half of it — so the sixth number is this floor alone (`ShoulderBadge`; デザイン規約 §寸法 の右肩の印).
    readonly property int iconBadgeMin: 8
    // Not a step either: the ring alone in the middle of a surface that has nothing else to draw yet, across the ring's
    // line rather than an icon's box (`SpinnerIcon.span`; デザイン規約 §寸法). The size of the style's own busy
    // indicator: Qt's Fusion `BusyIndicator` draws its ring in a 28 box (`QQuickFusionBusyIndicator::paint`).
    readonly property int busyRing: 28

    // ================================================================
    // 2. ベーシック(通常モードの窓 — その中に立つダイアログ・メニューも読む)
    // ================================================================

    // ---- colors: ref kinds ----
    // A separate axis from the state colours: a kind, not a state (デザイン規約 §ref の種別).
    // Tailwind fuchsia 500. Under all three CVD types (Machado 2009 severity 1.0) it stays CIEDE2000 13.4 from the
    // nearest colour beside it in the chip column (`accent`, type 2), over the 8.8 floor (§暗く落とした段); 5.83:1 on
    // `bgSurface`. A lane comes nearer (8.6, lane 6 `#0072B2`, type 1), but a lane is a thin line in another column,
    // told apart by place and shape as well (§コミットグラフのレーン色).
    readonly property color refTag: "#D946EF"

    // ---- colors: which worktree the reader is standing in ----
    // The WORKTREES green a step up the ramp: Tailwind green 500 over `success`'s 600 (デザイン規約 §ref の種別).
    // CIEDE2000 9.6 from `success`, no narrower than 9.5 under any CVD type (Machado 2009 severity 1.0): over the 8.8
    // floor (§暗く落とした段). One step, not two (user decision — ask before changing): green 400 is too bright.
    // Two colours come under the floor — `danger` (7.7, type 2) and `plusFg` (6.8), the conflict mark and the
    // added file's — and neither appears in a WORKTREES row: never set this in one list with them.
    readonly property color textHereTree: "#22C55E"
    // The tab in front's ground while it stands in a linked worktree: green 950's hue and saturation at 5.5% lightness
    // (the ramp's darkest step is 10%), since at matched luminance the green reads louder than `bgSelected`
    // (デザイン規約 §ref の種別; user decision — ask before changing). Down there the ground no longer says "in front"
    // by lightness — 1.01:1 against the strip's `bgElevated`, only the hue stands out — so the bottom line and the
    // `fontWeightStrong` name say it (`TabItemDelegate`).
    readonly property color bgHereTree: "#03190C"

    // ---- colors: git / diff ----
    readonly property color plusFg: "#4ADE80"
    readonly property color minusFg: "#F87171"
    // `warning`'s amber in a token of its own (デザイン規約 §git / diff 専用).
    readonly property color modifiedFg: "#D97706"
    // The line grounds wear the `+` / `−` pair's hue (OKLCH 152° / 22°) at chroma .05 both — not the most that
    // lightness allows: more, and the diff is the one loud thing in the UI. Lightness is the one axis tied to contrast:
    // L 28 added / L 24 removed lifts the rows off the ground and keeps the comment colour (`#94A3B8`) readable on
    // them; the 900 steps drop it to 3.6 / 3.9, lost under the syntax colours, and a darker L 22 gives up the lift
    // (user decision — ask before changing). Opaque: nothing but `DiffPane`'s `bgSurface` is ever under a row, so a
    // see-through ground blends with a constant and lets no syntax colour through.
    // The `*EmphBg` pair keeps the hue (OKLCH L36 C.08 152° / L33 C.09 22°): the lightness step off the row's ground
    // says what changed, and the comment colour on it stays at 4.1 / 5.0.
    // Under type 2 colour blindness added and removed merge: which number column holds a line's number tells them
    // apart (`DiffRowDelegate`).
    readonly property color diffAddedBg: "#14301D"
    readonly property color diffAddedEmphBg: "#144927"
    readonly property color diffRemovedBg: "#351515"
    readonly property color diffRemovedEmphBg: "#5B1E1F"
    // The find bar's hits in the rows (`DiffFindBar`): `accent` at a quarter under every hit, so the
    // row's own ground (added green, removed red, plain) and its ink read through; the hit the bar stands on wears
    // `accentDim` at seven tenths — the same hue a step darker and denser, not another colour (§暗く落とした段).
    readonly property color diffFindBg: "#403B82F6"
    readonly property color diffFindCurrentBg: "#B31D4ED8"
    readonly property color diffHunkHeaderFg: "#94A3B8"
    readonly property color diffHunkHeaderBg: "#0F172A"

    // ---- colors: commit graph lanes (cycled modulo length) ----
    // Okabe-Ito color-universal-design palette (black swapped for a light gray that survives the dark background).
    readonly property var graphLane: [
        "#56B4E9", "#E69F00", "#009E73", "#CC79A7",
        "#F0E442", "#D55E00", "#0072B2", "#DDDDDD"
    ]

    // ---- the window's own structure ----
    // A constant, not from font metrics: rows of different families would stand at different heights in one list.
    readonly property int rowHeight: 24
    // `nodeIcon` with `spaceXs` over and under it.
    readonly property int graphRowHeight: 28
    // The graph's rows still seen under whatever stands over it in the middle column (the report, the discard log's
    // band, a question), however short the window (デザイン規約 §窓の床): the bars give way inside themselves first.
    readonly property int graphRowsKept: 3
    readonly property int headerHeight: 32
    // The collapsed rail's width and the band's end cells' — one number for both edges of the window.
    readonly property int railWidth: 36
    // Also the collapsed rail's cell height (`NavRail.cellHeight`).
    readonly property int toolbarHeight: 40
    // 操作パネル: the branch on two lines (name, then upstream) — two `fontMd` lines (36) with `spaceSm` over and under.
    readonly property int opsBarHeight: 52
    readonly property int controlHeight: 28
    // Only for buttons that draw a frame: under a frameless one it puts the wash wider than the word.
    readonly property int buttonMinWidth: 80
    readonly property int splitterWidth: 4
    // The groove, not the bar's width (the style's box is 10): anything laid over a bar takes its width from the bar
    // (`ScrollBar.vertical.width`).
    readonly property int scrollBarGutter: 9
    // The pinned bar (`PaneScrollBar`): its thickness, and the groove a row leaves for it.
    readonly property int navBarReach: 5
    readonly property int navBarGutter: 8
    // `fontMdLine` × 5 + `spaceSm`, a resting height where the pane has room and a ceiling (デザイン規約 §寸法): git puts
    // no ceiling on a message, and a box that grows with it pushes the file list out of the pane.
    readonly property int messageMaxHeight: 108
    // The most of a name said in a part that grows with its words, in `n`s of the name's own face, as a tab's floor is
    // (デザイン規約 §寸法「名前の天井」): git puts no ceiling on a name either. A part with a width ceiling of its own
    // keeps that one instead. Real branch names past 64: kotlin 3.6%, vscode 0.4%.
    readonly property int nameMaxChars: 64

    // ================================================================
    // 3. 個別(特別な画面 1 枚ごと — 名指しした画面だけが読む)
    // ================================================================

    // 文を読ませる面: the widest a run of prose is set at (デザイン規約 §レイアウト初期値).
    readonly property int textWidth: 640
    // 起動ゲート (デザイン規約 §レイアウト初期値): not `textWidth` — its longest line is a mono path, scanned rather than
    // read. Two thirds of the initial window.
    readonly property int gateWidth: 960
    // 設定画面: the category rail (デザイン規約 §レイアウト初期値 — not the sidebar's 260). The longest label likely to
    // come (`Keyboard shortcuts`-sized) is in the 120s px; with the row's inner 8 on both sides, 160. A ceiling: a
    // narrow window takes the rail down to its words (`SettingsDialog.railWidth`).
    readonly property int settingsRailWidth: 160
    // 設定画面: a number box's share of the chapter column (デザイン規約 §レイアウト初期値; user decision): the box
    // narrows with the column, where a fixed width runs the REFRESH row out of it. A quarter: that row's three boxes
    // and their words fit the column on any window down to its floor; at `textWidth`, 160.
    readonly property real settingsBoxShare: 0.25
    // 破棄記録の帯 (デザイン規約 §窓の床; user decision — ask before changing): git puts no ceiling on the branches one
    // rebase moves, and the band stands over the graph it describes. A one-line heading, the date and five one-line
    // parts fit in Noto Sans JP; more scroll.
    readonly property int recoverBandMaxHeight: 164
    // Its heading's lines at the most: a sentence of two long names at the widths a window usually has.
    readonly property int recoverBandHeadRows: 2
}
