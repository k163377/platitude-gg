# 行のリストが払っている量と、別の描き方の上限(Windows x64)

重い部品(行のリスト)を QML のデリゲート以外で描く — Qt Widgets(Rust から継承した C++ クラス)へ移す、scene の中の描画
Item にする — と、負荷とメモリがどこまで減るかの答え。予算に対する数字の正本は
[perf-windows-x64.md](perf-windows-x64.md)、部品ごとの個数と 1 個の重さは
[qml-weight-windows-x64.md](qml-weight-windows-x64.md)。

## 行が払っている量(行を空にした木との差)

行のデリゲートを同じ高さの空の `Item` に替えた木、グラフの行の部品を 1 つだけ外した木を席で組み、判定と同じ口で撃った差
(`cargo xtask perf --repo <corpus> --runs 2 --no-select` — 開いて 2,000 行を端まで流す。行の選択と diff は無し)。**空の
行より軽い行は無いので、空にした差が、その行をどう描き直しても減らせる量の上限**。木は `d24d7349d` の製品の QML、Qt
6.12.1、 2026-12-15 の座り、各 2 run の min–max。メモリは run の峰(2,000 行を全部見た後)、CPU は流している 10 秒のプロセ
ス全体:

| 木 | WorkingSet | private | 流している間の CPU | frame p95 / p99 |
|---|---|---|---|---|
| そのまま | 318.9–325.7MB | 297.5–304.8MB | 453–498ms/s | 6.7 / 10.3–10.6ms |
| グラフの行が空 | 275.2–277.5MB | 256.0–257.7MB | 141–143ms/s | 5.9 / 6.0ms |
| レーンを描かない(`GraphLaneCell` の `onPaint` が何もしない) | 305.5–309.1MB | 285.7–290.1MB | 425–447ms/s | 6.7 / 10.3–10.5ms |
| チップを建てない | 314.3–314.8MB | 291.9–294.2MB | 475–491ms/s | 6.1 / 10.6–10.9ms |
| 件名を空にする | 318.5–321.8MB | 301.5–304.1MB | 439–489ms/s | 6.7 / 9.9–10.2ms |
| 左メニューの行が空 | 305.2–309.8MB | 283.5–291.5MB | 503–513ms/s | 6.8 / 10.0–10.1ms |

- **グラフの行の上限は WorkingSet 46MB・private 44MB・流している間の CPU 335ms/s(7 割)**。frame p99 は 10.5 → 6.0ms
- **左メニューの行の上限は WorkingSet 15MB**(グラフを流す CPU には出ない)
- **グラフの行の中で名指しできる部品は小さい**: レーンの canvas が 15MB・40ms/s、チップが 8MB、件名は差が出ない。**CPU
  の残り 約 290ms/s は、行が入れ替わるたびのデリゲート自身の仕事**(1 行 50 個の部品のバインディングと配置 — qml-weight
  §個数)
- 流す速さは 2,000 行 × 28px を 約 12 秒(毎秒 約 165 行)、画面は 180Hz。この木は起動でフォントの歩きを払うので、
  WorkingSet はそれを含む(perf-windows-x64.md §code 表記の測定の代金)
- diff とファイル一覧の行は撃っていない(行の選択が要る)。個数はグラフ 2,050・左メニュー 1,554 に対して diff 987・ファイ
  ル一覧 836(qml-weight §個数)

## 手の入力 1 つあたり

同じコーパスを復元した実窓(1440x900、検証の knob 無し)に、OS の入力(`SendInput`)で手の動きを入れた時のプロセスの CPU
と、そのうちの GUI スレッド。1 度ずつ読んだ値で、揺れは大きい — 読めるのは順序と桁:

| 入力 | プロセスの CPU | うち GUI スレッド |
|---|---|---|
| 何もしない | 18–23ms/s | — |
| グラフの行の上を手が上下に動く(毎秒 64 歩) | 111–156ms/s | 48–76ms/s |
| 左メニューの行の上を手が上下に動く(同) | 90–112ms/s | 48–56ms/s |
| グラフの上でホイール(毎秒 60 ノッチ、178fps) | 363–482ms/s | 193–246ms/s |
| 左メニュー(タグ 42,800 本)の上でホイール(同) | 302–343ms/s | 164–193ms/s |
| グラフで矢印キーを押し続ける(毎秒 30 行) | 105–107ms/s | 51–61ms/s |
| 左メニューとグラフの仕切りをドラッグ(毎秒 61 歩) | 283–814ms/s | 251–747ms/s(10 回の中央 約 470) |

