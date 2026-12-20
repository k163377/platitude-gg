# コードの判断を支えた実測(Windows x64)

ソースのコメントから引き上げた値の置き場(.claude/rules/code.md)。

- 台: Ryzen 9 9900X(12C/24T)/ 32GB / Windows 11 build 26200 / git 2.55.0 / Qt 6.10.3。画面 3 枚(100 / 180 / 100Hz)・GPU
  3 系統 ([perf-windows-x64.md](perf-windows-x64.md) §計測条件 と同じ台。**他の仕事が載る台**)
- **1 度ずつ読んだ値で、撃ち直しの手順を持たない** — ここの行から読めるのは**順序と桁**だけ
- **数字が要る判断をするなら、その時に自分が使う量を測り直す**
- 参照リポジトリは `JetBrains/kotlin`(clone した時期で refs も tip も動く)、合成コーパスは `cargo xtask corpus`(token は
  perf 記録が持つ)

## git のプロセス代

100ms の操作応答(internal-docs/性能.md §予算)に対して、**Windows ではプロセスの起動がコマンドの代金の大半**という 1 点が
この表の全部。

| 場所 | 読み |
|---|---|
| `process::program`(PATH の先頭の git をそのまま起こす。Git for Windows の `cmd\git.exe` はランチャーで、本体を 2 本目のプロセスとして起こす) | `git --version` 1 本: ランチャー経由 15.4ms 対 本体直叩き 9.1ms(静かな時に交互 60 回の中央値)/ details の `git show` 19.0ms 対 10.7ms(ウォーム)/ core の統合テスト 1 本(`it`、並列。同じ exe で PATH の先頭だけを替えて交互に 4 組): ランチャー経由 52.1・61.3・56.0・59.7s 対 本体 45.1・61.8・48.8・52.6s(組ごとの差 +7.0・−0.5・+7.2・+7.1s)。Git Bash の PATH は本体が先頭なので、そこから撃つテストは払わない |
| `process::family` の `CREATE_NO_WINDOW`(git 1 本ごとに `conhost.exe` を 1 本立てる) | `git rev-parse --show-toplevel` 200 本の直列で隠れ console 21ms/本 対 console 無し(`DETACHED_PROCESS`)12ms/本・親の console を継ぐ(フラグ無し)12ms/本 — 親が GUI(console 無し)でも console 付きでも同値。verify-ui の run の中(16 本同時)では git の spawn の中央値 139ms 対 32ms・所要の中央値 236ms 対 85ms。**console 無しは採れない**(`process::family` の `win32::CREATE_NO_WINDOW` のコメント) |
| `details::commit_details` | git 自身の仕事は約 1ms、残りはプロセス |
| `repo::is_bare`(`rev-parse` 1 本) | 33ms |
| `models::tabs` の folder 検査(`rev-parse` 1 本) | 30–36ms(リポジトリでもそうでなくても) |
| `session::write` の replay(1 コミット) | 約 11ms(数百コミットの range で数秒) |
| `session::write` の burst(列で一緒に待っていた Stage / Unstage / Discard は読み直しを挟まずに走り、後ろを 1 回だけ読む) | 合成コーパスの `--shared` の複製(tracked 109,652・fsmonitor 無し)で、きれいな木から別々のディレクトリの 5 ファイルを stage し、最初の押下から最後の書き込みの settled(Commit が待つ status)まで。release の `it`(`session_integration::write_burst::measured`)・6 回の中央値を 2 巡、他席が動いている機械: **5 本を続けて押すと 書き込みごとに読む 33.9–35.6s 対 1 回読む 8.7–8.8s**、0.3 秒おきに押すと 32.9–39.9s 対 16.7–18.8s(1 本目の後ろの読みの間に残り 4 本が並ぶので読みは 2 回)。**この値はテストの executor の git のもの** — system の gitconfig を読まないので `core.fscache` が無く、`status` が製品の 5 倍([git-slots](git-slots-windows-x64.md) §ペインが立っている worktree の読み)。settled までには後ろのグラフの walk(この複製で `log` 2.2–2.3s)も入る |
| `session::eol` の印の読み(status が挙げた物だけを、挙げた側だけ読む — `eol::by_name`) | 上の行の複製に `core.fscache=true` を足した製品相当の git で、素の読み: `ls-files --eol --others` 木全体 1.5–2.2s 対 名指し 2 件 0.03s、unstaged の `diff` 木全体 0.45–0.53s 対 名指し 1 件 0.03s(名指しはシェルからの起動込みで 67–69ms、同じ起動の `git --version` が 38ms)。上の行の 5 本の stage では、最後の `add` が済んでから印が出るまで **2.85s → 0.63s**(`status` 0.53s + `diff --cached` 0.04s。前は `status` 0.55s + `ls-files --eol --others` 2.24s)、settled まで 5.63–5.66–6.12s → 3.61–3.63–3.70s(6 回の中央値を 3 巡 / 2 巡) |
| `session::build` の carry(refused → detect → stash) | 追加 3 spawn で 100–300ms |
| `eol::attrs`(`check-attr` を 200 パスまとめて) | 1 batch 71ms 対 1 パス spawn 42ms |
| `eol::sample`(index ではなく作業ツリーを読ませた場合) | 24.7s(106k ファイル)対 settled 数本の 42ms |
| `discards::copy`(破棄の写し。本体の前後に一時の index で組む) | 合成コーパス(tracked 109,652・index 26MB)で本体の上に ファイルの discard 0.31s / hunk 0.41s / staged 0.41s(本体はそれぞれ 0.09 / 0.02 / 0.11s。新しく書いた 26MB を次の git が開く所で +0.4s 跳ねる回がある = Defender の走査と見ている)。index を読み書きする git 1 本 0.07–0.1s(`index.skipHash` 無しで 0.1–0.12s)、一時の index を `read-tree` で始めると 1.3s、index ファイルの複製 10ms。この repo(1,137 ファイル)では本体 20–35ms の上に 0.15–0.19s = git 7–10 本の起動が代金。staged の行と `reset --hard` の写しが読む status は `-uno`(コーパスで `-uall` 0.8–1.6s 対 0.4s) |
| `discards::read_repo` / `discards::read_since`(破棄記録の読みと、その最初の分類だけの読み。tip は何個でも stdin で git 1 本に渡す — `discards::lost::listed`) | この repo(worktree 8・reflog 9,216 行・tip 1,011 個・どの ref からも届かないコミット 4,206・タグ 16・記録 6 行、git 2.55.0.windows.3)を release の `it`(`discards_costs::read`)で前後交互に 18 回ずつ: tip を 200 個ずつコマンド行で渡す形(git 16 本)1.24–1.62s(中央 1.38s)対 stdin で 1 本ずつ(git 9 本)0.37–0.73s(中央 0.41s)。内訳は歩き(`rev-list --not` の側を 1 本ごとに歩き直す)6 本 0.96s 対 1 本 0.07s、tip が在るかの問い 3 本 0.37s 対 1 本 0.03s。200 個の id を渡す `rev-list --no-walk` 1 本は、コマンド行 127–162ms 対 stdin 65–83ms(Git Bash から。床 65–70ms)— コマンド行の id は 1 個ごとに ref 名との曖昧さを調べる。移動ごとに歩きの集合を端までたどる `settle` は 1,412 件で 46–54ms、たどった分だけにして 2ms。**他の仕事が載った台では壁時計が倍まで、CPU 時間(`cpu_ms`: 自分と子の git の合計)も 2 倍前後まで伸びる — 比べるのは同じ負荷で交互に撮った組の最小値**: 溜めた repo(`discards_costs::pile` の既定 = reflog 96,000 行・届かないコミット 46,080・記録 2,400 行・項目 8,160 件)では、他の仕事が載った台(CPU 64–76%)でコマンド行の形(git 64 本)が CPU 18.7–22.0s・壁時計 25.3–47.2s、stdin の形(git 8 本)が CPU 2.7–3.0s・壁時計 2.6–5.4s、空いた台(CPU 4–9%)でコマンド行の形 9.7–11.3s 対 stdin の形 0.78–0.83s(CPU 1.2–1.3s。同じ日の後刻は CPU 3–7% でも 0.92–0.96s — CPU% が同じでも時刻で動く)。**最初の分類だけの読み(`discards::read_since`、24 時間ぶん)**は空いた台で、溜めた repo 0.35–0.37s(git 22 本: 全体の読みの 8 本に、下の行を個別に問う 14 本を並べて撃つ — 17 本以上なら個別に問わず 1 本で読む。24 時間ぶんの項目 272 件)、この repo 0.15–0.16s 対 全体 0.21s。一覧の読み方(全体の読みを横で走らせる。`_PGG_DISCARDS_BESIDE`)では、最初の答えが溜めた repo 0.37–0.38s・全体の答えが 0.86–0.87s、この repo で 0.16–0.17s・0.23–0.24s — 全体は横の読みの分 0.02–0.08s 遅れる。stdin の形の残りの最大は reflog の読みで、実体の `git.exe` 1 本の CPU は 96,000 行で 全行 0.84–0.95s / `--since`(24 時間)0.50–0.61s / `--max-count`(4,096 行でも 64 行でも)0.28–0.38s、この repo(9,292 行)で 全行 0.13–0.22s / `--since` 0.13–0.19s / `--max-count=1024` 0.08–0.14s — `--since` は全行を歩いて出力だけ省き(`revision.c` の `get_revision_1`)、`--max-count` は行の日時の新しい順(`reflog-walk.c` の `next_reflog_entry`)に数だけ出して止まるが、どの reflog も丸ごと読み込む分は行数に依らず払う |
| `eol::working_tree`(`ls-files --eol` は作業ツリーのファイルを全部読む) | 120MB のファイル 1 本で 213ms |
| `conflict::tool`(`mergetool --tool-help`) | 約 8 秒(ウォーム) |
| `process::trace_sink`(記録付きの書き込みの記録を名前付きパイプで受ける) | 合成コーパスの `--shared` の複製・`core.fsmonitor=true`・デーモン稼働中・git 2.55.0.windows.3・`core.fscache=true`、製品の関数で 6 回ずつの中央値: commit 139ms・続けての commit(30 本)142ms・5 コミットの reword 4.83s・その後の status 0.90–0.92s。記録をファイルに書く形と交互に測った差は揺れの内 |
| `GitCommand::traced` の代金(`GIT_TRACE2_EVENT` を受けると git は Windows で自分の祖先プロセスを数える = `cmd_ancestry`。git 2.55.0.windows.3、素の git を交互に 30 本ずつ・12 本ずつの中央値) | git プロセス 1 本につき約 +19ms(`git version` 19 → 38ms)。合成コーパスの `--shared` の複製(tracked 109,652)で `commit` 345 → 388ms(+12%。gc --auto の子で 2 プロセス)、ローカル bare への `push` 5.37 → 5.54s。記録は commit 約 16KB・push 約 47KB(約 100 行)。Linux は `/proc` 読みで未実測 |
| `process::executor` の `diff.autoRefreshIndex=false` の代金 | stat が全部動いた 780 ファイルで `status` 72ms、refresh 後なら 28ms |
| `session::refresh` の refs listing | 300ms(kotlin) |
| `session::mod` / `session::read_flight` の `status --porcelain=v2 -uall` | 2.9s wall / 2.3 CPU 秒(合成コーパス = tracked 109,652 + ignored 78,000) |
| `session::query` の「動いていない snapshot を組み直して等値比較」 | 39ms / 1 コア(kotlin) |
| `session::log` の pass が walk の前に読む物(`PassReads`) | **直列に並べると最初の行までの支配項** — 7 本の直列で kotlin のタブ切替が 2.96s(他席が動いている機械。同じ 7 本を素の git で撃つと合計 0.2s = 残りは全部プロセス起動) |
| kotlin(refs 48,341 本)の素の git・ウォーム | `rev-parse --show-toplevel …` 23ms / `for-each-ref refs/remotes` 44ms / `stash list` 41ms / 全 refs の `for-each-ref` 0.88s / `status -uall` 1.15s / walk 0.14s(`--max-count` は 100 も 2000 も 15ms しか違わない = `session::log_limit` の「窓の広さは walk をほとんど動かさない」の裏) |
| `session::model` の tag 込み walk | 最初の 1 バイトまで約 +1.7s(kotlin の 44k タグ、commit-graph 有り) |
| `RefListPopup` の「測るためにもう 1 組並べる」案 | kotlin の最深行で 109ms(操作応答 100ms を単体で超える) |
| `RefListPopup.recordsWidth`(作っていない行の幅を記録ごとに定規で測る) | 1 記録 約 0.025ms — 50 本 1〜2ms・200 本 5ms・1000 本 24ms(1 コミットの refs の本数に比例。`layOutRows` 全体はそれに 1ms ほど足す。両方を同じ run で、記録ごとに初回の呼び出しの中央値。offscreen の qmltest、Qt 6.12.1、台は同じ) |
| `Clusters.bounds`(名前の文字の境目。`CutName` は列の幅が変わるたびに訊く) | 窓無しの `qml.exe`(Qt 6.12.1)で、表を引いて規則に訊く 1 字 約 1µs — 108 字の件名 104µs・82 字のパス 80µs・かな混じり 39 字 38µs。**印字できる ASCII は表を引かず、分類の無い 2 字の間は規則に訊かない**形で 15µs・12µs・13µs。答えは同じ(全分類から引いた乱数の文字列 16 万問で差 0)。実窓(合成コーパス)で左メニューとグラフの仕切りをドラッグした GUI スレッドは 461–526–662ms/s → 245–445–484ms/s(交互に各 6 回、毎秒 61 歩)、ホイールは動かない(195–234 対 217–240ms/s)|
| `RepoPage` の plan range 読み | 浅い click で 27ms、実履歴の根で 1 秒超(kotlin) |
| `RepoPage` の ref delete 後 | refs 読み 54ms → グラフ再構築の walk 1.3s(`busyCount` は前半だけ覆う) |

