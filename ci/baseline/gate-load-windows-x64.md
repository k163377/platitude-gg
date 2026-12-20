# gate の負荷の内訳(Windows x64)

gate が何に時間を払っているかの実測。**出典は gate 自身の記録**(`target/gate-runs/<epoch>-<pid>.txt` と隣の
`.units.tsv` = ステップごとの ledger。動詞の行の `spent` 列が run の内訳)と、この機械での使い捨ての A/B。

- 台: [code-costs-windows-x64.md](code-costs-windows-x64.md) と同じ(Ryzen 9 9900X 12C/24T / 32GB / Windows 11 build
  26200 / git 2.55.0 / Qt 6.10.3)。**他の仕事が載る台** —— 常に Chrome・IntelliJ・10 本を超える Claude のセッショ
  ン・Docker Desktop が同居している
- **全席の窓**: 全席の「重い gate」= 実行したステップが 50 本を超える run(171 本。他の gate と重なった run を含む)
- **単独の窓**: 他の gate が居ない機械(WSL `memory=6GB`)で PASS した `gate --fresh --keep-going` 3 本(1235 ステップ、動
  詞は census の 608 行 × 2 側を全部)

## 仕事の 94% は動詞

全席の窓の重い gate(2 日分)の、ステップの実行時間(ledger の `ran_ms`)の合計:

| 区分 | 合計 | 割合 | 1 本の平均 |
|---|---|---|---|
| host の動詞(`verify …`) | 96.0h | 65.2% | 9.7s |
| Linux の動詞(`verify-linux …`) | 41.8h | 28.4% | 3.9s |
| host の test(`test it` 以外) | 3.7h | 2.5% | 72.5s |
| host の `test it` | 1.8h | 1.2% | 368s |
| 残り(clippy・shipped・qmltest・bare・常時ステップ・Linux の test) | 3.9h | 2.7% | — |

- 単独の窓でも動詞が 94〜96%(host 56〜60%・Linux 36〜38%)で、gate 1 本のステップの実行時間の合計は 1.6〜1.7 時間
- **この窓の gate は動詞を census の全行 × 2 OS で回していた**。終了時 census で絞った場合の数(`shadow candidate`)も、大
  半の gate で全行と同数 —— 1 run の census は窓のほぼ全部品(約 230 種)を持つので、部品で絞っても削れる行が無い。**反映
  前に回る行は段分け表が決める**(§反映前の gate 1 本)
- **census の行は機能と一緒に増える** —— gate 1 本の仕事は変更の大きさではなく、その時点の機能の数に比例する

## 動詞 1 run の中身

単独の窓の 3 本(ledger の `spent` 列。launcher = ledger の `ran_ms` − `whole`):

| | fixture | app | launcher | 計(`ran_ms`) |
|---|---|---|---|---|
| host | 0.29–0.32s(中央値 0.2s) | 4.91–5.05s | 0.21–0.32s | 5.63–5.76s |
| Linux | 0.02–0.03s | 2.56–2.82s | 0.61–1.20s | 3.50–3.82s |

- **host の fixture は雛形のコピー**。3s を超える run は 1 本の gate で 4〜6 本 = 雛形を組む run
  ([code-costs](code-costs-windows-x64.md) §テストとハーネス の雛形の行)
- **host の app の中身は git の待ち**: 1 run で git を約 38 本起こす。16 run 同時の中では git の spawn が中央値
  177ms・所要が中央値 367ms(単独では 5〜7ms / 23ms)。その差の大半は `CREATE_NO_WINDOW` が git 1 本ごとに立てる
  `conhost.exe`(code-costs §git のプロセス代 の `CREATE_NO_WINDOW` の行)
- **律速は CPU ではない**: 16 run 同時の 11 秒間、CPU 使用率は約 25%、空き物理メモリは 143MB まで落ち、ページングは平均
  2.5 万ページ/秒、Defender(MsMpEng)は CPU 20 秒を使った
- Linux の launcher は gate の container への `docker exec` 1 回ぶん

## 壁時計

- **律速は host の動詞**: 単独の窓で host の側は Linux の側より 154〜180s 遅れて終わる
- 他の gate が居ない機械で PASS した `gate` / `gate --fresh`(動詞 608 行 × 2 側を全部)14 本: **6m31s〜9m01s(中央値
  7m24s)**