- **描画スレッドの 1 フレームは、どの入力でも最大 4ms**(`qt.scenegraph.time.renderloop` の記録、1 回 260〜1,460 フレー
  ム)。GUI スレッドの polish は仕切りのドラッグで最大 7ms、絞り込みの打鍵で最大 28ms
- **1 歩が最も重いのは仕切りのドラッグ**: GUI スレッドが 1 歩 約 7.5ms。行を空にした木で同じドラッグを撃つと(各 2 回の
  GUI スレッド)、グラフの行が空 135–215ms/s・件名を空 306–308ms/s・左メニューの行が空 393–406ms/s・レーンを描かない
  454–532ms/s・チップを建てない 501–559ms/s — **幅が変わるたびに見えている全行の件名を切り直す分(`CutName.relayout`)が、
  名指しできる中で最大**。この § のドラッグの値は、切り直しが名前の全字で文字の境目の表を引く木(`d24d7349d`)のもの
  で、ASCII で表を引かない木の値は [code-costs](code-costs-windows-x64.md) の `Clusters.bounds` の行(GUI スレッド
  461–526–662 → 245–445–484ms/s)
- **左メニューの絞り込み 1 打鍵**(タグ 42,800 → 23,675 行、間の 10,613 か所が抜ける): モデルが組み直して Qt に告げる
  46ms (うち告げる側 42ms)、続くリストの polish が 19–28ms。3 文字目からは 12ms 以下。消す側(23,675 → 42,800)は 74ms
- 窓の形の保存(`flush_state`、動いている間 2 秒に 1 回、GUI スレッドで fsync)は 1 回 4ms
- **初めて開く 1 回**(同じ窓、`d24d7349d`): コミット行の右クリックのメニューは 2.5 秒の間のプロセスの CPU 281ms(GUI ス
  レッド 約 170ms)、ファイルを開く 1 回は polish 28ms、タブの切り替えは 1 回で CPU 0.7〜1.0 秒・polish 65–72ms(来るペー
  ジを建てる分 — [P3-確認事項.md](../../internal-docs/P3-確認事項.md) §性能)

## 同じ内容を QWidget で描く代金(独立の試作)

製品の部品ではなく、グラフ状の表示(2,000 行・29 レーン・3 チップ / 行高 24px、と 20,000 行・96 レーン・8 チップ /
18px)を 1,000px/s で流す試作。枝 `keep/qml-widgets-mixed-perf-20261113` の `ci/baseline/ui-mixed-windows-x64.md` と
`spike/ui-compare/` に在る。Qt 6.12.0、各構成 6 プロセスの中央値、メモリはフォントの歩き込みの実値:

| 構成 | CPU 通常 / 高密度 | WorkingSet | private |
|---|---|---|---|
| QML だけ(`QQuickView`) | 109.3 / 264.0ms/s | 162.4 / 218.4MiB | 141.9 / 200.5MiB |
| QWidget だけ(`scroll` で画素を送り、出た帯だけ描く) | 78.9 / 74.2ms/s | 107.7 / 124.8MiB | 37.8 / 55.6MiB |
| 上半分 QML(`QQuickWidget`)+ 下半分 QWidget | 222.4 / 333.6ms/s | 186.8 / 231.1MiB | 160.8 / 208.1MiB |
| 上半分 QML(`createWindowContainer`)+ 下半分 QWidget | 132.8 / 202.3ms/s | 163.6 / 205.4MiB | 133.5 / 178.7MiB |

- **QWidget だけなら減る**: WorkingSet −34〜−43%、CPU −28〜−72%。private の差(104〜145MiB)には Qt Quick の床そのものが
  入っている(perf-windows-x64.md §Qt の床: 素の `Window` 1 枚で WorkingSet 64MB・private 80MB)— **窓に QML が 1 枚でも残
  れば、その分は残る**
- **混ぜると増えるか、変わらない**: `QQuickWidget` は QML だけより CPU 1.3〜2.2 倍・WorkingSet +6〜+15%(オフスクリーンへ
  描いて合成する分と、threaded render loop が使えない分)。`createWindowContainer` は通常の密度で CPU +21%、高密度で −23%
- 試作の QWidget は C ABI で繋いだ C++ で、選択・hover・入力・アクセシビリティを持たない

## 混ぜ方ごとに壊れる物