## メモリの形

300MB(internal-docs/性能.md §予算)に対する読み。**どれも「同じ答えを持つ 2 つの形」の差**で、形を選んだ理由がこの列。

| 場所 | 読み |
|---|---|
| `session::model::LabelIndex` | `HashMap<Oid, Vec<RefLabel>>` 案は table 4.3MB + 4 枠 Vec 10.7MB で、中身の label は 2.7MB(kotlin の 47,715 ラベル付きコミット) |
| `session::RemoteTagIndex` | 名前ごとの `BTreeMap` 案 43.5MB(プロセスの Rust ヒープの 1/3)対 flat 4.4MB。per-remote の控えを別に持つ案はさらに +4.3MB(kotlin の 45,901 リモートタグ) |
| `session::joins` の `shrink_to_fit` | push で伸ばした Vec の余りはタグ 45,901 本で 1.2MB |
| `session::snapshot::BranchItem`(oid を文字列で持つ案) | 2.6MB(kotlin の 53,724 refs) |
| `models::nav::Source`(組んだ行で持つ案) | +13.9MB(kotlin) |
| `WindowDialogSeat`(設定画面と clone 箱を常時建てる案) | 素の窓に +約 8MB |
| `DiffRowDelegate` の hunk ボタン(見出し以外の行にも建てる案) | 57 行の diff で 75MB(大半は行が描かないもの) |
| `GraphLaneCell` の full-width canvas(行に 2 枚) | 42.6MB(グラフを一度スクロールさせた後の working set)。**直した後の差**(見える幅で建てる)は約 10MB(スクロールの有無によらない定数)で、別の量 |
| `GraphRowChips`(名前のある行だけに建てて recycle ごとに作り直す案) | 1 スクロールで +35MB(chip 自身ではなく作り直しのヒープ) |
| `corpus` の loose refs | 5 万本で slack 80MB、`pack-refs` 後は 6MB |
| `encode::wire`(橋の値を行の隣に持つ案) | 合成コーパスの 2,000 行の窓(レーン p50 29 本 / 行、chip 766)で WorkingSet 中央 318.9 → 377.8MB(+59)、private 296.2 → 361.7MB(+65)、settled 312.7 → 371.2MB(+58)= net が予算 300MB の外。同じ座りの fps 177.8 → 176.5、起動 1662 → 1706ms、応答は 5 run の揺れの中 — 読む時に組む形と差なし |