- 重なった gate は機械を分け合う —— 予算は機械全体で gate 1 本ぶん(`budget::demand`)。並走 3 本では同居の代金は予算待ち
  だけ(1 本で host 156 本 1m05s / linux 151 本 50s)で、host の動詞 1 本は **4.2〜4.9s**、Linux 4.1〜5.4s —— 単独の窓と同
  じ帯
- **赤い gate の壁時計は「残り全部の終わり + 天井 1 本」**: 動詞の天井は 600s で、天井に当たった run が最後の 1 本なら、
  最初の赤で止める機構には止める物が無い。天井の原因は口ごとに読む(internal-docs/ハング調査.md)

## 反映前の gate 1 本

`Main.qml` のコメント 1 行を差分にした `gate --fresh --main <土台>` —— 全行が reach に入る、反映前の gate で一番重い
形(他の gate が居ない機械。暖機の 1 本は捨てた):

| 回る物 | 壁時計 | host の動詞 1 本(中央値) |
|---|---|---|
| host の動詞 398 行・コンテナの動詞 25 行(反映前テストの機械化.md §段ごとに何を回すか)・`test gate` 無し | 177s / 181s | 2.73s / 2.74s |

- **段分け表の現在**(`cargo xtask verbs`): 反映前に host で回る行 **674**、うちコンテナでも回る `fonts` 42・host だけの
  3、段 3 だけの `whole` 335、twin 52(登録 1009 行)。表の 1 行は壁時計 0.49s の傾き(反映前テストの機械化.md §1 行を消す
  と何が減るのか)
- **反映前の gate の 2 本の律速**(席 6 つの台帳 150 本、2026-10-10〜10-18、他席と同居した run を含む。host 613
  行・`qmltest` が鎖の先頭だった時): 壁時計 6〜8 分。**host の動詞**は 366〜485s に終わり、**checks 群の鎖**(`qmltest`
  中央値 89.5s / p90 114s → clippy → test → `shipped`)は xtask / app を触った差分で 264〜330s、`test it` が入る差分と負
  荷下で 559〜619s に伸びて動詞を越える。動詞の行を減らして届く床は鎖の終わり(`qmltest` の中身は code-costs §テストと
  ハーネス)
- **`qmltest` を鎖の外の群へ**(`plan::Step::beside`)**の A/B** —— runner 2 本・同じ木・同じ commit(Main.qml のコメント 1
  行 + xtask の差分 = 動詞 597・`test xtask` / `test gate` / `shipped` 入り)・他席の gate と同居しない窓、before → after
  → before → after:

  | runner | 壁時計 | host の動詞の終わり | checks の鎖の終わり | Linux 側の終わり |
  |---|---|---|---|---|
  | before(`qmltest` が鎖の先頭) | 317s / 312s | 317 / 312 | 225 / 220 | 169 / 168 |
  | after(`qmltest` は隣) | 310s | 310 | **122** | **115** |

  鎖の床が 100s 下がり(`clippy xtask` が 101s → 3s 開始)、壁時計は動詞 556 行(290〜310s)が決めるので動かない。差が壁時計
  に出るのは鎖が律速の差分(`test it` 入り・負荷下)。席 a の gate と 519s 同居した after の 1 本は 546s(予算待ち
  1575s)で、同居は比較に使えない
- 段 3(`gate --whole`)は census の全行(twin は census に載らない)を両側で回す
- `test gate` は gate 自身の道具に触れた時だけ選ばれる(反映前テストの機械化.md `graph::Carried`)。1 本は静かな機械で
  34〜36s、重なった gate を含む台帳(重い gate 120 本)では中央値 131s で、走っている間 host の動詞 1 本が中央値で 1.89 倍
  になる
- **host 730 行の時の内訳**(席 6 つの台帳、2026-11-12〜11-14、同居の無い 6 本): 壁時計 7m58s〜9m01s。host の動詞は
  457〜520s に終わり(1 本の中央値 4.0s・うちアプリ 3.4s、所要の和 3290s)、`qmltest`(1 ファイル 1 プロセスを 1 本ずつ)は
  両側 270〜290s、`test gate (all)` は中央値 240s、`test it (all)` 160s。**動詞が選ばれない差分の gate の床は
  `qmltest`**: QtTest か xtask だけを触った gate が 3m23s〜6m42s
