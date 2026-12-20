# verify-ui 各論: hover・ツールチップ・カードの絵を撮る

## hover の絵の撮り方(仮表示)

実窓へ注入したポインタでは hover を検証できない(windows.md §Windows での実行・デバッグの罠)。手を置いて待つ・動かすと
いった**動きは film**(ヘッドレスの窓へ QtTest の本物のイベントを送る — film スキル)。**1 枚の絵は動詞で撮れる** — テスト
用ドライバから、実 hover と同じ表示経路へ状態を渡す。**絵は次の 3 つの道で出す**。上から順に検討する:

1. **既にその状態の動詞がある** — [verbs.md](verbs.md) の一覧を見た目の種類から逆引きする。ツールチップ(`TipAsk` →
   `TipSeat`): `signature-tip` / `stash-tip` / `path-tip` / `date-tip` / `tab-name` / `fetch-hover <失敗数>`(いずれも
   overlay.png 側。**意匠は `TipSeat` の箱 1 つ**なので、どれか 1 枚で全ツールチップの見た目が言える)。hover カード:
   `row-card` / `ref-list-card` / `author-card-open` / `co-authors-open` / `badges-hover` / `eol-hover` / `eol-commit` /
   `avatar-hover`。ポインタの下で色・印・道具が変わる形: `tab-mark` / `card-note-lit` / `line-tools` / `hunk-tools` /
   `stage-many` / `graph-divider` / `graph-bar` / `nav-peek` 系 / `avatar-row-lit`。
2. **配線済みだが動詞が無い** — 動詞を 1 つ足すのが正道で、**安い**: xtask は `_PGG_AUTO_ACT` へ素通しするので、実装は
   QML の op(`PageStage` / `WindowStage`)1 つ — ページ内は `AutoActDriver.qml` が束ねる `AutoAct*Verbs.qml` のどれか、
   ウィンドウ横断(タブ・identity・窓)は `WindowAutoActDriver.qml` の下の `Window*Acts.qml`(加えて登録表の行と verbs.md
   の索引行 —— SKILL.md §_PGG_AUTO_ACT 動詞表)。作法は 3 点: **実 hover が書くのと同じ 1 つのプロパティ / シグナルへ書
   く**(`eol-hover` / `pointAtTab` が手本。書き先が無い形なら先に `*PointedAt` / `pointed` の 1 本を切る — 形の一覧は
   rules-refs/app-ui.md)・**ページ側の表示条件の判定を通す**(`row-card` が手本 = 行自身の `partAt` に訊いてから頼む。判
   定の先を直に呼ぶと、製品が出さない場面まで開いて撮る)・**出力側の述語を完了の `when` に置き、`op.complete` で終え
   る**(書き方と `defersCompletion` の足し忘れの罠は [implement.md](implement.md))。
3. **未配線・意匠検討の仮当て(撮影用の一時表示)** — 使い捨てパッチで出す。**worktree に当てるだけ**。出したい状態は**仮
   の bool 1 本に束ねて、見た目の条件へ `|| <その bool>` を足す**(意匠が採用されたらそのまま道 2 の書き先になる)。QML は
   release バイナリ埋め込みなので**パッチのたびにビルドが要る**。撮影は周囲の状態を作る既存動詞に乗せる — 仮表示は無条件
   に出るので、どの動詞の PNG にも写る。**複数の的の棚卸しは撮影用に一括表示して 1 枚に集める**。往復しそうなら revert
   の前に `git diff > force-<何>.patch` で保存する。**ツールチップを仮当てで出す時は、的の `TipAsk.asked` に
   `|| <その bool>` を足す**(`HashPlate` / `AppMenuItem` の `tipForced` の形)。箱の字は的の `words` を追うので、字と立て
   る順は問わない。**席は必ず `Metrics.tipDelayMs` 待ってから出し**(的ごとの delay は無い)、**出た時の的の位置に座
   る**(`TipSeat.targetAt` はバインディングが追わない)ので、メニューの行なら開いた後(`onOpened`)に立てる。撮影は完了の 1
   フレーム後なので、写るのは完了より `tipDelayMs` 以上前に立った頼みだけ(待つなら完了を `TipAsk.shown` まで延ばす)。

実窓でしか見えないのは OS カーソルとの重なりだけ。hover の**配送規則そのもの**(どこに handler を置くと立つか)の検証は使
い捨ての qmltestrunner シーン(rules-refs/app-ui.md)。