## 橋の値の組み立て(`encode::wire`)

QML が行を読むたびに組む値と、QML から読み戻す値(§メモリの形 の `encode::wire`)の代金。 release・Qt 6.12.0・qtbridge
0.3.0(同梱版)・rustc 1.98.1。製品の変換をそのまま回す計測 (グラフ行の 15 role を `QModelItem::get_role` で読む /
`GitFacts.chipsShown` の往復)を、順序を入れ替えた 6 プロセスで撃った 1 操作あたりの中央値。6 プロセスの中央値の範囲が重
なる差は「判定できない」と書く(等しいとは読まない)。**どれもこの版の上で、形 2 つを比べた結果** (`key_of` は
`perf(app): a record's field names are made once per thread…` の前後、読み戻しは同じ版の上の読み方 2 つ)。依存の更新その
もの(更新前の Qt 6.10.3・qtbridge 0.2 との差)の性能はここからは読めない。版を動かした前後の比較は
[deps-update](deps-update-windows-x64.md) に在り、置いてあるのは最後の更新の 1 本だけ。

| 場所 | 読み |
|---|---|
| `encode::wire::key_of`(欄名の `QString` を名前ごとに 1 度作って複製する) | グラフ行の全 role、毎回作る → 使い回す: 8 レーン・チップ 3・共著者 1 の行 11.5 → 10.0µs(和文 11.8 → 10.6µs)、40 レーン・チップ 30・共著者 10 の行 77.3 → 69.9µs。ASCII の通常行だけ 6 プロセスの範囲が重なり、差を判定できない。初回だけ確保が 4 回・約 2.5KB 増える(キャッシュの建て込み)。キャッシュを貸して `insert_clone` へ渡す形は、複製との差がどの行でも判定できない |
| 文字列の欄の読み戻し(橋の `String::from(&QString)`) | `GitFacts.chipsShown` の Rust 側(QML が渡したチップを読み・絞り・組み直す): チップ 1 / 4 / 30 個で 2.3 / 9.4–9.6 / 71–86µs。UTF-8 長を数えて 1 回で確保する読み方と比べると、ASCII・和文とも 6 プロセスの範囲が重なり時間の差は判定できない(確保は 13→12 / 40→35 / 278→238 回、和文 30 個は 308→238 回、バイトは 2〜10% 少ない)。文字列 1 つでは、その読み方は短い和文・絵文字で 0.5〜0.7 倍、ASCII 40 字で 0.8 倍、ASCII 1〜8 字は判定できず、1000 字では ASCII・和文とも 1.3〜1.4 倍遅い(2 度走査する)。橋の変換は UTF-16 長の半分の容量から伸ばすので和文で 2〜4 回確保し、出来た文字列は長さの最大 1.33 倍の容量を持つ(`String::from_utf16_lossy` の作り。Rust 1.102.0 から UTF-16 長で先に確保する — rust-lang/rust#167389)。`toUtf8`(`QByteArray` 経由)は短い文字列で 1.6 倍遅く、長い ASCII でだけ速い。時間は計数アロケータ無し、回数は有りのビルドで測った |

## 着色(`highlight`)

| 場所 | 読み |
|---|---|
| `highlight::patch::LEX_LINE_BUDGET` = 5,000 | lexer は約 16,000 行/秒(release、このリポジトリのソース)= 約 300ms |
| `highlight::patch::QUICK_LINE_BUDGET` = 1,000 | 同じ速度で約 60ms |
| `vendor/tree-sitter-highlight`(同じバイトで外側の層から開く直しを入れた同梱)| 同梱の前後(`cd27c7fab` と `81136d800`)を実窓の ABBA(perf-windows-x64.md §ケース の 3 ケース × 10 周、各側 6 run の p50 の中央)で撃って、色が付くまで 103.3 → 102.5ms・78.1 → 77.8ms・61.5 → 61.2ms — 動かない |
| 予算を置かない読み | 2 万行の全書き換えで 1.2s |
| `DiffColoured` を行と一緒に送る案 | 6,000 行の Rust で 951ms(同じテキストを「何も言えない名前」で読ませると 3ms)= 操作応答の 100ms の外 |
| `models::diff` の行の作り直し | 6,000 行で 2ms(色が届いた時に全行を組み直せる根拠) |
| `highlight::grammar::patterns`(highlights の規則を文字で切り分ける) | 境目を tree-sitter に訊く(`Query::new`)と文法に対してクエリを組むので、構成と同じ桁かかる: Haskell の初回の構成は、切り分けが無ければ 123ms、境目を訊くと 234ms で、うち 106ms がその `Query::new`(release、テストの 1 プロセス)。初めて開いた Haskell の diff はその分だけ色が遅れ、行の後に届く |

## 操作パネルのブランチのカード(`OpsBranchMenu`)

| 場所 | 読み |
|---|---|
| 押下でカードの木を全部作る形 | ローカルブランチ 1,001 本(40 フォルダ)で 1,115–1,168ms、数本の preset `panel` で 20ms(`ops-branch`、開く呼び出しの前後を測った 2 run)= **行の部品を作る代金が支配項**で、1 本あたり約 1ms |
| 1 段ずつ作る形(`NavSectionModel.cardLevel` + 開いた時に中身を作るフォルダのカード) | 同じ 1,001 本で 60ms、`panel` で 16ms。押下が作るのは最上段の行だけ |

## todo の突き合わせ(`sequencer::merge_todo`)

プランの行数 = 書き換える範囲の長さなので、履歴全部を `rebase -i` に載せた時が上限(release、短縮 9 桁・10 行に 1 本の
`update-ref`)。

| 行数 | 並び | 走査 + `Vec::remove` | oid 索引 |
|---|---|---|---|
| 40,000 | 元のまま | 474ms | 8.0ms |
| 40,000 | 逆順 | 1.260s | 8.8ms |
| 80,000 | 元のまま | 3.13s | 18.0ms |
| 80,000 | 逆順 | 5.12s | 17.7ms |
| 138,915 | 元のまま | 10.20s | 37.6ms |
| 138,915 | 逆順 | 16.85s | 36.1ms |

**並べ替えると走査側だけが倍近く払う**。索引側は並びを見ない。

## ステージの先行表示(`hub::status_picture`)

| 場所 | 読み |
|---|---|
| `hub::tabs::directory_in`(選んだ行の押下が行ごとに `symlink_metadata` でディスクに問う) | ウォームで 1 パス約 14µs(2000 パスで 28–30ms、コンテナのビルドと並走中)。押下のターンに UI スレッドで、選んだ行の数に比例 —— 操作応答 100ms に届くのは数千行の押下。バケツ全体の押下は問わない |

## コーパス生成(`cargo xtask corpus`)

`corpus.rs` / `corpus::shape` の定数を決めた読み。

| 対象 | 読み |
|---|---|
| blob を 1 プロセスで流す(body を全部綴った 25GB のストリーム) | 596s。同じコミットを 300 バイト body で流すと 200s、生成器がストリームを書くだけなら 20s(同じ台・同じ時間帯) |
| `--depth=0`(delta を試させない) | 446s 対 596s だが、パックは 10.7GiB 対 6.5GiB |
| 大きいファイルの履歴を持たない corpus | パックは 3.52GiB 対 4.66GiB |
| 単列(側枝なし)の corpus | 95MB 軽く出る = 全部の数字を良く見せる |
| ignore をディレクトリ名で書く | `status` 0.44s 対 パターンの 1.01s |
| `core.fsmonitor`(kotlin 実物) | off 0.28s / on 0.76s = この台ではデーモンが払わせる側 |
| `--no-optional-locks`(タイミング装置ではない) | 有無どちらも 0.76s |
| `demo --preset deep` を 1 コミットずつ書く案 | 2,100 プロセスで約 1 分。1 本の `fast-import` なら 92ms |

## テストとハーネス

| 対象 | 読み |
|---|---|
| `cargo test --workspace` 下の git 1 往復(コアごとにスレッド、全部が git を spawn) | 単独時の約 25 倍。**壁時計の上限は負荷で判定を決める**ので、テストのハーネスは stock timeout を外して自前の backstop を持つ |
| `perf` の warm 判定(`perf::warmth`) | invocation 1 本目の 1 run 目だけ突出(startup 1226ms)、2 本目以降の 1 run 目は採用 run(1096–1178ms)に混ざる(1081–1177ms)= 毎回 1 run 捨てるのは 14 秒の無駄 |
| `xtask::gui` の起動見張り | Qt プラットフォームプラグインの失敗はほぼ即死(約 10ms)。`FIRST_MOMENT` の残りはコールドスタートの余白 |
| `platitude-app` の qml_cache.rs(コンパイル済み QML を持たない) | 起動のたびに読む QML をコンパイルする。Qt 6.12.1・release・headless の `app-menu` で、ログの `build tree` → `window loaded` はキャッシュに当たる起動 0.63–0.68s / 持たない起動 0.85–0.89s(交互に 4 組、run 全体はどちらも 1.9–2.5s)。実窓の perf では起動 約 200ms・private 約 9MB(perf-windows-x64.md §コンパイル済み QML を持たない代金) |
| `platitude-app` の qrc.rs(QML の資源の木を `include_bytes!` と const fn で組む) | qtbridge の `include_bytes_qml!`(1 バイトごとに字句を渡す)に替えると、このクレートの release ビルド(`--features automation`、358 ファイル 5.4MB)が 13.1–13.6s → 20.1–21.2s(交互に 2 組) |
| xtask の `qt::take_compiled_qml_place`(verify の run がコンパイル済み QML を、生きた run 1 本だけが使う置き場に持つ) | `gate --whole`(両側・jobs 8・Qt 6.12.1)の verify 1 本の中央値を、3 回とも通った run(host 1,078 / Linux 1,061 本)で: 1 つの置き場を共有 5.00 / 6.46s・持たない 6.37 / 8.99s・1 本ずつの置き場 4.95 / 6.69s(host / Linux)。持たない形の代金は run が開く部品ごとのコンパイルで、並列の CPU の取り合いで膨らむ。幅 8 の波で、写像中のファイルの置き換えは共有 31 件 / 1 本ずつ 0 件 |
| verify-ui の 32 run(動詞 8 種 × 4、`--no-build`)の置き場(`pgg-demo` の fixture のコピーと `pgg-verify` の shot dir)を `%TEMP%` から席の `target\` = Defender の除外の内へ(交互に 2 巡、全 run PASS) | 壁時計 幅 8: 28.5 / 18.8s → 30.8 / 24.2s・幅 16: 19.6 / 18.9s → 18.7 / 16.9s。**同じ置き場の 2 巡の差(最大 1.5 倍)の方が置き場の差より大きい = 置き場では速くならない**。run の代金の 9 割以上はアプリの側 |
| core の結合テスト一式(`it` 602 本、既定のスレッド数)の一時フォルダを `%TEMP%` から席の `target\tmp` = Defender の除外の内へ(交互に 3 巡、他席の gate が居ない窓) | `target\tmp` 51.5 / 69.7 / 65.6s・`%TEMP%` 64.6 / 53.5 / 66.1s。**同じ置き場の巡の差(最大 18s)の方が置き場の差より大きい = 置き場で速さは変わらない** |
| QtTest 一式(`cargo xtask qmltest`、88 ファイル 1050 本を 1 プロセス、offscreen、`-o …,xml` の `<Duration>` で読んだ) | 壁時計 107.5s のうち関数の所要の和 103.6s = **代金はテスト本体で、プロセスではない**。上位 10 TestCase で 71s。`grabImage` 1 回 ≈ 60ms(窓の描画 1 回): `tst_iconink` は部品ごとに撮ると 237 回で 14.8s、全部品を root に並べて 1 枚から読むと 9 回(太さ 3 × 2 テスト + 寸法 3)で 0.8s(主張は同じ・印を 2px ずらすと 7 行とも赤)。残りの上位は製品のタイマー(`tipDelayMs` 600 / `hoverKeepMs` 150 / double-click の窓)を `tryVerify` で待つ本体(`TipHandoff` 7.2s・`BarGrab` 7.5s・`WheelUnderOpenRow` 7.0s・`ReclickAway` 6.5s)と幅の掃き(`AuthorRowRoom` 6.9s = 4px / 2px 刻みで settle) |
| QtTest 一式を 1 ファイル 1 プロセスで(`cargo xtask qmltest`、144 ファイル 1685 本、Qt 6.12.0、他の gate が居ない窓・同じ木、ログの `Totals:` で読んだ) | 1 本ずつ 260s のうちファイルの所要の和 234s = **プロセスの代金は 144 本で 26s、残りはテスト本体**。和は gate の中(動詞 8 本と並走)でも 237s で動かない = 本体は CPU でなく製品のタイマー待ち。上位 6 ファイルで 122s(`tst_graphhover` 42s・`tst_tipseat` 24s・`tst_recoverpane` 18s・`tst_tipmoves` / `tst_wheelunderopenrow` 各 14s・`tst_askseats` 11s)、94 ファイルは 0.2s 未満。**runner を 4 本並べると 73.5s**(和 ÷ 4 + 最後に残る長い 1 本)。床は最長の 1 ファイル |
| `cargo test -p xtask`(`--report-time`、24 スレッド・負荷あり) | 単体バイナリの床は 12〜24s の `leftovers` / `landing` / `seats` の実 git と xtask の子プロセス(1 本 30〜60 spawn)で、主張は landing の列なので縮めない |
| gate の結合テスト一式(`cargo test -p xtask --test gate`、165 本、24 スレッド、他の gate が居ない窓、`--report-time` と `GIT_TRACE`) | **代金は起こしたプロセスの数**: 同じ本数が Linux コンテナでは 14〜19s、Windows では 98s。`git worktree add` 1 回は `reference-transaction` の hook(sh)を 19 回、`git commit` 1 回は 6 回起こす。1 本だけ回すと sandbox + gate 1 回で 2.5s、うち席を作る `worktree add` が 1.0s。sandbox の席を hook の外で作る・2 度目の install の確認を 1 本にする・読みの書き方ごとの繰り返しを単体へ寄せる、の前は 153s(所要の和 2728s → 2180s)。スレッドを 12 に絞ると 137s = 並列は効いていて、床は spawn の総数 |
| demo の雛形(`demo::template`) | 雛形を組む run の fixture は `app-menu`(`basic`)で約 2.0–2.2s、雛形のコピーは約 0.1s。全 preset の雛形を組む gate は、雛形が立っている gate より host の動詞平均 9.1–12.4s 対 6.7–6.8s・fixture が 3s を超える run 74–78 本 対 4–6 本・壁時計 12m52s–13m39s 対 8m52s–8m57s(同じ席の `gate --fresh`) |

## build directory の世代(`xtask::sweep`)

cargo が置き換えた成果物を消さないことの代金。**1 世代 = 席 1 つが正規集合を建てた時の量**で、そこから先は `Cargo.lock`
/ rustc / profile が動くたびに同じだけ積む。

| 対象 | 読み |
|---|---|
| 席 1 つの `target/`(6 席の合計) | 148GB(51 / 47 / 15 / 12 / 12 / 5)。1 世代は 12〜15GB |
| その内訳(積もった席の `target/debug` 42.7GB。ユニットの成果物を 1 段の `deps/` に置く配置で撮った) | `incremental` 24.7GB(設定 250 個、生きているのは十数個)/ `deps` 12.8GB(外部 crate の rlib が典型 6 世代・最大 14 世代、テスト exe が 7〜9 世代)/ `build` 5.2GB(`qtbridge-type-lib` の出力 146MB × 8 世代) |
| Linux 側のボリューム `pgg-linux-target-<席>`(ユニットごとの配置で gate を数本回し、sweep を 1 回通った席 e) | 9.7GB = `debug/incremental` 6.3 + `debug/build` 1.9 + `release/build` 0.99 + 1 段の配置の残り 0.6(`deps`。次の sweep が丸ごと消す)。debug の debuginfo は自前のクレートの行テーブルだけ(イメージの `/usr/local/cargo/config.toml`)。テスト exe `it` は 145MB・`libplatitude_core` の rlib は 92MB(full debuginfo の時は 250MB / 262MB) |
| コンテナの incremental | 持つ。1 世代の 1.5GB がそれで、持たないと core を touch した後の `linux test -p platitude-core --no-run` が 5s → 10.5s(2 回ずつ交互) |
| incremental セッションの日付 | `<crate>-<id>/` の 2 段下の最新ファイルが、そのディレクトリ自身の日付と秒まで一致(40 件中 39 件。残り 1 件は 1 秒差)。artifact との差は ±5 秒 |
| fresh なビルドが `build/<package>/<hash>/fingerprint/invoked.timestamp` に触るか | 触らない(`cargo build -p xtask` を fresh で 2 回撃っても、時刻は最後の再ビルドのまま)= **古さは「死んでいる」の証拠にならない** |
| 正規集合を続けて 2 回読んだ時に relink する unit(listing 1 回あたり) | 0(16 行とも fresh)。feature 解決の違う 2 行(`test --locked --workspace --no-run` と `test --locked -p platitude-core --no-run`)が建てる `pgg-todo-editor` は構成ごとに自分のユニットを持ち、プロファイル直下の名前を持ち上げ直すだけ |
| bin の名前(dash 入りの bin を Windows とコンテナで組んで `ls -i`) | ユニットの `build/<pkg>/<hash>/out/` には crate 名で hash 無し(`a_b.exe`、Linux は `a_b`)、プロファイル直下へは target 名で持ち上げる(`a-b.exe` / `a-b`、Linux は同じ inode)。`.pdb` は crate 名のまま(`a_b.pdb`)。単体テストの実行ファイルは別ユニットの `a_b-<hash>` |

## コンテナのイメージと build cache(`xtask::linux`)

イメージの tag は入力(Dockerfile / rust-toolchain.toml / `.qt-version`)の指紋なので、それが動くたびに **1 世代まるご
と**積む。**何が何を掴んでいるかを決めるのは tag で、cache の上限ではない**。

| 対象 | 読み |
|---|---|
| `docker builder prune --max-used-space` が数える範囲 | **image が共有していない記録だけ**。未参照 6.328GB に上限 6.0GB を当てて消えたのは 11 日前の 616.3MB 1 本で、shared 6.38GB は不動(buildkit v0.33 `cache/manager.go`: 総和は `if ui.Shared { continue }` の後で、shared は削除候補に入らない)。wslc の VM の docker 25 は同じ上限を `--keep-storage` と綴り、数え方は同じ(buildkit v0.12.5 の同じ行) |
| イメージ(wslc が数える大きさ) | core 1.08GB / app 1.78GB / runtime 0.66GB。app の残りの大物は Rust のツールチェーン 646MB・gcc 系・Qt・Noto Sans CJK(太さ違いを含む)・llvmpipe の libLLVM 140MB で、ベースの ubuntu:24.04 は 78MB |
| app から落とした物 | Qt の静的ライブラリ(`lib/*.a` 1.38GB。QML の language server と DOM が 1.08GB — アプリのリンクは Qt の共有ライブラリだけ)/ qttools・qtwayland・qttranslations・qtdoc のアーカイブ(`qdoc` だけで 79MB)と sbom 34MB / 明朝体の CJK 179MB / Qt を入れるためだけの Python。**前後のイメージで同じビルドを撮った 8 動詞 18 枚の PNG がバイト一致** |
| app に残した物 | 日本語の Ubuntu デスクトップが積むフォントとロケール(P5-確認事項 §実測済み): `fonts-noto-cjk-extra` 214MB(Sans の太さ違い)と、`fonts-noto-core`・`fonts-noto-color-emoji`・`fonts-ubuntu`・`fonts-liberation`・`ja_JP.UTF-8`(合わせて app を 80MB 押し上げる)。UI の字は `-extra` の有無で変わらない(`fontWeightStrong`)|
| build cache 1 世代(wslc) | image と共有 2.6GB(core / app / runtime が建った時点の `docker buildx du`) |
| `--rebuild` を cache 全ヒットで撃った代金 | core の unique size が 7.17kB → 1.376GB。**再 export が新しい層の digest を作り**、app は古い core の層を持ったままなので 1 世代分が二重になる。動作確認の手段には使えない |
| 同じ入力から建った app の tag 2 本 | unique size は各 2.402kB(shared 4.295GB)。**片方を消しても戻るのは kB で、4.3GB は残る側へ移るだけ** |