- **`qmltest` の runner を 4 本並べ、gate の結合テストの土台を直した後**(席 e、2026-11-15): `qmltest` は gate の中で
  host 78〜87s・Linux 76〜91s、`test gate (all)` 126〜137s。QtTest だけに届く差分の gate は 1m47s、`test gate` が入る差
  分は 3m30s〜3m42s。**host 730 → 674 行の壁時計の差は、同居と他の負荷の無い窓で測れていない**(見当は 1 行 0.49s の傾き
  から約 27s)。
- **runner を並べた `qmltest` の赤は、他席の gate との重なりで増えていない**(6 席の台帳、2026-11-16〜12-18。途中で止めた
  単位を除く): 20 ステップ以上の他席の gate と 20 秒超重なった 163 単位で赤 5(3.1%)、ほかの 587 単位で赤 17(2.9%)。編集
  中の本物の失敗を含む数で、負荷だけの赤の率ではない
- **`qmltest` を COMPILE の重みで数えた 1 本**(動詞 669 行): 両側の `qmltest` が予算 24 のうち 8 を持つ間、その gate 自
  身の host の 36 単位が計 3m22s 予算を待ち、最初の 2 分に始まった動詞は 64 本(LIGHT で数えた同じ窓は 103 本)。runner は
  タイマー待ちなので重みは LIGHT(`budget::unit::weight_of`)

## 割り込みを妨げる単位

反映前の gate 1 本(席 a・466 ステップ・予算待ち 0、2026-09-25)の長い単位の上位 5 本 = land が待たされる上限の候補 (反映
前テストの機械化.md §割り込みを妨げる単位):

| 単位 | 長さ | 内訳 |
|---|---|---|
| `test it (all)` | 65s | コンパイル 33s + 実行 32s |
| `test xtask (all) linux` | 53s | |
| `wedge-check` | 48s | |
| `test it (all) linux` | 48s | コンパイル 36s + 実行 8s |
| `test xtask (all)` | 43s | |

- `test it (all)` は host のサイドの 156〜221s に走り、サイドの終わりは 299s(末尾を決める単位ではない)

## Defender

gate 1 本(`gate --fresh`・16 分・全 preset の雛形を組んだ回。run の置き場が `%TEMP%` の構成)の
`New-MpPerformanceRecording`: 走査は計 396 秒・44 万回、うち `%TEMP%` が 280 秒(`pgg-demo` 139 秒 = うち拡張子無し 81
秒・`.sample` 22 秒 / `pgg-linux` 49 秒 / `pgg-tests` 42 秒 / `pgg-verify` 39 秒)、除外(`IdeaProjects` の下 = 各席の
`target\` を含む)の内は 3 万回で 2 秒。**平均 0.4 コアぶんで、CPU が律速でない gate の壁時計には乗らない**。run の置き場
を除外の内へ移しても速くならない(code-costs §テストとハーネス の置き場の行)

## git の console と QML のキャッシュの代金(A/B)

同じ動詞 8 種 × 4 = 32 run を `--no-build` で幅 8 / 16 の窓に流し、2 つの形を交互に 2 回ずつ(B→A→B→A)。 **A** = git を隠
れ console(`CREATE_NO_WINDOW`)で起こし、QML を起動のたびにコンパイルする / **B** = git の読みを console 無しで起こ
し、QML のディスクキャッシュが効く(`QML_DISK_CACHE_PATH`):

| 幅 | A | B | 1 run の平均(A → B) |
|---|---|---|---|
| 8 | 18.5s / 17.7s | 12.2s / 11.6s | 3.89 / 3.60s → 2.38 / 2.21s |
| 16 | 17.9s / 16.0s | 13.3s / 12.8s | 7.62 / 6.72s → 5.35 / 5.05s |

- 幅 8(gate の 1 側の動詞の幅)で 32 run が約 −35%、1 run が約 −39%。**その大半は conhost**: git の console だけを入れ替
  えた対(QML キャッシュは両側で有効)でも幅 8 で 16.2s → 11.2 / 10.8s
- QML のキャッシュだけの寄与は、1 run のアプリの CPU 時間で 1.61–2.06s → 1.39–1.67s(直列の 3 対)。verify の run は生きた
  run 1 本だけが使う置き場にキャッシュを持つ(xtask の `qt::take_compiled_qml_place`)
- **console 無しの git は採らない**(`process::family` の `win32::CREATE_NO_WINDOW` のコメント)。conhost を払わずに済ませ
  る形は ハング調査.md の要判断