窓は 1 枚の Qt Quick の scene で、帯・カード・メニュー・hover の席・ドラッグは全部その scene の中の `Popup` と Item(製品
の QML 289 ファイル・6.8 万行)。

| 混ぜ方 | 壊れる物 |
|---|---|
| QML の窓の上に QWidget をネイティブの子ウィンドウで載せる | scene の中の `Popup`(メニュー・カード・ツールチップ・ダイアログ)は子ウィンドウの下に隠れる — 行から出るカードと右クリックのメニューは全部これ。手の位置(`HandWatch`)は scene の座標で読んでいて、子ウィンドウの上の手は聞こえない |
| QWidget の窓に QML を `QQuickWidget` で埋める | 上の表のとおり QML だけより重い |
| QWidget の窓に QML を `createWindowContainer` で埋める | QML の面が面ごとに別の scene になり、面を跨ぐカード・ドラッグ・重なり順が切れる。窓の縁(タブ行がタイトルバーを兼ねる)は作り直し |
| 全部 QWidget | QML の全部と、それを動かす検証(登録表 1,173 行の動詞・QML テスト 199 本・headless の絵)が書き直し |

どの混ぜ方でも、headless の検証は scene を `grabToImage` で撮っているので、QWidget の面は絵に写らない。

## Rust から継承する配線(cxx-qt 0.10 のソースで確かめた事実)

- **継承はできる**: `#[base = <C++ のクラス>]`・`#[cxx_override]`・`#[inherit]`(`cxx-qt-gen` の
  `generator/cpp/{constructor,method,inherit}.rs`)。製品は既に 3 つ継承している — `QIODevice`(`preview_decode.rs`)と、
  `QQuickAsyncImageProvider`・`QQuickImageResponse`(`preview_images.rs`)
- **既定のコンストラクタは `QObject* parent` を取る形で生成される**ので、`QWidget` も `QQuickItem` もそのままでは通らな
  い。`cxx_qt::Constructor` を宣言して基底の引数を自分で渡す(上の画像の 2 つの型がこの形)
- **Widgets の型は 1 つも無い**: `cxx-qt-lib` 0.10 に在るのは `QPainter`・`QPen`・`QColor`・`QFont`・`QImage`・
  `QPainterPath` など(feature `qt_gui`)で、`QWidget`・`QApplication`・`QBrush`・`QStaticText` は無い。`QPainter` は既定
  の構築だけで、`QPaintDevice` へ開く口が無い。足りない分は自前の C++ の shim
- **アプリケーションの型**: 製品は `main.rs` で `QGuiApplication` を自分で作っている(qtbridge の `QApp` は使っていな
  い)。QWidget を 1 つでも使うなら `QApplication` に替える(これも shim)。リンクは `build.rs` の `.qt_module("Quick")` に
  `"Widgets"` を足す
- **scene の中に置く形**(`QQuickPaintedItem` か `QQuickItem` を継承)なら、アプリケーションも窓も変えずに済む。要るのは
  `Constructor` の宣言と QML への登録(qtbridge は実行時に `qmlregister` で登録するので、cxx-qt 側は別の URI のモジュール
  か、shim から `qmlRegisterType`)

## 読める結論

- **どう描き直しても、取れるのは上限まで**: グラフの行で常駐 46MB と流している間の CPU 7 割、左メニューの行で 15MB。予算
  (メモリ 300MB)に対しては gross 322 → 276MB の側
- **Widgets へ部分的に移す形は、その上限を取りに行けない**: `QQuickWidget` は QML だけより重く、ネイティブの子ウィンドウ
  は scene の `Popup` を隠す。上限を超えて減るのは窓から QML を全部無くした時だけ(Qt Quick の床 — private 80MB — が消え
  る) で、その代金は QML の全部と検証の書き直し
- **同じ上限は scene の中で取りに行ける**: 行を束ねて 1 個の描画 Item にする(`QQuickPaintedItem` か scene graph のノー
  ド)。配線は cxx-qt の継承と登録だけで、窓・`Popup`・手の読み・headless の絵はそのまま。行の中に Item として在る物(チッ
  プの hover の席・名前を打つ箱・カードの錨・アクセシビリティの行)は、描いた行の上に要る時だけ建てる形への作り直しになる
- **撮っていない**: 描画 Item にした行そのものの値(上限からどれだけ戻るか)、diff とファイル一覧の行の上限、Linux / macOS
