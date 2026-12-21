# 状況メモ — 確認事項と直近 1 か月のセッションの残りの片付け(2026-12-21)

このフォルダ(`status-memo/`)は push した仮ブランチにだけある。**land する時は、このフォルダを足した最後の commit を
入れない**(席 f の枝 `worktree-f` には入っていない)。

## 要点

- **依頼**: P3-確認事項と直近 1 か月のセッションから、人の判断なしで直せる不備を洗い出して直す。見た目が変わった物は絵
  で訊く。preland まで済ませ、状況メモを付けて仮ブランチで push する。途中で訊かない。
- **やったこと**: 確認事項の全項と 1 か月分(11-19〜12-20)の会話記録を読み、言及を 1 件ずつ記録に起こして、コードと
  git で事実を確かめた。直せる物は直して commit し(多くは、直す前に赤くなるテストを先に足した)、組ごとに別の担当が敵対
  的にレビューして直し直した。最後に枝を領域ごとに通しで 2 回読み直し(範囲は §5)、その指摘も直した。
- **枝**: main `dc2c3f91d` から **556 commits**(再編済み — 直しの直しは直した commit へ畳んだ)。依存(crate と vendor
  のコード)・意匠素材・`Theme.qml` / `Metrics.qml` の値は**変えていない**(vendor は上流への報告の文書だけ、
  `.cargo/config.toml` と `Metrics.qml` はコメントだけ書き換えた)。hook・検査で緩めた物は**無い**(段 2 の `gate` から
  段 3 だけへ回した動詞の行が 5 本あるが、どれも同じことを段 2 でも走るテスト(QtTest・core のテスト)が確かめている)。
- **確認**: 両 OS の `gate`(段 2)と `gate --whole`(段 3: 登録表の全行・定期テスト・QML の一括実行。Linux コンテナの側
  は最低版の git で回る)が **PASS**。登録表の約束は全行の run から作り直した。CI の Whole test(3 OS)は、macOS の動詞の撮影で 2 行が赤だった(枝が足した確かめの台本の不備。直した — 下の §確認)。
  **未実行**は perf・実窓・macOS の実機。
- **訊きたいこと**: §1(この枝が入れた、見て気付く変化 = 承認を取っていない物)と §2(提案)。止め絵に写る物には絵を付け
  た。文だけの判断は §3。急ぎは無い。gate は通っているが、§1 は承認を取っていない変化なので、land は §1 に答えてから(断
  る物はその commit を外す)。

## 仮ブランチ

| ブランチ | 中身 |
|---|---|
| `leftovers-2026-12-20` | 直した物の全部(= 席 f の `worktree-f`)+ このメモの commit |
| `leftovers-2026-12-20-proposals` | 上の直しの上に、§2 の提案を 1 件 1 commit で積んだ物 + このメモ。**承認していない物なので land しない** — 採る提案だけを拾う |

land は席 f から `/land` で行う(`worktree-f` は直しだけで、メモも提案も入っていない)。提案を採るなら、その commit を
`worktree-f` へ cherry-pick してから。

## 確認

| 確認 | 結果 |
|---|---|
| `cargo xtask gate`(段 2、Windows + Linux コンテナ) | PASS(再編の前の木で。走ったのは 965 ステップ) |
| `cargo xtask gate --whole`(段 3、両 OS: 登録表の全 1239 行 = 両 OS で 2475 run・`periodic`・`qmltest --together`。コンテナは最低版 git) | PASS(同じ木で。2503 ステップ) |
| 登録表の約束の作り直し(上の `--whole` の全行の run の census から) | `*` 行を含む 1240 行のうち 1089 行が変わった。`*` 行 185 → 188 部品。別の担当が独立に照合して不一致 0 |
| 再編後の HEAD での `gate`(約束を作り直した後) | PASS(`bdaffff6d`、走ったのは 949 ステップ) |
| **直しの先端 `e03bc4f56` での `gate --whole`**(UTC の日が変わった後 = 雛形の日付と commit id が変わった後に撃ち直し) | **PASS**(2503 ステップ、登録表の全行を両 OS で 2475 run) |
| 再編の前後の木 | 同一(再編の前の先端と `255b95af4` の tree id が一致) |
| `cargo xtask linux bare --discover`(素の Ubuntu に足すパッケージを測る) | 一致(git と共有ライブラリ 7 つの計 8 パッケージ。Dockerfile の runtime 段がフォントの他に入れる物と同じ) |
| CI の Whole test(3 OS、仮ブランチの初版 `ae88da15b` に対して) | cargo のテスト(Windows・macOS・Ubuntu)と `deny` は緑。macOS の動詞の撮影(登録表の全行)は `write-left delete` と `delete:refused` の 2 行だけ赤 |
| ↑ の赤の原因と直し | 枝が足した確かめの台本の不備(製品の不備ではない)。CI の macOS は CPU が少なく、git を同時に走らせる枠が 4 つになる。4 つの枠では、裏の読み(他の worktree の状態など)が使える枠は 1 つだけで、台本が止めている push がそれを握る。台本は「ページが読み終わる」まで待ってから push を放すので、互いに待ち合い、git の通信の天井(180 秒)で切れていた。手元で枠を 4 つにして同じ赤を再現し、台本が裏の読みを push の後に回すよう直した(`e03bc4f56`)。枠 4 つ・既定のどちらでも PASS、両 OS の `gate`(write-left の 5 行を名指し、走ったのは 963 ステップ)も PASS。CI の撃ち直しは WHOLE_RERUN |
| **未実行** | perf(実窓が要る)、実窓の操作、macOS の実機 |

途中の gate で赤が 1 つ出た(Linux だけ): 検索カードの箱が、件数の字の幅の端数のぶん 1px 狭く並べられていた(製品の不備。
`255b95af4` で直した)。

## 1. この枝が入れた、見て気付く変化 — 承認を取っていない物

直した不備のうち、画面の見え方や押した時の挙動が変わる物。どれも不具合を直した結果で、規約か近い決定に沿うが、**この
形そのものはあなたが見ていない**。左が main(base)、右がこの枝(席)。断るなら「断る場合」の commit を外す(手で戻す
物はそう書いた)。

### A1. .git が消えた worktree の改名を断る文

- **前(main)**: ブランチの無い worktree のうち、フォルダは残って中の .git だけが消えた物が対象。そのグラフのチップか左メニューの行を、間を空けて 2 回クリックする(改名の所作)。すると黄の報せ「(木の印)detached cannot be renamed」の下に「This worktree's folder is missing」と出ていた。実際にはフォルダは在る。
- **今(この枝)**: 同じ所作で、2 行目が「It is not a worktree now」になる。見出し、黄の線、OK は同じ。フォルダごと消えた worktree では今までどおり「This worktree's folder is missing」。
- **なぜ変えたか**: 在るフォルダを「無い」と言う誤りを直す。git の一覧は、.git の無い worktree をフォルダが消えた物と同じ語(prunable)で言う。そこでアプリがフォルダを見て分けるようにした。文は、同じ worktree を押した時の報せと行の hover が言う文の、パスより前の部分を借りた。その文のもとはユーザー決定 2026-09-22T07:39「It is not a working copy nowでいいと思った」。working copy を worktree にしたのは 2026-10-06T11:07「worktreeに統一した方が…全体に修正をかけること」と、同 12:05「徹底的に修正して用語ブレは残すな」による。ただ、改名の報せにこの文を使うことはユーザーが決めていない。
- **断る場合**: 断れば、在るフォルダにまた「This worktree's folder is missing」と出る。取り除くのは c9fe49fde の中の改名の報せの分だけ。この commit は W2 の印と hover も持つので、commit ごとは外せない。Words.qml の worktreeRenameWhy の `not-a-worktree` の文を、「This worktree's folder is missing」に戻す 1 か所になる。

- main: グラフの detached のチップを間を空けて 2 回押した後の報せ。2 行目は「This worktree's folder is missing」

  ![](pics/changes/W3-rename-no-git/base.png)
- 席: 同じ所作の後。2 行目は「It is not a worktree now」

  ![](pics/changes/W3-rename-no-git/seat.png)
- main: 報せの部分を 3 倍で

  ![](pics/changes/W3-rename-no-git/base-crop.png)
- 席: 報せの部分を 3 倍で

  ![](pics/changes/W3-rename-no-git/seat-crop.png)

### A2. 別のリポジトリになった worktree を押す・復元する

- **前(main)**: フォルダが別のリポジトリになった worktree が対象。WORKTREES でその行をダブルクリックすると、2 枚目のタブが立ち、その別のリポジトリが普通に開いた。タブは「another」に緑の「topic」の札が付いた形。ここではコミットの無い空のリポジトリで、topic のファイルがその未コミットの変更として出た。また、前回そこに立っていたタブを起動時に復元すると、タブは元の名前「repo」(緑の札 topic)のまま、中身は別のリポジトリ(No commits yet)を見せていた。
- **今(この枝)**: 押すと、タブは増えず今の worktree に立ったまま。黄の報せ「(木の印)topic was not opened / It is not a worktree now — パス」が降り、topic の行に黄の「!」が付く。復元では、タブはリポジトリ自身の worktree(main)に立ち、topic の行に黄の「!」が付く。復元の時の報せは出ない。
- **なぜ変えたか**: 押した worktree と無関係なリポジトリのタブが立つ点と、元のリポジトリの名前で別のリポジトリを見せる点を直す。文はユーザー決定に沿っている。
  - 2026-09-22T04:51「④に関して、元々このリポジトリのものだったのに別リポジトリに化けたケースだと思うので、②に合わせるイメージで」
  - 同 07:27「It is not repo's working copyに合わせてよいとおもう」
  この 2 つで、.git が壊れた時と同じ文になっている。working copy を worktree にしたのは 2026-10-06T11:07 と同 12:05 の用語統一の指示による。復元でリポジトリ自身の worktree へ戻るのは、04:15「フォールバックでmain worktreeに遷移」に沿う。
  ただし、押した時に別タブで開かずに断るかは決まっていない。当時のセッションは最後(07:41 まで)まで「④の着地 — 留まって報せるか、現状どおり別タブで開くか」と訊いたままで、ユーザーの答えは無い。
- **断る場合**: 断れば、押すと別のリポジトリがまた 2 枚目のタブで開き、復元でも別のリポジトリが元の名前のタブに入る。取り除く commit は次のとおり。
  - 31c205c3a:押した所で断る。デザイン規約 §リポジトリを開く の「フォルダが別のリポジトリになっていた worktree も、別のタブで開かずに同じ報せで断る」の文もこの commit
  - 6b3c850d4:復元や戻った時にリポジトリ自身の worktree に立てる
  - 87cffba5e:コメント
  - 902604723:テスト
  ba57a33ac(core: 別のリポジトリを worktree と読まない)も同じ件に属する。ただ、その worktree の未コミット行を別のリポジトリのものとして描いていた誤りも直しているので、外すと別の不具合が戻る。fbab006b8 も別リポジトリへの押下の扱いを含む。

- main: topic の行をダブルクリックした 7 秒後。2 枚目のタブ「another」(緑の札 topic)に空のリポジトリ(No commits yet)が開く(下端の帯は film の字幕)

  ![](pics/changes/W4-another-repository/base.png)
- 席: 同じ形の worktree を押した後。タブは 1 枚のまま、黄の報せ「topic was not opened / It is not a worktree now — パス」が出て、topic の行に黄の !

  ![](pics/changes/W4-another-repository/seat.png)
- main: 前回 topic に立っていたタブを起動時に復元。タブ「repo」(緑の札 topic)の中身は別のリポジトリ(No commits yet)

  ![](pics/changes/W4-another-repository/base-restored.png)
- 席: 同じ復元。タブは repo の main(自身の worktree)に立ち、topic の行に黄の !、報せは無し

  ![](pics/changes/W4-another-repository/seat-restored.png)

### A3. Windows で作れないフォルダ名の worktree add を灰に

- **前(main)**: Windows で、con・aux.x・a|b のようにフォルダ名にできない名前のブランチ(clone の packed-refs や reftable のリポジトリで入ってくる物)を左メニューで右クリックし、WORKTREE を開くと、「worktree add <名前>」が押せる行として出ていた。押すと git がフォルダを作れずに失敗し、失敗の報せで終わる。reftable のリポジトリでは「Create worktree here…」の箱もこうした名前を受け付けていた。押すと git はブランチだけを作ってから失敗するので、ブランチが残った。普通の(files の)リポジトリでは、箱が元から「"con" is reserved by Windows」で断っていた。
- **今(この枝)**: その行は灰になり、手を置くと理由が出る。理由は「Not a folder name on Windows — con is kept for a device」「Not a folder name on Windows — | is not allowed」のような文で、worktree の名前を変える箱が既に使っている文と同じ。「Create worktree here…」の行は今までどおり押せる。reftable のリポジトリでは、その箱も同じ文で名前を断る(ここは絵が無い)。Windows 以外では何も変わらない。
- **なぜ変えたか**: 押せば必ず失敗する行が、押せる形で出ていた不具合の直し。デザイン規約 §worktree を作る に「衝突は押す前に言い(ユーザー決定 —— 行の無効と名前の箱の拒否)」とある。2026-10-25 06:27 にも「worktree add の 3 行も、今できない時は灰色で残して」という決定がある。文言は、名前を変える箱で決まっている文をそのまま使っている。ただ、灰にする理由が新しく 1 つ増える点は決定が名指していないので、絵で確かめてもらう。
- **断る場合**: 行はまた押せる形に戻り、押すと git の失敗の報せになる。reftable のリポジトリでは箱もまた名前を通し、押すとブランチが残る。外す commit は 8abcc768b だけ。

- main: 左メニューの con を右クリックして WORKTREE を開いた所。「worktree add con」が白い押せる行のまま

  ![](pics/changes/G2-windows-folder-name/base.png)
- 席: 同じ行が灰になり、右に「Not a folder name on Windows — con is kept for a device」

  ![](pics/changes/G2-windows-folder-name/seat.png)
- main: ブランチ a|b の同じ行も押せるまま

  ![](pics/changes/G2-windows-folder-name/base-pipe.png)
- 席: 灰になり「Not a folder name on Windows —

  ![](pics/changes/G2-windows-folder-name/seat-pipe.png)

### A4. 変更の無い木に書きかけの文を残して戻った時の行

- **前(main)**: 作業ツリーに変更は無く、コミットの文だけを書きかけで残した worktree へ戻った場面。別の worktree へ移ってから戻っても、別のタブへ移ってからタブで戻っても、右は UNCOMMITTED CHANGES (0) と書きかけの文を出す。それなのに、グラフで光る行は右が読んでいない行だった。worktree で戻ると HEAD のコミットの行が、タブで戻ると一番新しい stash の行が光る。
- **今(この枝)**: 枝はこの場面を変えていない。base と席の絵は 2 組とも同じ。枝が直したのは木に変更がある時の方で、その時は「Uncommitted changes」の行が光る(絵は無い)。変更が無い時の形は問いとして残る。案 A は、どの行も光らせない形。文は見えたままで、矢印キーで辿ると一番上の行から始まる。案 B は、HEAD のコミットに着地する形。右はそのコミットの詳細になり、書きかけの文は隠れる。変更の無い木にはグラフに「Uncommitted changes」の行が無く、押して文へ戻る行が無い。なので文は、木に変更が出るまで見えない。worktree で戻る場面では、案 B でもグラフは今と同じく HEAD の行が光り、右だけがそのコミットに替わる。
- **なぜ変えたか**: 光る行と、右のペインが読む物が食い違っている。デザイン規約 §複数のコミットを選ぶ・§矢印で履歴を辿る は「右のペインは選択に従う」と言う。2026-09-08 03:04 の「WIPが有ればWIP行、無ければ自分が今居るコミット」は、開いた時の着地の優先度の決定で、文字どおり当てれば案 B になる。ただ、書きかけの文が隠れる代償は、その時に量られていない。変更がある時の直し(どの場合も Uncommitted changes の行に着地)は、2026-09-08 02:51 の「汚れている時は全ケース WIP 行に着地」で決まっている。
- **断る場合**: この場面は枝が何も変えていないので、外す commit は無い。何も決めなければ今の形が残る。変更がある時の直し(111060ec7、c86f98634)は決定で済んでいる。

- main: 文を書いて別の worktree へ移り、戻った所。右は UNCOMMITTED CHANGES (0) と文、グラフは HEAD の行「docs: add a guide」が光る

  ![](pics/changes/G3-draft-on-clean-tree/base.png)
- 席: 同じ。違いは無い

  ![](pics/changes/G3-draft-on-clean-tree/seat.png)
- main: 別のタブへ移ってタブで戻った所。右は UNCOMMITTED CHANGES (0) と文、グラフは一番新しい stash「On main: third, with a sketch」が光る

  ![](pics/changes/G3-draft-on-clean-tree/base-tab.png)
- 席: 同じ。違いは無い

  ![](pics/changes/G3-draft-on-clean-tree/seat-tab.png)
- 案 A(worktree で戻る): どの行も光らない。右は今と同じく文を出す

  ![](pics/changes/G3-draft-on-clean-tree/candidate-A-stand.png)
- 案 A(タブで戻る): どの行も光らない

  ![](pics/changes/G3-draft-on-clean-tree/candidate-A-tab.png)
- 案 B(タブで戻る): HEAD のコミット「feat: other」に着地し、右はそのコミットの詳細。書きかけの文は見えない

  ![](pics/changes/G3-draft-on-clean-tree/candidate-B-tab.png)

### A5. 未コミットの行から Shift で選ぶと右がその選択に替わる

- **前(main)**: グラフで「Uncommitted changes」の行を押してから、下のコミットを Shift で押した場面。グラフではコミットの行が何行も光るのに、右は UNCOMMITTED CHANGES とコミットのボタンのまま替わらなかった。もう 1 つは、コミットを 1 つ押してから、左メニューのブランチの行で別のコミットへ飛び、Shift で押した場面。範囲は飛んだ先ではなく、飛ぶ前に押した行から測られていた。
- **今(この枝)**: 右は選んだ数に従って替わる。2 件なら COMPARING (2) と 2 点間の差、3 件以上なら COMMITS (n) と、選んだコミットが変えたファイルの一覧になる。グラフの上に質問の帯(変更を抱えたまま移る時の問いなど)が立っていれば、このクリックで下りる。未コミットの行から離れる素のクリックと同じで、ここは絵が無い。飛んだ後の Shift は、飛んだ先のコミットから測る。止まった操作の後の着地(競合で止まった merge など)の後も、着地した行から測る(絵は無い)。
- **なぜ変えたか**: 前半は、デザイン規約 §複数のコミットを選ぶ の「右のペインは選択に従う」に反していた。後半(飛んだ後の起点)は、枝が規約へ「範囲は、押さずに着いた行からも測る(矢印・検索・左メニューやリンクのジャンプ・止まった操作の着地)」の一文を足して決めた物で、ユーザー決定は見つからなかった。規約の元の文は「直前に押した行からの範囲」だけ。
- **断る場合**: 後半だけを外すなら 24067385f を外し、飛ぶ前に押した行から測る形に戻る。前半を外す commit は a265dc109 で、外すと右は UNCOMMITTED CHANGES のまま残る。ただ、その上に 07a540404(グラフの途中にある別の worktree の未コミットの行から測る時の起点の直し)が乗り、24067385f は 07a540404 の上に乗る。なので a265dc109 を外すなら 07a540404 も一緒に外すことになり、24067385f は書き直しが要る。

- main: Uncommitted changes の行を押し、「feat: finish the topic」を Shift で押した所。stash の行から 5 行が光るのに、右は UNCOMMITTED CHANGES (3) のまま

  ![](pics/changes/G4-range-from-uncommitted/base.png)
- 席: 同じ操作で、右が COMMITS (5) と、その 5 件が変えたファイルに替わる

  ![](pics/changes/G4-range-from-uncommitted/seat.png)
- main: 「docs: extend the guide」を押し、左メニューの topic-a で「feat: finish the topic」へ飛んでから「feat: work kept remote」を Shift で押した所。範囲は飛ぶ前に押した行から測られ、COMPARING (2)

  ![](pics/changes/G4-range-from-uncommitted/base-jump.png)
- 席: 飛んだ先から測られ、COMMITS (3)

  ![](pics/changes/G4-range-from-uncommitted/seat-jump.png)

### A6. HEAD を画面外へ送った時の上端の行の選択の地

- **前(main)**: グラフで複数のコミットを選んでから、HEAD の行が画面の外へ流れるまで下へ送ると、上端に HEAD の行の代わり(main の札が付いた行)が留まる。この行は、最後に押した行が HEAD かどうかだけで地を決めていた。HEAD を選んでいても、最後に別の行を押していれば地が無かった。逆に HEAD を Ctrl で外した直後は、選んでいないのに選択の地を着ていた。
- **今(この枝)**: 上端の行は、HEAD の行そのものと同じ規則で地を決める。選択の中に HEAD があれば選択の地を着て、無ければ着ない。
- **なぜ変えたか**: 上端の行は HEAD の行の代わりとして描かれる物なのに、本物の行と違う地を着ていた食い違いの直し。選ばれた行が選択の地を着ることは、デザイン規約 §複数のコミットを選ぶ が言う。この代わりの行の地について、ユーザー決定は見つからなかった。
- **断る場合**: 上端の行は、最後に押した行に従う形に戻る。外す commit は 9d5cbdf2f だけ。

- main: HEAD の行と下の「filler commit 2090」を選び、グラフを下へ送った所。2090 は光るが、上端の HEAD の代わりの行(main・filler commit 2100)は地が無い

  ![](pics/changes/G5-head-standin-ground/base.png)
- 席: 同じ所で、上端の行も選択の地を着る

  ![](pics/changes/G5-head-standin-ground/seat.png)
- main: HEAD と下の 2 行(2090・2089)を選んでから HEAD を Ctrl で外し、送った所。選んでいない上端の行が選択の地を着る

  ![](pics/changes/G5-head-standin-ground/base-dropped.png)
- 席: 上端の行は地が無く、選んだ 2 行だけが光る

  ![](pics/changes/G5-head-standin-ground/seat-dropped.png)

### A7. プランの見出しの枝名と、走らせた後の選択

- **前(main)**: (1) 土台のコミットに枝 base が立っているプランを開いたままにする。ターミナルで git branch -m base trunk と改名しても、続けて git branch -D trunk で消しても、見出しは「Rebasing onto base」のまま変わらない。(2) プランを開き、一番古い行を drop にする。2 行目(push 済みで origin/main が指す「feat: the fourth step」)を選んで読みながら走らせる。走った後も、選択と右のペインは書き換え前の古いコミット(origin/main の行、6d2eaba5)に残る。
- **今(この枝)**: (1) 改名すると見出しが「Rebasing onto trunk」に変わる。消すと、その場所のコミットの id(7056eb04)に変わる。(2) 走った後、選択と右のペインは同じコミットの新しい版(ローカルの「feat: the fourth step」の行)に移る。
- **なぜ変えたか**: (1) もうその場所に無い枝の名前を言い続けるのは、外の変更に追従しない表示の不具合。この見出しを名指したユーザー決定も規約も見つからなかったので、絵で訊く。(2) main のデザイン規約 §履歴を合流させる に「足す操作は先端へ連れて行き、書き換える操作は同じコミットに留める … rebase / squash / drop / メッセージ編集は書き換わった先を追う(先端へ飛ばすと読んでいた場所を失う)」とあり、main はこれに反していた。プランの実行は rebase なので、(2) は規約の当てはめ(規約の文にユーザー決定の印は無い)。件として訊くのは主に (1)。
- **断る場合**: 断ったら、(1) 見出しは開いた時の枝名のまま残る。外す commit は 236fda7bb(依頼の 9d22d9b8c)と、それを読み込み中のプランにも広げた 6d929acb8。6d929acb8 は、読み込み中に refs が動いた時の run ボタンの push 済みの数も直しているので、外すとそれも戻る。後の 2846b4a32・5c147412f が同じ model に触れるので、revert で衝突を解く必要があるかもしれない。(2) 選択は古い行に残る。外す commit は dad3cf999(依頼の 2f35f83c1)。この commit は、プランの実行だけでなく、単独の rebase・squash・drop の後の選択も同じに直している。外すとそれらも main の姿に戻る(push 済みなら古い行に残り、行が消えたら同じ行番号に来たコミットへ移る)。

- main: 外で枝 base を trunk に改名した後。見出しは base のまま

  ![](pics/changes/N3-plan-header/base.png)
- 席: 同じ時点。見出しが trunk

  ![](pics/changes/N3-plan-header/seat.png)
- main: 改名後の見出しの 2 倍

  ![](pics/changes/N3-plan-header/base-crop.png)
- 席: 改名後の見出しの 2 倍

  ![](pics/changes/N3-plan-header/seat-crop.png)
- main: 外で trunk を消した後も、見出しは base

  ![](pics/changes/N3-plan-header/base-deleted-crop.png)
- 席: 消した後は、見出しがコミットの id 7056eb04

  ![](pics/changes/N3-plan-header/seat-deleted-crop.png)
- main: 2 行目を読みながらプランを走らせた後。選択は origin/main の古い行(6d2eaba5)に残る

  ![](pics/changes/N3-plan-header/base-read.png)
- 席: 同じ操作の後。選択は新しい版の行(上から 2 段目、b17f4bf4)

  ![](pics/changes/N3-plan-header/seat-read.png)

### A8. 空白の多いメッセージを押した時の欄と caret

- **前(main)**: HEAD のメッセージは --cleanup=verbatim で記録した物: 件名と本文の行末に空白があり、段落の間に空行が 3 つ(改行が 4 つ続く)、末尾に空行がある。これを詳細ペインで読み、本文の「wiki」の字を押す。保存の行(commit --amend the message by)は出る(main は件名の行末の空白と本文の末尾を削るので、原文と違うため)。しかし段落の間の空行 3 つは欄に残ったまま。caret は押した所ではなく、本文の先頭(The の前)へ飛ぶ。
- **今(この枝)**: 押した時点で、欄が保存した時に残る形に変わる(段落の間の空行が 1 つに畳まれ、行末の空白と末尾の空行が消える)。保存の行が出る。caret は押した「wiki」の前に留まる(畳まれて行が上へ詰まっても、押した字に付いて行く)。押す前の読む姿は両側とも同じ(記録どおり空行が 3 つ)。
- **なぜ変えたか**: 欄の形: main のデザイン規約「書く欄は、文を欄へ入れる時に保存する形へ変える … 変えたことで原文と違えば、それはその欄の書き換えで、何も打っていなくても保存の行が出る(ユーザー決定)」。元は 2026-11-24T15:24「原文表示にするとクリック時点で変換が走ると理解しているが、「何も打っていないのに commit --amend の保存行が出る」はこのケースでは許容する」。アプリの保存は git に --cleanup=whitespace で渡すので、git は空行の連なりを 1 つに畳み、行末の空白を消す。main はそれを欄に残していたので、欄の形と保存される文が食い違っていた。ここは決定の当てはめ。caret: 押した字から先頭へ飛ぶと押した場所を失う。部品(MessageEditor.setTexts)のコメントも押した字に留めると言っていたが、caret の位置を名指したユーザー決定は無い。だから件としては絵で訊く。
- **断る場合**: 断ったら、押しても余分な空行が欄に残り、caret が本文の先頭へ飛ぶ main の姿に戻る。外す commit は d170a570e(依頼の 29be1cae5。今の枝では件名の頭が fix: に変わっている)と 179b62579(依頼の ffdc79823)。caret を押した字に留める仕組みは d170a570e の中にもある(takeCut)ので、片方だけ外すと main とも席とも違う姿になる。d170a570e は core の split_message の切り方を変えたので、commit 欄の Amend で HEAD の文を取り込む時、止まった操作の文を取り込む時、プランの件名の切り方も同じ形になっている。外すとそれらも戻る。

- main: 押す前の読む姿(空行 3 つ、保存の行なし)

  ![](pics/changes/N4-saved-form/base-before-crop.png)
- 席: 押す前の読む姿(main と同じ)

  ![](pics/changes/N4-saved-form/seat-before-crop.png)
- main: 「wiki」を押した後の窓全体

  ![](pics/changes/N4-saved-form/base.png)
- 席: 「wiki」を押した後の窓全体

  ![](pics/changes/N4-saved-form/seat.png)
- main: 押した後。空行 3 つは残り、caret は本文の先頭

  ![](pics/changes/N4-saved-form/base-crop.png)
- 席: 押した後。空行が 1 つに畳まれ、caret は wiki の前

  ![](pics/changes/N4-saved-form/seat-crop.png)

### A9. 遅い commit の間に打った文が着地後も残る

- **前(main)**: commit 欄に件名を打って commit を押す。pre-commit フックが 6 秒止めている間に、件名の末尾へ「, and more」と打ち足す。commit が着く(記録されるのは押した時の「chore: held by a hook」)と欄は空になり、打ち足した文はどこにも残らない(外でファイルを書いて変更の面を開き直しても、欄は空)。
- **今(この枝)**: commit が着いた後も、欄に「chore: held by a hook, and more」が残る。着いた時に件名と説明が送った文のままなら欄を空にし、送った後に打ち替えていれば、打った人の物として全部残す。
- **なぜ変えたか**: 打っている途中の文はアプリの他のどこにも書かれていないので、消すと取り戻せない。main 自身も、タブを離れて戻った後に着いた commit では、送った後に打ち替えた文を残していた(RepoPage.absorbSpentDraft)。同じ欄で、着く時機によって文が消えるかどうかが違っていた。近い物として、2026-12-18T08:10 にユーザーが貼って指示した指摘がある(詳細ペインの保存について「保存後に選択が新しいコミットへ移る実際の経路では、この消失を許容できない」)。ただし commit 欄のこの場面を名指したユーザー決定は無いので、絵で訊く。
- **断る場合**: 断ったら、着地で欄が空になる main の姿に戻る。外す commit は 7b2363c01(依頼の 6ca791519)。この commit は、commit が走っている間に Amend のチェックを外した時、HEAD の文が普通の commit の欄に入る動きも止めている。外すとそれも戻る(撮っていない)。この commit には動詞 commit-typing の変更と登録表の 1 行も入っている。

- main: フックが止めている間に打ち足した所

  ![](pics/changes/N5-words-kept/base-typing-crop-1040-670-398x230.png)
- 席: 同じ所(main と同じ)

  ![](pics/changes/N5-words-kept/seat-typing-crop-1040-670-398x230.png)
- main: commit が着き、変更の面を開き直した後。欄は空

  ![](pics/changes/N5-words-kept/base.png)
- 席: 同じ時点。欄に打った文が残る

  ![](pics/changes/N5-words-kept/seat.png)

### A10. フックが断った切り替えのログと開いた diff

- **前(main)**: docs/guide.md の diff を開いたまま feature/topic-a へ切り替える。post-checkout フック(git-lfs が入っていない機械の git-lfs のフックと同じく、git-lfs が見つからないと言って失敗する物)が失敗する。上に「Switching failed / See GIT COMMANDS for details.」が出て、GIT COMMANDS が開く(枝は実際には feature/topic-a へ切り替わっている)。しかしログの git switch の行は普通の行で、git の言葉もフックの言葉もどこにも無い。報せのリンクを押しても赤い行は無く、ログ全体が青い枠で囲まれるだけ。中央の diff は開いたまま(guide.md は競合になり、diff は notes.txt の物に替わっている)。左のパネルも畳まれたままで、グラフに戻らない。
- **今(この枝)**: 報せは同じ。GIT COMMANDS に git switch の行が立つ。左端が赤く、右に赤字で exit 1。その下に git の言葉(「Switched to branch 'feature/topic-a'」)とフックの言葉(「This repository is configured for Git LFS but 'git-lfs' was not found on your path.」)が出る。報せのリンクを押すとその行へ送られ、その行が青い枠で示される。開いていた diff は閉じ、普通の切り替えの後と同じく、グラフと左のパネルが戻る。
- **なぜ変えたか**: 報せが送る先に言葉の無い普通の行しか無いのは、N1 と同じ不具合。main の規約「終了コードで答えるコマンドでも、報せが指す時は失敗の行にする」に反し、2026-12-07T11:18 のユーザーの言葉「こちらの設定したエラーメッセージだけでなく、gitエラーメッセージからも読み取れるようにしたい」にも届いていなかった。diff について: main の RepoPage 自身が「HEAD が動くと diff の下の木と index が書き換わるので、中央はグラフへ戻る」と書いている。しかし main は、切り替えが済んだのに後ろのフックが失敗した時を「切り替わらなかった」と扱い、移った後の木の上に diff を出し続けていた。どちらもこの場面(フックが失敗した切り替え)を名指したユーザー決定は無い。報せは「失敗」と言うのに画面は切り替わった後の姿になる、という組み合わせの見え方を含めて、絵で訊く。
- **断る場合**: 断ったら、ログの赤い行と言葉が無くなり、diff が開いたまま残ってグラフに戻らない main の姿に戻る。外す commit は次の 4 つ。96de795b8(依頼の f8e8d6416): git switch の exit 1 を失敗の行にする本体。0dfeed54c(依頼の 9e82ab50f): rebase が同じ形で断られた時の行。撮っていないが、96de795b8 の上に積んである。de4c807e9(依頼の 4eeecdae7): 済んだ切り替えの後ろが失敗したことを、切り替わらなかったことと分けて答える。29fcdb12f(依頼の一覧には無い): その答えを使って画面側で diff を閉じ、グラフへ戻す。この件の『diff が閉じる』はこの commit。de4c807e9 は、後ろが失敗した時も済んだ書き込みの続きをする(リモートから作った枝の upstream、rebase の破棄記録、報せ、ステージ済みの半分をステージに戻す)ので、外すとこの絵より広い所が main の姿に戻る。

- main: 切り替えが断られた直後。diff は開いたまま、ログは普通の行だけ

  ![](pics/changes/N6-landed-failed-row/base-switched.png)
- 席: 同じ直後。diff が閉じてグラフと左のパネルが戻る。ログの上端に、上が切れた赤い縁の行(言葉の最後の行だけ見える)

  ![](pics/changes/N6-landed-failed-row/seat-switched.png)
- main: 報せの GIT COMMANDS を押した後。赤い行もフックの言葉も無く、ログ全体が青い枠

  ![](pics/changes/N6-landed-failed-row/base.png)
- 席: 報せのリンクを押した後。git switch の行が左端の赤・exit 1 で立ち、git とフックの言葉が下に出て、青い枠で示される

  ![](pics/changes/N6-landed-failed-row/seat.png)

### A11. 押し続けた Esc は一番上の 1 つだけ閉じる

- **前(main)**: main では、Esc を押し続けると、OS が送るキーのリピート 1 回ごとに次の物が閉じていた。例えば diff を開いていて、その下に次の 3 つが重なっていると、1 回押し続けただけで全部が続けて下りた: 破棄記録から選んでグラフに仮表示した項目、git コマンドのログのパネル(>_)、右ペインのメッセージ欄の青い枠(グラフの行の hover カードからそこへ送られた時に付く印)。報せのバー(git が失敗した時などに出る、OK で閉じる知らせ)が何枚か溜まっていると、どれも読まないまま全部消え、その後ろで待っていた質問まで取り消された(質問の入力欄に打った文字ごと)。設定画面で git の identity(user.name / user.email)を保存しないまま Esc を押し続けた時も同じだった。1 回目の押下は確かめを出す(保存していない欄のある Git の区分へ移り、見出しの ✕ が白くなって暗い黄色の丸の上に乗り、ツールチップが「Press again to close without saving」になる)。ところがその直後に、リピートが入力を捨てて設定画面を閉じていた。名前を打っている入力欄(ブランチ名の欄など)で右クリックメニューを開いて Esc で閉じた時は、続くリピートが入力欄そのものを取り消し、打った文字が消えていた。
- **今(この枝)**: アプリのどこでも、Esc を押し続けても 1 回押したのと同じになった。閉じるのは押した時に一番上にあった 1 つだけ。その下から出てきた物(次の報せ、後ろの質問、diff の下の仮表示やパネル、メニューの下の入力欄)は、キーを離してもう 1 回押すまでそのまま残る。設定画面に未保存の identity がある時は、押し続けても 1 回目の確かめで止まる。入力を捨てて閉じるのは、もう 1 回押した時だけ。
- **なぜ変えたか**: キーのリピートは OS が自動で送る物で、下から出てきた物を見てから押した操作ではない。それなのに main では 3 つのことが起きていた: 読んでいない報せを読んだことにする、確かめを出したのと同じ押下でその確かめに答える、打った文字を捨てる。デザイン規約には「Esc が下ろすのは一番上の下ろせるもの」とあり、押し続けた時にこの規則が崩れていた所をこの枝が直した。同じ commit が規約に「押し続けた Esc は 1 押し」を書き足した(これはエージェントが書いた文で、ユーザーの決定ではない)。押し続けた Esc についてのユーザーの決定は、発言の記録に見つからなかった。近いのは 2026-12-09 にユーザーが貼った指示で、回数押しのボタンでは「対象キーの自動リピートを回数に加算せず、下位のコントロールにも渡さない」とし、理由を「削除や強制操作を押しっぱなしだけで確定できるため優先して修正する」としている。これは回数押しのボタン(Space / Enter / Return)についての指示で、Esc には触れていない。
- **断る場合**: 受け入れない場合に外す commit は 3784a7bd7。外すと、押し続けた Esc がまた次の物を続けて閉じる: diff・仮表示・ログのパネル・青い枠。設定画面の未保存の identity は確かめの直後に捨てられ、メニューを閉じた Esc が入力欄の文字まで捨てる。ただし報せと質問の 2 つのバーは戻らない。3784a7bd7 を外すと 90b0fd451 が入れた autoRepeat: false が戻り、この 2 つのバーはリピートを無視したまま残るからだ。報せを読まないまま全部消す形まで戻すなら、90b0fd451 の Esc の部分(NoticeBar・AskBar の Shortcut の autoRepeat: false)も外す。後の commit(916552d38 など)が同じファイルを触っているので、外すのは手作業で戻すことになる。

(絵なし — キーの押し続け・一瞬の出来事・競合で、止め絵に写らない)

### A12. 前の物に押したキーが後から出た報せ・質問に効かない

- **前(main)**: main では、報せのバー(git が失敗した時などに出る、OK で閉じる知らせ)の OK にキーボードの焦点がある時に Enter か Space を押し続けると、リピートの 1 回ごとに OK が押されたことになった。後ろに溜まっていた報せも、どれも読まないまま全部消えた。キー(Enter・Space)で押した書き込みがすぐ失敗した時は、そのキーを少し長く押していただけで、出てきた失敗の報せが読まれずに消えた。報せの後ろに質問が待っていた場合は、質問に焦点が移った時にまだ押されているキーが、そのまま質問への答えになった。入力欄のある質問(ブランチを初めてリモートへ送る時に、送り先と向こうでの名前を訊く質問など)では、リピートの Enter が入力を確定して push が出てしまった。入力欄のない普通の質問では、報せを読むために押した Enter を離しただけで(短く押した場合でも)質問のボタンが押されたことになり、誰も読んでいない質問に答えていた。回数押し(決まった回数を押して確かめるボタン)の質問に最後の押下で答えた直後に次の質問が出た時も同じで、そのキーを離しただけで次の質問に答えていた。
- **今(この枝)**: 報せの OK は押した瞬間の 1 回だけに答え、リピートでは何もしない。押し続けても閉じるのは手前の報せ 1 枚だけで、後ろの報せは残る。質問のボタンは、そのボタンの上で押し下げたキーにだけ答える。報せや前の質問に押したキーを離しても、後から出てきた質問には答えない。入力欄のある質問も、リピートの Enter では確定しない。答えるには、一度キーを離してからもう 1 回押す。キーを押している間に質問が回数押しに変わった時は、マウスで押していた時と同じく、離しても答えず、押下を落としたことを知らせる。
- **なぜ変えたか**: 前の物を読むために押したキーや、そのリピートは、後ろから出てきた報せや質問を読んで押したものではない。それなのに main では、読んでいない報せを読んだことになり、読んでいない質問に答えていた。特に入力欄のある質問では、push のような書き込みが意図せず出ていた。押し続けたキーを直接扱ったユーザーの決定は、発言の記録に見つからなかった。近いのは 2026-12-09 にユーザーが貼った指示で、回数押しのボタンでは自動リピートを回数に数えず、下の部品にも渡さないとしている(理由は「削除や強制操作を押しっぱなしだけで確定できるため優先して修正する」)。この枝は同じ考えを、報せの OK、普通の質問、入力欄のある質問へ広げた。
- **断る場合**: 受け入れない場合に外すのは 2 つ。bb07f7224(質問のボタンは、その上で押し下げたキーにだけ答える)と、90b0fd451 のうち OK と入力欄の部分(NoticeFace の isAutoRepeat の判定、AskBar.answerFromForm の InputTimes.repeats の判定、InputTimes.repeats 自体)。外すと元の形に戻る: 押し続けた Enter・Space が後ろの報せを読まないまま次々と閉じ、報せや前の質問に押したキーを離した時に後ろの質問に答え、入力欄のある質問ではリピートの Enter で push が出る。90b0fd451 の 2 つのバーの Esc の部分(autoRepeat: false)は、今の HEAD では 3784a7bd7 が消して held_escape にまとめたので、この件で外す物はない(K1 の側の話)。90b0fd451 が試験用の部品に足した PressHand.systemKey の repeat 引数は、3784a7bd7 の presses::escape も使うので残す。後の commit(1789b48cb・916552d38 など)が同じファイルを触っているので、外すのは手作業で戻すことになる。

(絵なし — キーの押し続け・一瞬の出来事・競合で、止め絵に写らない)

### A13. 手が少しぶれたクリックも 4 か所で効く

- **前(main)**: main では、一覧の中にある次の 4 つを押した時に、押してから離すまでに手がわずかに動くと(OS が決めるドラッグ開始の距離、数ピクセル)、一覧がその押下を取り上げてスクロールし、クリックが取り消されて何も起きなかった。4 つとは次のとおり: グラフの末尾の『Load N more commits』、グラフの行の名前のチップから開くカード(そのコミットの名前を並べる一覧)で、名前の下にある対になる相手(追跡先など)の行、diff の行ごとのステージの印(+ / −)、rebase のプランの行の動詞。その結果、それぞれ、次のコミットが読み込まれない、相手へ移らない、その行がステージされない(またはステージから外れない)、動詞のメニューが開かない、になった。グラフでは、『Load N more commits』の所を掴んで上下にドラッグすると、一覧ごとスクロールした。グラフの行やファイルの行のような行そのものは、main でも既に手のぶれを無視していた。
- **今(この枝)**: 4 つとも押下を一覧に渡さなくなった。手が少しぶれても、離した所が同じ部品の上ならクリックとして効く。次のコミットを読み込む、相手の名前があるコミットへ移る、その行をステージする(またはステージから外す)、動詞のメニューを開く。『Load N more commits』を掴んでドラッグしても、グラフはスクロールしない。ホイールとスクロールバーでは、これまでどおりスクロールする。
- **なぜ変えたか**: ぶれたクリックが何も言わずに消えるのは不具合。同じ一覧の行は、プロジェクトの覚え書き(.claude/rules-refs/app-ui.md)にある「行は渡されたドラッグを手放さない」という規則で、既にぶれを無視している。この 4 つはその規則から漏れていた(この規則はエージェントが書いた物で、ユーザーの決定ではない)。手のぶれについても、末尾の表示を掴んでスクロールすることについても、ユーザーの決定は発言の記録に見つからなかった。
- **断る場合**: 受け入れない場合に外す commit は 540821d3f。外すと元の形に戻る: この 4 か所では、手が少しぶれたクリックが何もしなくなり、『Load N more commits』を掴んでドラッグするとグラフがスクロールする。後の commit(07a540404 など)が同じファイルを触っているので、外すのは手作業で戻すことになる。

(絵なし — キーの押し続け・一瞬の出来事・競合で、止め絵に写らない)

### A14. 押してから git までに外で変わったら断る押下が増えた

- **前(main)**: 押してから git が実際に走るまでには間がある(前の書き込みの順番待ちや、git の前に行う読み込み)。main では、その間に窓の外(ターミナルなど)で状態が変わると、押した操作がそのまま新しい状態の上で走っていた。変わる物は、merge・rebase・cherry-pick・revert の開始や進行、ブランチの切り替え、コミットの追加。例えば次のことが起きた。別の目的で打ったコミットの文で、外で始まった merge が終わってしまう。reset・Unstage all・stash が、その merge を何も言わずに下ろす。hard reset が捨てる変更を破棄記録へ写している間に入ったコミットが、reset で捨てられる。merge、squash・drop、rebase の画面のプランが、外で切り替えた先のブランチを書き換える。止まった操作のカードで押した Abort が、やり直された別の merge を取り消す。ブランチが切り替わったら何もせずに断る仕組みは、main にも一部あった。ただし、その確かめが git の前の読み込みより先にあったので、読み込みの間の変化は見逃していた。
- **今(この枝)**: 次の押下は、押した時に画面が見せていた状態と今の状態が違えば、何もせず、main にある文で断る(見出し / 下の行の順。ブランチの無い所で押した物は、下の行が「HEAD is no longer detached.」/「HEAD is on another commit now.」になる)。
  ・コミット・amend(8c3cf5cf6・6bc5a4eb9・2f2834d3a・acfbd42da): 外で merge などが始まっていたら「The commit was not made」(amend は「The commit was not amended」)/「You are still merging. Finish it or put it down first.」(merging の所は、始まった操作の語になる)。止まった merge を終わらせるコミットで、その merge が外で終わっていた、または別の merge に替わっていたら、同じ見出し /「The merge is no longer in progress.」。どちらの場合も打った文は残る。amend を押してから git が走るまでに外でコミットが入ったら「The commit was not amended」/「<ブランチ> is on another commit now.」
  ・reset(8c3cf5cf6・2f2834d3a): 外で操作が始まっていたら「Nothing was reset」/「You are still merging. …」。hard reset が、捨てる変更を破棄記録へ写している間にコミットが入ったら「Nothing was reset」/「<ブランチ> is on another commit now.」
  ・右ペインでの HEAD のメッセージの保存(f93c537ec・9d4deabd5): 外で操作が始まった、または進んだら「The history was not rewritten」/ その操作についての行。外でブランチを切り替えたら「The history was not rewritten」/「<ブランチ> is no longer the current branch.」
  ・Unstage all・stash(f93c537ec・acfbd42da): 外で merge などが始まっていたら「Nothing was unstaged」/「Nothing was stashed」/「You are still merging. …」。画面に出ていた操作が外で終わった、または替わった時も、その操作についての行で断る。stash が未追跡のファイルを含めるために index へ足した後で断った時は、足したファイルを index から外す。
  ・merge・cherry-pick・revert(f93c537ec・a3a7b047f): 押した後に外でどれかの操作が立っていたら、何もせずに断る(ブランチの無い所で止まった rebase の中だった場合も)。文は「Nothing was merged」(cherry-pick・revert も同じ形)/「You are still reverting. …」など。merge は、押した後に外でブランチを切り替えた時も「Nothing was merged」/「<ブランチ> is no longer the current branch.」。
  ・rebase・squash・drop・pull・Stage all・Mark all resolved(d963d8f22・acfbd42da): 外で操作が始まっていたら、見出しは順に「Nothing was rebased」「The history was not rewritten」「Nothing was pulled」「Nothing was staged」、下の行は「You are still merging. …」。止まった rebase の上で押した Stage all・Mark all resolved は、その rebase が次の段へ進んでいたら「Nothing was staged」/「The rebase is on another commit now.」
  ・squash・drop・下のコミットの reword・rebase(a3a7b047f・2f2834d3a): 外でブランチを切り替えたら(同じコミットの上の別ブランチへの切り替えも)「The history was not rewritten」(rebase は「Nothing was rebased」)/「<ブランチ> is no longer the current branch.」
  ・rebase の画面のプラン(5c147412f): 外で同じコミットの上に別のブランチを作って移ったら「Nothing was rebased」/「<ブランチ> is no longer the current branch.」
  ・止まった操作のカードの Abort・Skip・Continue(11b7bb175・9f21b214c): 次の時は「Nothing was done to the merge」(rebase・cherry-pick・revert も同じ形)/「The merge is no longer in progress.」で断る: 外でその merge や rebase をやり直していた時、1 コミットだけの cherry-pick・revert が終わって別のコミットの物が立っていた時。
  ・別のブランチへ移る時に、止まった操作を下ろすかを訊く質問(2a757380c): 質問の後に外で別の操作に替わっていたら「Did not switch to <ブランチ>」/ その操作についての行。
  ・回数押しの物(5c147412f・11b7bb175 の一部): rebase の画面の実行ボタンを押している途中で外で別のブランチへ移った時、止まった操作のカードの出口を押している途中で別の merge・rebase に替わった時は、それまでの押下を落とす。落とし方と知らせ方は、押している間に的が変わった時の main の形のまま。
- **なぜ変えたか**: 押した時に画面が見せていた状態と違う物に git を当てると、ユーザーが選んでいない結果になる(merge が別の目的の文で終わる、入ったコミットが消える、別のブランチが書き換わる)。そうならないよう、何もせずに断り、何が変わったかを 1 文で言う。これは 2026-12-13 のユーザーの依頼「書き込み系のコマンド発行について、隙間で外乱が入っても失敗しないようにして欲しい」に沿った物。同じ依頼で「断る対象に追加したものと、断った時のメッセージを見せて」とも頼まれているので、ここに一覧にした。同じ依頼の「結果のメッセージがコミットハッシュとかになるのはNG」にも合っている。断る文が名指すのはブランチ名か操作の名前で、コミットのハッシュは出ない。2026-12-12 にユーザーが貼った指示「安全性の判定に必要な情報を取得できなかった場合は、理由を知らせて操作を断ることを許容する」の範囲でもある。断る時の文は、どれも main に既にある文で、新しい文言はない。ブランチが変わった時に何もせず断ることとその文は、コード(ReportWords の head-left)のコメントにユーザーの決定と記されている。
- **断る場合**: 受け入れない場合は、上の各場面で、押した操作が外で変わった後の状態の上でそのまま走る形に戻る。回数押しの 2 か所でも、外で的が替わった後の押下がそのまま数えられる形に戻る。外す commit は 12 本で、新しい方から順に 9d4deabd5, 5c147412f, acfbd42da, d963d8f22, a3a7b047f, 9f21b214c, f93c537ec, 2f2834d3a, 8c3cf5cf6, 6bc5a4eb9, 2a757380c, 11b7bb175。前の commit の仕組みの上に作られた commit があるので、外すならこの順に外す。文は後の 6979c5a53 が Words から ReportWords へ移したので、外すのは手作業で戻すことになる。

(絵なし — キーの押し続け・一瞬の出来事・競合で、止め絵に写らない)


### 決定が既にあった物(確かめのため)

撮って、発言の記録に同じ形の決定があった物。訊き直さない。

- **消えた worktree の行を押した時の断り方**: タブは増えず、今のタブも今立っている worktree に立ったまま。グラフの上に黄の報せが降りる。見出しは「(緑の木の印)gone was not opened」、2 行目は「The folder is gone — (フォルダのパス)」。.git が壊れた時の 2 行目は「It is not a worktree now — パス」、git が答えなかった時は「git did not answer in time — パス」。押した行の先頭には黄の「!」がある。gone の行の「!」は、git の一覧がフォルダの無い worktree と言うので main でも押す前から付いていた。.git が壊れた物などに新しく付くのは W2 の件。
  - 決定: 押した所とは別に 2 枚目のタブが立ち、どの worktree が開けなかったか、なぜ開けなかったかを言わない不具合を直す。ユーザー決定はどれも 2026-09-22 のセッション 8faa8208 で出ている。 - 04:15「worktreeへのswitchが失敗した場合、フォールバックでmain worktreeに遷移 & 失敗事由を黄メイン警告としたい」 - 04:29 当時のセッションは 2 つ訊いた。1 つ目は「別の worktree に立っている時に失敗したら動かないか、常に自身の worktree へ飛ぶか(動かないを推奨)」、2 つ目は「! の付いた行を押せなくするか(押せるままを推奨)」。答えは「1, 2 それぞれグラフ上のメッセージにしたい」 - 04:37「緑の木アイコンをインラインで」
  - 絵: [main: gone の行をダブルクリックした 7 秒後。2 枚目のタブ「gon](pics/changes/W1-gone-worktree/base.png) / [席: 同じ押下の後。タブは repo の 1 枚のまま、黄の報せ「gone wa](pics/changes/W1-gone-worktree/seat.png)
- **開けない worktree の黄の ! と hover の理由**: 開けなかった worktree には全部、黄の「!」が付く。付くのは左メニューの行と、操作パネルの WORKTREE カードの行。錠と重なった時も「!」。行に手を置くと、パスの代わりに報せの 2 行目と同じ文が出る(「The folder is gone — パス」など)。開いた段の「Folder is gone」の行は無くなった。断った事はタブが覚え、印はその worktree が開くか一覧から消えるまで残る。git の一覧がその worktree を .git の無い物と言った時は、以後は一覧の言う事が出る。タブが覚えているだけなので、アプリを起動し直すと、押し直すまで印は出ない。
  - 決定: 押して断られた worktree が見て分からず、理由もパスしか出ない点を直す。ユーザー決定は 2026-09-22(セッション 8faa8208)の 2 つ。 - 04:38「開けなかったものは左パネル上全部黄!にして、なんでそうなったかをhoverに乗せて欲しい hoverメッセージはパネルに出るものと同じにしたい」 - 07:27「Folder is gone は何に対する警告か」への答え「！が異常を語っているし、hoverにメッセージも有る。これは冗長に思われるため消して」 操作パネルのカードは、もともと左メニューの行と同じ印を着ける作り。main でも prune の対象の ! は写していた。それに従っただけ。
  - 絵: [main: gone の行を開いて手を置いた所。段に黄の「Folder is g](pics/changes/W2-worktree-mark/base.png) / [席: 同じ所。「Folder is gone」の行は無く、補足は「The fol](pics/changes/W2-worktree-mark/seat.png)
- **書き込み中でも別 worktree のブランチへ行ける**: 同じ時でも、ダブルクリックでそのブランチを持つ worktree へタブが移り、メニューの「Open (worktree 名)」も押せる。移った先から元の worktree へ戻る押下も、元で commit が走っていても通る。次の最中は今までどおり待つ。
  - 決定: この worktree の書き込みと関係の無い移動まで止めていた不具合を直す。ユーザー決定は 2 つ。 - 2026-11-28T11:42「リモートブランチの削除中に、それとは明らかに関係しない内容に関する操作が妨げられないこと」と、続く発言「例えばタグの削除とかそういう操作も含む」(デザイン規約 §メニュー の「関係しない行は止めない」) - 2026-11-30T10:45「「灰 -> 押せるようになった」系のデザインに関しては、以前も示した通り、整合性が担保されているなら全部承諾扱いとしてよい」
- **復元で消えていたロックの worktree に ! が付く**: タブは同じく main で開く。spike の行は錠の代わりに黄の「!」になり、手を置くと「The folder is gone — パス」と出る。
  - 決定: 開けなかった worktree が見て分からない不具合を直す。git はロックした worktree のフォルダを見ないので、一覧はこれを言わない。ユーザー決定は 2026-09-22T04:38(セッション 8faa8208)「開けなかったものは左パネル上全部黄!にして、なんでそうなったかをhoverに乗せて欲しい hoverメッセージはパネルに出るものと同じにしたい」。錠と重なっても、この「全部」に入る。
  - 絵: [main: 復元の後の全景。タブは main に立ち、spike の行は錠のまま](pics/changes/W6-restored-from-vanished/base.png) / [席: 同じ復元の後の全景。spike の行に黄の !](pics/changes/W6-restored-from-vanished/seat.png) / [main: WORKTREES の行を 3 倍で。spike は錠](pics/changes/W6-restored-from-vanished/base-crop.png) / [席: WORKTREES の行を 3 倍で。spike は黄の !](pics/changes/W6-restored-from-vanished/seat-crop.png) / [main: spike の行を開いて手を置いた所。補足はパスだけ](pics/changes/W6-restored-from-vanished/base-hover.png) / [席: 同じ所。補足は「The folder is gone — パス」](pics/changes/W6-restored-from-vanished/seat-hover.png)
- **書き換え中に左メニューでダブルクリックした時の報せ**: 左メニューのダブルクリックも、グラフと同じ入口を通る。移動はせず、「Did not switch to <名前>」の報せを、理由「Wait for the running command」と一緒に出す。WORKTREES の行のダブルクリックは今までどおり通る(別の worktree へ移るだけで、この木には何も書かないため)。タグの行のダブルクリック(新しいブランチの名前の箱を開く所作)は今までどおりで、箱は開かず、何も言わない。
  - 決定: 押しても何も起きない形は、押したことが失われたように見える。これを直すようにという決定が 2 回出ている。2026-11-28 09:39「何も起きないのはNGに見える switch出来なかった旨知らせを出すべき」(gone/main をダブルクリックした件)。2026-12-06 11:58「グラフでダブルクリックしてもswitch or moveできないが何も起きない」…「報せを出すように修正して欲しい」。どちらの決定も左メニューを名指してはいない。ただ、左メニューのダブルクリックも同じ「移動」の所作なので、この決定に従う直しになる。
- **検索カードの入力箱の幅を決めた 160 に戻す**: 箱は、何も打たない時は 160。グラフの一覧が 640px より狭い時は一覧の幅の 1/4(一覧 480 なら 120、320 なら 80)で止まる。カード全体も 4px 細くなる。長い語を打つと、箱は語の幅ちょうどまで広がる(Linux でも欠けない)。
  - 決定: 2026-11-17 23:58 の回答「基本1/4でいいが、検索欄に関しては差異をshotsで示せ」で、検索欄は 160、狭い所では置き場の 1/4 と決まった。2026-11-18 16:38 には「初期天井サイズは今以上に広げる必要が無いと判断する」とある。値は決定どおりで、直したのは誤りだけ。カードは中の行の余白(左 8・右 4)を左右とも 8 と数えていて、余った 4px が箱へ回っていた。Linux の 1px は main の不具合ではない。この 4px の直し(d5c271c1d)を入れると、Linux でだけ数の欄の端数(23.39px)が箱から削られ、打った語より 1px 足りなくなった。それを同じ枝の 255b95af4 が直した。打った語に枠が広がり切らない形は、2026-11-18 16:38 の「長い文章を入れてるのに枠が適切に広がり切らないなら、これは退行では？」に当たる。
- **reset が断られた時、ログに断った行と理由**: 報せの文は同じ。ログの最後に、big.bin を写そうとした git(add)の行が立つ。左端が赤く、右に赤字で exit 128。その下に git の言葉が 4 行出る(フィルタの本体 absent-filter-that-is-not-here を起動できない、等。最後の行「fatal: big.bin: clean filter 'absent' failed」がファイルを名指す)。報せのリンクを押すと、その行を見せてログが開き、その行が青い枠で示される。報せが出た瞬間、左下の GIT COMMANDS が赤く明滅する(失敗の行がログに在る他の報せと同じ)。
  - 決定: 報せが「GIT COMMANDS を見よ」と送るのに、送った先に言葉の無い普通の行しか無いのは不具合。main のデザイン規約は、まさにこの断り(写しを git が断ったので撃たなかった reset --hard、ReportKind::CopyRefused)について「理由は git の言葉に在るので see GIT COMMANDS を足す」と書いている。同じ規約と gitの扱い は「終了コードで答えるコマンドでも、報せが指す時は失敗の行にする — 言葉の無い答えの行を報せが指すと、読む人は何も見つけられない」とも書いている。main はこれに反していた(写しの add の exit 128 を答えとして読み、言葉を残さなかった)。ユーザー決定は 2026-12-07T11:18「こちらの設定したエラーメッセージだけでなく、gitエラーメッセージからも読み取れるようにしたい」と「gitコマンドの発行結果がエラーだったケースは、discards同様git commandsを光らせて欲しい」。赤い行と git の言葉は前者の、明滅は後者の当てはめで、新しい判断は要らない(絵は確認用)。2026-11-10 に別の場面で「see GIT COMMANDSで見たって何も出てなくない？」とも言っている。
  - 絵: [main: 報せの GIT COMMANDS を押した後。ログは普通の行だけで、](pics/changes/N1-copy-refused-row/base.png) / [席: 同じ操作の後。ログの最後に、左端が赤く exit 128 の行と git ](pics/changes/N1-copy-refused-row/seat.png) / [main: 報せが出た直後の左下 GIT COMMANDS(灰のまま)](pics/changes/N1-copy-refused-row/base-blink-crop.png) / [席: 同じ瞬間、左下 GIT COMMANDS が赤く光る](pics/changes/N1-copy-refused-row/seat-blink-crop.png)
- **プランの reword の保存ボタンに出る顔**: 書き換えるコミットの作者の顔が出る。自分のコミットなら自分の顔 1 つだけ。他人(deps-bot)のコミットなら、その人の緑の顔が前に出て、後ろに自分(committer)の顔が少し覗く 2 つ重ね。
  - 決定: 2026-11-25T16:17 のユーザー決定「出来るコミットとしては多分Bの方がデータに近いんだよね？ であればBの方がよい ただし、多くなる・狭いケースを考えて、アイコンは重ね式にして欲しい」— ボタンの顔は、出来るコミットに記録される author と committer を重ねて出す。main 自身もこの保存ボタンのコメントで「git は author を保ち、押した人を committer に入れるので、committer の顔に、author が別人ならその顔を重ねる」と書いている。プランの reword で出来るコミットの author は、書き換える元のコミットの作者。HEAD の作者を出す main は、記録される人と違う顔を出していた。決定と main のコメントの当てはめで、新しい判断は要らない(絵は確認用に撮った)。
  - 絵: [main: 第三者 deps-bot のコミットを reword。HEAD の作](pics/changes/N2-reword-face/base.png) / [席: 同じ場面。deps-bot(緑)の顔が自分の顔に重なる](pics/changes/N2-reword-face/seat.png) / [main: 上のボタンの 3 倍](pics/changes/N2-reword-face/base-crop-1040-318-396x46.png) / [席: 上のボタンの 3 倍](pics/changes/N2-reword-face/seat-crop-1040-318-396x46.png) / [main: 自分のコミットを reword。それでも HEAD の作者(ピンク)](pics/changes/N2-reword-face/base-own.png) / [席: 同じ場面。自分の顔 1 つだけ](pics/changes/N2-reword-face/seat-own.png) / [main: 自分のコミットの時のボタンの 3 倍](pics/changes/N2-reword-face/base-own-crop-1040-318-396x46.png) / [席: 自分のコミットの時のボタンの 3 倍](pics/changes/N2-reword-face/seat-own-crop-1040-318-396x46.png)

## 2. 提案 — 決まっていない見た目・挙動の問い

(撮影中。次の push で、この節と `leftovers-2026-12-20-proposals` が入る)

## 3. 文だけで訊く判断

絵で訊く問いは §1・§2 にある。ここは絵を添えない問い — 今の形のまま確定するだけの物と、開発の手順・依存・外部への投稿・
機能の範囲。多くは [P3-確認事項](../internal-docs/P3-確認事項.md) か [P5-確認事項](../internal-docs/P5-確認事項.md) の
項に、今の形・選ぶ物・代償・放置した時が書いてあり、括弧の節の名前で引ける(それ以外の置き場は各項に書いた)。**急ぎは無
い**。答えが無い間はどれも今のまま動く。

### 3-1. 確定してよいか(今の形のまま決めるだけ)

| 項 | 今の形 | 置き場 |
|---|---|---|
| DISCARDS の席が、捨てた直後に明滅する回数 | 2 回(10-04 にあなたが選んだ回数。P3 にはあなたの決定として「暫定で、使って見て決める」とある。変えるなら GIT COMMANDS の席の明滅も揃えるか) | P3 §破棄記録と復元 |
| worktree を作ると、作ったタブがすぐその worktree に移る | 移る(絵と一緒に示したが、この点への明示の答えは無い) | デザイン規約 §worktree を作る、`RepoPage.absorbWorktreeAnswer` のコメント |
| 古い git を選んでいる間、設定画面の版のチップと文が黄のまま立つ | 立つ(11-11 にあなたが未決として残し、12-17 にこの画面を含む絵へ「この形でよい」と答えた。これで決まったと読んでよいか) | P3 §要判断 |
| 左メニューの行は離上で答える(グラフの行は押下) | 離上(押下は名前を掃いて選ぶ始まりも兼ねるため。12-09 にあなたが貼った仕様も、この分担を保つとしている) | P3 §app |

### 3-2. 選んでほしい物

- **依存の更新**(P3 §開発環境(依存の更新)): 12-20 の時点で `cargo update` で動く crate が 34(lock を書き換えない試
  しで確認)。上げるなら 1 回の land にまとめる(CLAUDE.md §Git 運用のタグで挟む)。新しい版を一定日数待ってから取る設定
  (`registry.global-min-publish-age`)を置くかも同じ節。12-20 の時点で 14 日にすると、勧告を 3 つ消した serde_json
  1.0.157 が 1.0.156 へ戻った。
- **dev ビルドのデバッグ情報を削るか**(P3 §開発環境(ビルドの成果物)): core のテストを素から組んだ置き場が 4.4 GB →
  2.2 GB(Windows)。代わりに、デバッガで止めた時に変数が見えなくなり、バックトレースの依存の crate の段から行番号が消え
  る。perf の rig と本体 checkout に積もる旧世代の掃除も同じ節。
- **自動圧縮の位置を 600k → 400k に下げるか**(P3 §開発環境(自動圧縮の窓)): 測り方と数は節にある。
- **worktree の置き場を選ばせるか・bare の worktree から作れるようにするか・`worktree remove` とブランチの削除をまとめるか・
  止まった操作の質問バーに「新しい worktree で行く」を足すか**(P3 §worktree を作る)。
- **周りの行が変わった hunk の復元を、3-way で作業ツリーへ直に戻すか**(P3 §破棄記録と復元 の案 A / B / C。決めなければ
  A = 今のまま stash の entry。この枝の推しは B: 周りが変わった時だけ 3-way を試し、衝突すれば今どおり entry)。
- **読んでいたコミットが消えた時の「読んでいたブランチ」の定義**(P3 §参照していた行が消えた時の着地)。
- **`git lfs install` をしていない機械でも帯で警告するか**(P3 §要判断)。
- **cherry-pick / revert の複数選択・`rebase --onto`・merge の旗(`--no-ff` 等)**(P3 §要判断)。複数選択にすることはあ
  なたが決めてあり、残るのは複数を受ける行をメニューのどこに置くかの意匠。
- **アドバンス検索、`description:` だけ先に出すか、窓の外を探すか**(P3 §アドバンス検索)。機能そのものは後に回すと、
  `description:` を先に出すかは据え置くと、どちらもあなたが決めてある。作る時に決めればよい。
- **コマンドログを操作ごとにまとめて見せるか・設定した git が起動時に答えなかったことを帯で言うか**(P3 §app)。
- **起動と常駐を縮める残りの手**(P3 §性能): code 表記の多言語の字の測定が実窓の起動ごとに約 0.2 秒・約 56MB を払う件、
  qmlcachegen をビルドに足す件、右ペインの出ていない側を出る時に建てる件、`NavIcon` の派生値を関数へ替える件、タブの切り
  替えで去るページと来るページが 1 ターン重なる件。どれも今は予算の内側で、やらなくても合否は変わらない。
- **計測の読み方**(P3 §性能): fps が足りない run を機械のせいとして拒む今の形でよいか、操作応答の予算を初回の 1 クリックで
  読むか分布で読むか。
- **git 1 本ごとの `conhost.exe` をやめるか**([ハング調査](../internal-docs/ハング調査.md) の要判断): 動詞 1 run の所
  要時間の約 3 割がこれ。やめる形は、アプリが隠れ console を 1 つ持って git に継がせる形で、窓が cargo の console に入る
  今の決まりとの取り合いと、Qt のログ・console の制御イベント(Ctrl+C など)への影響を先に確かめる。
- **gate の天井(600 秒)の待ちを減らす次の手**(ハング調査 の先頭の要判断): 数席の gate が並走し続けるのを平常として、
  全席に効く順に候補を並べてある。
- **横ホイール 1 ノッチの送り(60px)を `Metrics` のトークンにするか、グラフ(`GraphList`)だけが持つ払いの減速と最大速度
  の値を消すかトークンにするか**(P3 §要承認)。
- **反映の列で止まった先頭を何で見分けて外すか**(P3 §xtask に残っているもの)。
- **`linux::witness`(役目の終わった採取の仕組み)を外すか**(P3 §開発環境(Linux コンテナ))。
- **配布物**(P5): webp / tiff / avif の画像の diff を描くために Qt の画像プラグインを同梱するか(§1)、窓メニューの
  `移動` / `サイズ変更` と Snap Layouts をどうするか(§10)、Qt のカスタムビルド(§14)、同梱する構文定義の帰属表示と、
  syntect の構文の集合を絞るか(§15)。

### 3-3. 外部への投稿(あなたのアカウントが要る)

- **tree-sitter-highlight の層の順の不具合を報告するか**(`vendor/tree-sitter-highlight/UPSTREAM-REPORT.md`、P3 §要判
  断): 上流の方針でエージェントは issue を開けない。文書はあなたの言葉の材料として置いてある。上流が求める、読み手がそのま
  ま撃てる再現(`tree-sitter highlight`)には tree-sitter の CLI が要り、入れるのはダウンロードなので許可が要る。出さなけれ
  ば、上流が自分で直すまで同梱の写しを外せない。
- **qtbridge の 2 点を Qt の JIRA へ起票するか**(P3 §要判断)。
- **tree-sitter-nix の export の件**(P3 §要判断): 上流 master では直っているが、その版は crates.io に出ていない。選ぶの
  は、公開を頼む issue を出す(あなたが出す)/ 直した `parser.c` を `vendor/` に同梱する(依存の変更)/ 公開を待つ(決め
  なければこれ)。害は Windows の exe に要らない export と `.lib` / `.exp` が残ることだけ。

### 3-4. この枝が決めた細部と、この枝が直せなかった物(今の形のまま残した)

- **押した後に端末で始めた bisect は、どの書き込みも止めない**(`integrate::StopSeen` のコメント)。他の操作(merge・
  rebase 等)なら断るが、bisect は git 自身が同じに動くので通している。一方、グラフの merge・rebase・pick・reset の行は
  bisect の間は灰で、rebase の画面のプランも断る。押下と灰の行で扱いが違うのをこのままにするか。
- **外で止まった rebase がある所で押した時の言い方が 2 つある**: rebase の画面のプランは「rebase が進行中」と言い、
  merge・squash・commit 等は「`main` is no longer the current branch.」と言う(後者の文はあなたの決定)。どちらも事実だ
  が、揃えるか。
- **一覧の中の Qt 自身のボタン(diff の行の中・設定画面)は、手がぶれたクリックを一覧のスクロールに取られる**: 自前の部品
  は直した(§1 の A13)。Qt のボタンには一覧へ押下を渡さない設定が無く、部品ごとには直せない。直すなら一覧の側に
  `acceptedButtons: Qt.NoButton` を置く形(P3 §要承認 の `GraphList` の項の案 C と同じ手)を、diff と設定画面の一覧にも当
  てることになる。

### 3-5. 手元の掃除(消すのはあなたの判断)

- 本体 checkout の `.git/objects/pack` に、`.idx` の無いゴミの pack が 22 個(約 25MB)。枝は、別の keep 枝
  `keep/qml-widgets-mixed-perf-20261113` に丸ごと含まれる `keep/qml-widgets-perf-20261113` と、main が別の道で直したので要
  らない `keep/shown-hidden-baseline`。
- 他の席の `target` に残る調査用の置き場(席 c の `dumpread`・`maptest`・`tools/qt-debug-6121`、席 a の `wob`、席 b の
  `gap` など)と、`%LOCALAPPDATA%\CrashDumps\platitude-gg` の dump 3 本(合わせて約 5.8GB)、共有の qmlcache。dump と
  qmlcache は P3 §app の Qt6Qml.dll の項の物で、dump は Qt へ報告するならその材料(消すのは報告の後)。
- 席 a の `target` にある手作りの実験用ビルド置き場(`ab`・`amp`・`awake-repro` など)、`%TEMP%` の古い dump(10 月の
  `vmwp.DMP`・`wslservice.DMP`)。

## 4. 範囲外にした物

- **hook を緩める件**(エージェントは自分を縛る hook・安全確認を緩められないので、決めるのはあなた): セッションの git の
  `pack-refs` を main の所で止めずに通すか(P3 §xtask に残っているもの)、board を開く依頼を語で読む hook(`hook::board`)
  が「board を開いた上で…」のような言い方を依頼と読めず `shots open` を拒む件、release の exe を `ls` / `cp` で読むだけの
  行もアプリの起動として拒む hook(`hook::launch`)の件。どれも直せば hook が通す物が増えるので、緩めるかどうかの判断にな
  る。
- **一覧の中の Qt 自身のボタンが、手のぶれたクリックを失う件**(§3-4)。
- **P3 の UX の問いのうち、訊いた上でユーザーが保留にした物**は、保留のまま P3 に残した(勝手に実装していない)。例: 最小
  窓で `edit` の停止の出口カードの下の行がスクロールの先に隠れる件(P3 §要判断、11-22 に保留)、diff のパネルの押せる物の
  装い(P3 §見た目の宿題)。

## 5. 作業の進め方と、手元に残した物

- 記録の起こし方: 確認事項の各項と会話記録の言及を 1 件ずつ「不備か・今もあるか・直し方」に起こし、事実はコードと git で
  確かめた。直した物の多くは「直す前に赤くなるテスト」を足してある。
- 進め方: 直す組と、その組をレビューする担当を分け、レビューの指摘で直し直した。最後に枝を領域ごとに通しで 2 回読み(1 回
  目はその時の枝の全体 394 commits、2 回目はその後に入った 191 commits)、その指摘も直した。
- 自分の誤りで直した物: 行幅の検査を入れる時に、main に元からあった 120 字超えの QML の行 93 行まで詰め直していた(うち
  80 行は 62 ファイルへの一斉の整形。規約は「一斉整形は無し」)。元からの行は main の形へ戻し、検査は「既存の超過をファイ
  ルごとの本数で固定し、増やさない」形にした(`crates/xtask/width-baseline.txt`)。
- 席 f の `target/audit/` に作業の記録(git の外)がある: 記録 `r1/`、各組の報告 `r2/`、ユーザーの発言の抜き出し、
  絵の元(`pics/`)。消してよい。中に作業用の worktree(`target/audit/lane-*`)が残っていれば、先に `git worktree remove`
  で外す。


基準は main `dc2c3f91d`。括弧の sha は `git log main..HEAD` の短縮 9 桁で、主な commit だけ。依存(crate・vendor)・意匠素材・
`Theme.qml` / `Metrics.qml` の値は変えていない(`Metrics.qml`・`platitude.rc` はコメントだけ、vendor は報告の下書きの
文書だけ)。

## 6. 何が変わったか — 直した物

### 書き込みが押した時の状態に縛られる

- 出口カードの `--skip` / `--abort` / `--continue` が、端末で始め直した別の merge / rebase や次の pick に効いた → 始めた時のコミット
  で止まりを見分けて断る (11b7bb175, 929b93c03, 9f21b214c)。複数コミットの列の pick / revert だけは、書き込みの番に列が進んだの
  か別の列なのかを見分けられず、押下は今止まっている方に効く(P3 に残る)
- commit / amend / reset が、押した後に始まった操作を仕上げる・黙って落とした → 画面が見せた操作(無しも含む)に縛る (8c3cf5cf6,
  6bc5a4eb9)。保存・`Unstage all`・stash・merge・pick・revert・rebase・squash・drop・pull・`Stage all`・`Mark all resolved` も同じ
  (f93c537ec, d963d8f22)
- その確かめを、git の前に走る自前の読み(reset の写し、amend・stash の下読み)より先に済ませていた → git の直前の最後の読みへ
  移す (2f2834d3a, acfbd42da, a3a7b047f, 9d4deabd5)
- 計画の実行が、外で切り替えた同じコミットの別ブランチを書き換えた。stash を挟んで 2 回走る pull が、stash の間に外で切り替えた
  ブランチを pull した → 押した時のブランチに縛る (5c147412f, 8da29eeac)。pull の fetch の最中の切り替えは P3 に残る
- 止まった操作を捨てて移る質問の答えが、その時立っている別の操作を abort した → 押した時に見えていた止まりを書き込みに渡し、別の
  操作なら断る (2a757380c)。回数押しは止まりが動けば押下を捨てて言う (a734daed8, 740653d0f, c2a36fc0b)
- 断られた replay の `rebase --abort` が、その間に外から載ったコミットを外した → 動いていれば `rebase --quit` (8b9ca992c)

### worktree の行き来と開けなかった時

- フォルダの消えた worktree を押すと 2 枚目の失敗タブが開いた → 今のタブに黄の知らせ(2026-09-22 の決定の形)(68786fece)
- 別リポジトリに置き換わった worktree が 2 枚目のタブや自分の名前で開き、その変更が worktree 行として描かれた → 押した所で断り、本体の
  worktree に立つ (31c205c3a, fbab006b8, 6b3c850d4, ba57a33ac)
- 開けなかった worktree の行が無傷に見えた → `!` と理由の hover (c9fe49fde, cd98e2c50)
- どちらかの worktree で書き込み中、別の worktree が持つブランチへ移る押下が断られた → 行くだけの押下は待たない (1bf4d941c, 32b335032)
- 自分のコミットや pull の fetch が走る worktree へ戻ると、出口への着地がその終わりまで遅れた (70878cde2, e99bc48df)
- Windows で、ペインが読んでいる別の worktree の改名・削除が失敗した → 読みが出てから git を走らせる (330dc08a9, 5325da26a)

### 改名・削除・push の最中

- 端末の `branch -m` の途中の一覧で、開いたメニューが閉じ、隠したブランチが戻った → reflog で辿り一覧を取り直す (941d883df, 6ca1beb0f)
- HEAD のブランチの改名途中の読みでグラフが空・全部追加扱いに、開く最中に HEAD が動くと履歴が欠けたまま (f735893ef, 4d2841c1c)
- 初回 push 中の改名で `Change the upstream too?` が出ず、タグも同じ。別のリモートにしか無いタグで訊いていた (07e728a26, 6317d7bb2,
  03e39b1f4)
- 削除の push 中に別の worktree へ移ると、行・チップ・そのブランチだけのコミットが一度戻った (cfabb99b0, c9fb40caa)
- 遅いコミット中に移って戻ると送ったメッセージが残り、コミット中に打った語は着地で消えた (70c9bb7b8, 7b2363c01)

### 読み直しと外の変化への追従

- 書き換えの後、選択が古いコピーや隣の行へ移った → core が新しい id を返し、ページが追う (9a6e866c1, dad3cf999)
- 計画のヘッダが、外で動いた base の旧名のままだった (236fda7bb, 6d929acb8)
- ファイル行の右クリックメニューが、外で stage・削除された行を残した(デザイン規約 §メニュー)(dd4974e82)
- 名前の箱: 左メニューでは行が外で消えても箱が残って質問・hover を塞ぎ、グラフでは外の着地で語ごと閉じた → 左メニューの箱は行
  と共に片付き、グラフの箱は残る (d7e8b06c7)
- reftable で止まった cherry-pick / revert が見えなかった (86fb20926, b2061e1d1)
- 書き込み直後に移った先で、開く途中の読みが空振りし約 5 秒塞がった (398e041ab)。閉じたタブの後回しの呼び出しが `not a function` を
  出した (c527aad13)

### 着地の後始末と GIT COMMANDS

- switch の後に hook が失敗した・作業が戻り切らない時、着地の後の手順(upstream・DISCARDS・既決の知らせ)が飛んだ (de4c807e9, 29fcdb12f)
- 同じ所に居るリモートブランチへの移動で、amend・rebase・前の移動の後に偽の `lost N more commits` と DISCARDS の点灯
  (d7e638575)
- 知らせが GIT COMMANDS を指すのに行が全部 `ok` だった(写せない reset、hook が拒んだ switch、stash 後の rebase)(44a1e608e, 96de795b8,
  0dfeed54c)。replay を戻す switch の hook 失敗が報告を押しのけた (e62430dac)

### 押下・キー(押しっぱなし・震え・読み上げ)

- 報せを読んだキーの離しが次の質問を答え、答えから出た質問は約 150 ms 押下を呑んだ (bb07f7224, 8dd24ecf8)
- 押しっぱなしのリピートが報せを片付け、名前欄の質問を確定し、Escape は画面を次々閉じた (90b0fd451, 3784a7bd7)
- 普通のボタンにキーの押下が残って後で揺れ、3 回押しが 1 クリックで走った。回数の消えたボタンに Tab が止まった (b89269a95, ca307b15d)
- リストの中の 4 部品が震えたクリックをスクロールに取られた (540821d3f)。当たり判定の mask が GC に回収され得た (c5bee3af3)
- スクリーンリーダーに役割・名前・押下の無い部品があった (801c961d1, 75faecd06, 8f6d7bb2b, fd3cc3e2d, 9bdc6f10d, d5d5b4da2, 7754dc664)

### 選択と範囲

- `Uncommitted changes` からの Shift 範囲で右ペインが動かず、Shift の起点がずれた(1 つ多い・ジャンプ前の行)(a265dc109, 07a540404,
  24067385f)
- 複数選択中の読み直しで矢印の起点が最初の行へ戻り、画面外の HEAD の代役の地が食い違った (af81b2ae5, 9d5cbdf2f)
- 右ペインが読む木と点いた行が食い違った (111060ec7, c86f98634)。描き直しが直前のクリックを取り消した (29dd9f2c5)

### diff・メッセージ

- 本文 1 行目のインデントが保存で消え、単独 CR で改行した HEAD メッセージは本文が件名の箱に折り込まれた (0237c8bab)。空白の多い
  HEAD メッセージに入る時と、Escape で編集を戻す時に、キャレットとスクロールが先頭へ飛んだ (179b62579, d170a570e)
- 色付けの panic で仮の色まで消えた (82095d171)。`status.renames=copies` の copy の diff に元の hunk が混じった (2198d92f9)
- `Copy path/reference` が別の worktree で違うパスを、塊を跨ぐ選択で嘘の範囲を写した (21a04be92, 2bd6fceef)。計画の reword の顔が HEAD
  の作者だった (25ac379b2)
- diff・計画が畳んだ左リストを、読み手が畳んだ物として次のタブ・次の起動へ持ち越した (e859fe9f0)。検索の箱の打つ前の幅が 160 で
  なく 164 で、打って広がる時は Linux で 1px 足りずに CI が赤 (d5c271c1d, 255b95af4)

### Windows の長いパス・多数ファイル・応答しない共有フォルダ

- コマンド行 32767 文字超えで git が起動しなかった(改行コードの印・`reset --hard`・取り込み・`Mark all resolved`・約 800 コミット超の
  選択)(aa99b76b8, 3766c8040, cf7e59f67, 423f25707)
- 応答しない共有フォルダが他のリポジトリの読み書きと窓を止めた → 確認を作業スレッドの外・git の起動前へ (9e34dbbca, 58dbbf6ab,
  2a882c9bc, 3a75b6aca, cccecda00, f20fe83e4)
- フォルダ名にできないブランチの `worktree add` が git まで行った (8abcc768b)。Linux / macOS で `\` を区切りと読んだ (f31dcfaa2, 4e6ecf6a7)

### 開発道具(gate・テスト選択・ハーネス・構造検査)

- gate が走行中に編集された木の緑をコミットの鍵で刻んだ (fa6c3919c)
- 別の session id で続く会話の古い許可が開いたまま残り、session の git が main を消す・巻き戻すのを hook が通した (a6c20d3e5, 9dcfa1e66,
  9e5ab3da7, 20c249f76, 30901603f, 3b4b0dc55)
- テスト選択がメソッドだけのファイル(41 個)の呼び手を選ばず、偽の依存で xtask のほぼ全部を選んだ (55201c496, 3d989e3a6, ce3b215f1)
- run が harness の無い build・知らない動詞で天井まで黙り、読めない QML では理由を言わずに終わり、判定行が部分文字列で当たった
  (28987cff8, 90e70b4dd, 6a7099cee, cba06f1d1)

### 文書・確認事項の掃除

- P3-確認事項は済んだ物・コードが答える物を部品のコメントへ移して外し、各項を「未決・選択肢・放置した時」の形に。記録の無かった 9 問を
  足した。126KB → 81KB (a7a5d70a9, 72817e418, 6f5795718)
- P5-確認事項へ実機・人の許可・配布が要る物を集め、CI が答えた物を外した (a28975ef4, 364844043, ca8c4c854)
- 性能・ハング調査・デザイン規約・rules-refs・部品のコメントの、コードと食い違う記述を直した (4c4a124ac, 3b8e14e6f, b2bd1ea7e,
  ae4bd357a, 5d0a56ac5, c69e58d97)

## 7. 画面で気付く変化の一覧(main との差)

「前」は main。(絵あり予定)は文言か見た目だけ、(挙動)はそれ以外。

- 検索カード(Ctrl+F): 打つ前の箱の幅が 164px → 160px(`Metrics.findBoxW`、ユーザー決定の値)、カードも 4px 細い。打って広がる時
  も 4px 細い (d5c271c1d, 255b95af4)(絵あり予定)
- WORKTREES と WORKTREE カードの、開けなかった worktree: 無傷の見た目・hover はパスだけ → 黄の `!`、hover は知らせの 2 行目。`!` は
  開くか、直って次の一覧が無事と答えるか、一覧から消えるまで残る。開いた行の下の `Folder is gone` の行は無くなる(`!` は
  2026-09-22 の決定)(c9fe49fde)(絵あり予定)
- 起動時にフォルダが消えていた locked worktree: 錠前のまま → `!` と hover `The folder is gone — <path>` (cd98e2c50)(絵あり予定)
- ブランチの無い worktree で `.git` だけ無いフォルダの行を間を置いて 2 回クリック: `<name> cannot be renamed / This worktree's folder
  is missing` → `<name> cannot be renamed / It is not a worktree now`(この知らせでこの文をユーザーに見せたことは無い)。絵
  `target/audit/tmp-r12b/rename-without-dot-git.png` (c9fe49fde)(絵あり予定)
- 開けなかった worktree の知らせの 2 行目: 決定の無かった 3 つ(持ち主を信用しない・設定を読めない・その他)は picker の見出しとパス
  (例 `topic was not opened / Could not open this folder — <path>`)。git 自身の文(safe.directory の行も)はこの道では出ずログへ
  (68786fece)(絵あり予定)
- Windows、`con`・`aux.x`・`a|b` のブランチ: `worktree add` が押せて失敗 → 灰、hover
  `Not a folder name on Windows — con is kept for a device`(`— | is not allowed`)。reftable の `Create worktree here…` の箱も同じ文。
  手の絵 `<本体>/target/tmp/pgg-verify/worktree-add-menu-39216-1797741345120878800-0/scene.png`
  (8abcc768b)(絵あり予定)
- 3 コミット以上を選び、塊を跨いで diff を選んで右クリック: `Copy path/reference` から `Reference` の行が消える (2bd6fceef)(絵あり予定)
- 計画の `reword in the plan` ボタン: 常に HEAD の作者 → 自分のなら自分だけ、他人のなら作者を自分の上に重ねる。絵 `target/audit/tmp-q6/`
  (25ac379b2)(絵あり予定)
- 複数選択中、画面外の HEAD の代役: 選択の地を現在行かどうかで着た → HEAD が選択に入っている時だけ着る (9d5cbdf2f)(絵あり予定)
- `reset --hard` が `Some changes could not be copied — see GIT COMMANDS` で断られる: 行は全部 `ok` → 断られたファイルの赤い行と git
  の理由、リンクはその行へ、`>_` が点滅。Git LFS が要る変更で断られた時も赤い行と点滅が出る(この報せは理由を全部言い、ログへの
  リンクは無い)(44a1e608e)(絵あり予定)
- hook が拒んだ switch、stash の後に再び断られた switch / rebase: GIT COMMANDS の行が `ok` → 赤と hook・git の文 (96de795b8,
  0dfeed54c)(絵あり予定)
- 応答しない共有フォルダで git が始まらない時の GIT COMMANDS の理由: `The directory name is invalid` → システムの「見つからない」
  「ネットワークパスが見つからない」(9e34dbbca)(絵あり予定)
- 本文が字下げ行で始まるメッセージを保存: 1 行目のインデントが消えた → 残る。単独 CR の HEAD メッセージは件名と本文が分かれたまま
  (0237c8bab)(挙動)
- 行末の空白・空行の連続を持つ HEAD メッセージの箱に入る: 余分な行のまま見せて保存が黙って消した → 入った時に保存後の形になり保存の
  行が立つ。キャレットとスクロールは押した所に留まる(前は先頭へ)。どのメッセージでも、Escape で編集を戻した時のキャレットと
  説明欄のスクロールも元の位置に留まる(前は先頭へ)(d170a570e, 179b62579)(挙動)
- コミット中(遅い hook・署名)に打った語: 着地で消えた → 残る (7b2363c01)(挙動)
- 遅いコミット中に別の worktree へ移り、着地後に戻る: 送ったメッセージが残った → 空 (70c9bb7b8)(挙動)
- リモートブランチを削除し push 中に移る: 行・チップ・名前無しのコミットが戻ってから消えた → 戻らない。断られたら知らせと共に戻る
  (cfabb99b0, c9fb40caa)(挙動)
- 消えた worktree をダブルクリック: 2 枚目のタブに `Not a git repository` → 今のタブに `gone was not opened / The folder is gone — …`。
  `.git` が壊れた・無い・時間切れも同様。答え(最大 10 秒)の前に別のタブへ移ると知らせは出ず、行の `!` だけが言う (68786fece)(挙動)
- 別リポジトリに置き換わった worktree を押す: 2 枚目のタブか既存のタブへ黙って移った → 今のタブで知らせと `!`。復元・戻りでは本体の
  worktree に立ち、その変更は worktree 行に出ず、そこで止まった操作がこちらのブランチの切り替え・改名を塞がない (31c205c3a,
  fbab006b8, 6b3c850d4, ba57a33ac)(挙動)
- こちらの commit・stage・switch 中、向こうの commit・reset・pull 中に、別の worktree が持つブランチのダブルクリックと `Open <worktree>`:
  `Did not switch to <branch>` と灰 → 移れる。向こうの switch・merge・rebase 等の書き込み中、replay・計画の実行中、worktree の追加・
  移動・削除・ブランチの改名の間は従来どおり塞ぐ (1bf4d941c, 32b335032)(挙動)
- replay・計画の実行・worktree の改名中に BRANCHES / REMOTES をダブルクリック: 無反応 → グラフと同じ既決の知らせ
  `Did not switch to <name>` / `Wait for the running command` (bd9885fea)(挙動)
- 自分のコミットや pull の fetch が走る、止まった worktree へ戻る: その終わりまで待った → 出口カードへすぐ着く (70878cde2, e99bc48df)(挙動)
- 書き込みの直後に別の worktree へ移る: 行・ボタン・輪が次のポーリング(約 5 秒)まで塞がった → 移った先のグラフが結果を見せた所で
  放す (398e041ab)(挙動)
- Windows、別の worktree を読んでいる間の削除・改名: `was not removed completely` と空フォルダ / `was not renamed` → 読みの後に実行、
  後ろの書き込みも待つ (5325da26a, 330dc08a9)(挙動)
- Windows、深いパスの多数ファイル: 改行コードの印が全部消えた → 出る。`reset --hard`・破棄の写し・取り込み・`Mark all resolved`・
  操作を下ろして移る切り替えが通り、長い時は `git add` の行が複数になる (aa99b76b8, 3766c8040, cf7e59f67)(挙動)
- 未コミットのファイルが多く、git が受け取らないファイル(例: Git LFS が無いのに required の filter)が混じる: `reset --hard`・破棄・
  取り込みの写しが 1 件ずつ試し直さず、ずっと早く始まる (3766c8040)(挙動)
- Windows、約 800 コミット以上を選んでファイルを押す: diff が出なかった → 出る。選択のファイル一覧も git 1 本で読む (423f25707)(挙動)
- 応答しない共有フォルダのタブ・worktree: 他のリポジトリや別のフォルダを開く操作が止まらない(実機は未確認、P5 §13)。タブは文字の
  大小だけの改名・リンクの付け替えにも付いて行かなくなる (9e34dbbca, f20fe83e4)(挙動)
- `status.renames=copies` の staged の copy: diff がそのファイルだけになる (2198d92f9)(挙動)
- 別の worktree の未コミットファイルの diff で `Copy path/reference` > `Absolute path`: このタブの木のパス → その worktree の実ファイル
  (21a04be92)(挙動)
- 左リストを開いたまま diff・計画を開き、タブを替える・閉じる: 次のタブ・戻り・次の起動で畳まれた → 開いたまま (e859fe9f0)(挙動)
- rebase・計画の実行・squash・drop の後: 選択が古いコピーか同じ行番号の別コミットへ → 読んでいたコミットの新しい版に留まる。
  `rebase.rebaseMerges` で取り込んだ枝の上も (dad3cf999, 9a6e866c1)(挙動)
- 計画を開いたまま base のブランチを外で改名・移動・削除: ヘッダ `Rebasing onto …` が旧名のまま → 今のブランチ名か id (236fda7bb)(挙動)
- ファイル行の右クリックメニューを開いたまま外で stage・削除・破棄: 押しても何もしない行が残った → 件数と行が残りの物になり、無くなれ
  ば閉じる(2026-11-11 の決定)(dd4974e82)(挙動)
- グラフの行で名前を打っている時に、外で木が空になる・コミットが書き換わる: 箱ごと閉じて語が消えた → 残る。左メニューの箱は行が外で
  消えると片付き、待っていた質問が降りる (d7e8b06c7)(挙動)
- `Uncommitted changes` の行から Shift+クリック: 右ペインが UNCOMMITTED CHANGES のまま → COMMITS (n) / COMPARING (2)。立っていた質問
  は降りる。絵 `target/audit/tmp-Q12fix/range-from-wip-seat.png`(前 `target/audit/tmp-review-Q12/range-from-wip.png`)(a265dc109)(挙動)
- Shift の起点: 途中の未コミット行を挟む Shift が 1 つ多く取った → 取らない。ジャンプの後はそのコミット、競合で止まった後は未コミット
  行、描かれないコミットへのジャンプの後は押した行だけ(前は古い行から測るか、何もしない)。Ctrl で 1 つだけ残した後は、残った
  コミットでなく押した行から測る (07a540404, 24067385f)(挙動)
- 複数選択中に外のコミット・自動 fetch: 矢印と Menu キーが最初の行へ戻った → 最後に押した行から (af81b2ae5)(挙動)
- 書きかけのある worktree へ戻る・別の worktree の未コミット行で入る: 右ペインと別の行が点いた → `Uncommitted changes` が点く
  (111060ec7, c86f98634)(挙動)
- 同じ所に居るリモートブランチをダブルクリック: amend・rebase・前の移動の後に `lost N more commits` と DISCARDS の点灯 → 出ない。
  現在のブランチなら GIT COMMANDS が `git switch --no-track --force-create main <oid>` → `git switch -- main` (d7e638575)(挙動)
- リモートブランチへの移動・worktree 作成で未追跡ファイルが邪魔か hook が失敗: 新しいブランチが何も追わなかった → upstream を持つ。
  staged 分は staged のまま戻り、既決の知らせと DISCARDS が出て、開いていた diff は閉じる。1 回の rebase が動かしたブランチ群は
  DISCARDS の 1 件 (de4c807e9, 29fcdb12f)(挙動)
- 初回 push 中のブランチ改名・push 中のタグ改名: 何も訊かなかった → 済んだ後に `Change the upstream too?` /
  `Change the tag on <remote> too?`。別のリモートにしか無いタグでは訊かない (07e728a26, 6317d7bb2, 03e39b1f4)(挙動)
- 報せを読んだ Enter / Space、答えの最後のキー: 後ろから出た質問を答えた → 答えない。押す間に行き先が変われば揺れて取り消しを言う
  (bb07f7224)(挙動)
- キーの押しっぱなし(約 0.5 秒以上): 読まれていない報せを片付けない・名前欄のある質問を確定しない。Escape は 1 つだけ閉じ、
  設定の未保存の確認で止まり、欄のメニューを閉じても語を捨てない (90b0fd451, 3784a7bd7)(挙動)
- `push -f` が `push` に、計画の `Discard` が普通に戻った後: フォーカスが離れれば Tab が止まらない(デザイン規約 §回数押し)
  (ca307b15d)(挙動)
- `Load N more commits`・チップのカードの相手の行・stage 印・計画の動詞: 震えたクリックが効く。`Load N more commits` からのドラッグで
  リストが動かない (540821d3f)(挙動)
- スクリーンリーダー(画面は不変): 窓のボタン・タブ・札・見出し・レールのセル・出口カードの行・ピル・親 hash を名前付きで読んで押せ、
  印はオン・オフを言う。空のセクションをボタンと言わず、hash の横の `0` を読まず、無効の左メニューは押下を受けない (801c961d1,
  75faecd06, 8f6d7bb2b, d5d5b4da2, 7754dc664, 9bdc6f10d, fd3cc3e2d)(挙動)
- reftable: 止まった cherry-pick / revert にバッジと出口カードが出て、ブランチの無い worktree では新しいブランチを求めず出口へ着く
  (86fb20926, b2061e1d1)(挙動)
- Linux / macOS、`\` を名前に持つフォルダ: タブが再起動後も残り、計画の reword が通り、worktree と clone の名前が全部出る (f31dcfaa2,
  4e6ecf6a7)(挙動)
- 深い diff の色付けが panic: 一瞬後に無色 → 仮の色が残る (82095d171)(挙動)

### 競合・稀な順序でだけ起きる変化

- 端末で merge / rebase を始め直した後の出口カード、1 コミットの pick / revert の入れ替わり: 別の操作に効いた → 既存の
  `The merge is no longer in progress.` 等で断る (11b7bb175, 9f21b214c)
- 回数押しの途中で外の止まりが進む: 最後の押下が新しい止まりに効いた → 押下を捨て揺れ・赤・`!`・`Cancelled`。ブランチ名だけの変化では
  捨てない (a734daed8, 740653d0f, 929b93c03, c2a36fc0b)
- 止まった操作を捨てて移る質問の間に操作が変わる: 立っていた rebase を abort した → 移らず `Did not switch to <branch>` と既存の 1 行
  (2a757380c)
- 最後の status から書き込みの番までに端末で merge・pick・revert・rebase が始まる: commit / amend は `The commit was not made`
  (`… not amended`)と `You are still merging. Finish it or put it down first.`、reset は `Nothing was reset` と同じ行。他の書き込みも
  `Nothing was …` と既存の行。rebase の見出しは `The history was not rewritten` → `Nothing was rebased` (8c3cf5cf6, 6bc5a4eb9,
  f93c537ec, d963d8f22, acfbd42da)
- コミット欄が見せた merge が端末で片付いて別の merge が立つ・無くなる、rebase が次へ進む: 打ったメッセージで別の merge を記録した・
  普通のコミットにした → `The commit was not made`(`… not amended`)と `The merge is no longer in progress.` /
  `The rebase is on another commit now.` で断り、メッセージは残る (6bc5a4eb9)
- 押してから git までに端末で別ブランチへ切り替える・コミットする: 計画の実行・squash・drop・reword・merge・HEAD のメッセージの保存は
  切り替え先を書き換えず、`<branch> is no longer the current branch.` 等の既存の行で断る。stash を挟む pull は押したブランチを更新し、
  切り替え先に触れない。reset・amend は外で載ったコミットを落とさず置き換えず、`<branch> is on another commit now.` で断る
  (5c147412f, a3a7b047f, 2f2834d3a, 9d4deabd5, 8da29eeac)
- replay 中に外から載ったコミットと、署名・hook で断られる replay: 外のコミットが残る (8b9ca992c)
- 端末の改名の途中に読みが重なる: メニューは新しい名前で立ち、隠したブランチは隠れたまま(2026-11-15 の決定どおり)。外で消えた
  ブランチの追従は一覧 1 回分遅れる (941d883df, 6ca1beb0f)
- HEAD のブランチの改名途中の読み: グラフが空・全部追加扱いにならない。開く最中の改名・外のコミット: 空のグラフや、そのコミットの
  欠けたグラフのまま残らない。HEAD のブランチの外での削除・orphan の追従は refs と status 1 回分遅れる (f735893ef, 4d2841c1c)
- 書き込みの答えと描き直しの間のクリック: 取り消されない。書き換えの着地で他の行の打ちかけの名前と質問が残る (29dd9f2c5)
- 計画の行を読む間に refs が動く: `already pushed` の数とヘッダが古いまま残らない (6d929acb8)
- `push -f` の押下の間に外でブランチを切り替える: 取り消しの `!` と tip の行が status 1 回で消えた → 普通の時間残る (574443f8c)
- `Move <branch> to <remote branch>?` が離れる質問に替わる: ピルが約 150 ms 押下を呑んだ → 最初の押下を受ける (8dd24ecf8)
- 普通のボタンで Space を押したまま別のキー・フォーカス移動・先に離したマウス: 誰も触らないボタンが揺れ、3 回押しが 1 クリックで走った
  → 起きない (b89269a95)
- bisect 中に stash を挟む switch・rebase・merge・pull が失敗: 作業が stash に残った → ファイルへ戻る (9bb073d26)

## 8. 開発の手順に効く変化

検査・hook で緩めた物は無い。テスト選択が狭まったのは偽の依存を外した分だけ。

- `cargo xtask structure` の新しい検査: `Qt.callLater` に QML の function を渡す (34af91e3d)、プロパティに持たれない `QtObject` の部品
  (77fd704a4)、遅く作る席を作らずに読む (e30f0c882)、QML の基底が持つ名前でのプロパティ宣言 (751cf66fc)、`ops` からブリッジを名指す
  (762594c75)、モデルの `unknown` / `invalid` で始まる警告 (54b58e65b)、harness の型名がどこに書かれても product へ届く (e2f674e38)、git
  の文と照合するリテラルを折り返し・`==`・パターンの中まで探す (94d91957e)
- QML の 1 行 120 文字を `structure::widths` が数える(文字数、コメントと QML が読む `*.js` / `*.mjs` も)。既存の超過はファイルごとの
  本数を `crates/xtask/width-baseline.txt` に固定し、増えれば赤、減れば基準線が下がるので commit する。詰め直すのは触った段落だけ、
  `qsTr` の 1 文だけの行は除く。規則は `.claude/rules/structure.md` (682d5f279, 85b357f62, bfa8b182b, 586710df4)
- 長さの backstop が文字列の中の `/*` から先を数えていなかった。1000 行を超えた 4 ファイルは基準線に固定 (ebe81b2fc)
- verify-ui / qmltest の網で赤になる物: anchors・layout・safe area のループ、基底の名前の上書き、QML から返った値の読み違い、代入されない
  binding・どの signal にも繋がらない handler、QML の例外。例外とループの許可リストは消した (8de227286, 4775ca923, 0f73f2c17, cc8f65cc5,
  f7b3c1f2c)
- 判定行(`must_say`)は語の単位で当たる。語の途中で終わる行は `*` で残りを許す(`lease=*`)(cba06f1d1)
- `cargo xtask verbs` が断る物: driver が呼ばない動詞のファミリー (9aceaa3d7)、判定行の無い merge 前の行 (e5aa503fe)、tier の理由が名指す
  テストが木に無い・別の場所にある (0fb273e77, 5c5f4890e)
- run は harness の無い build なら最初の行で、知らない動詞・読み込めない QML ならそれを言う行で終わり、理由を言う。harness の無い
  build は `--no-build` を外して撃ち直す(verify-ui スキル)(28987cff8, 90e70b4dd, 6a7099cee, ca4e2f262, 6b2880ea5)
- gate: step と commit を刻む時に木を確かめ直し、走行中の編集は赤 (fa6c3919c)。always-step が木を変えたら(基準線が下がった等)両 side
  を始めず、commit するファイルを言う (5ee17ac6b)。always-step は並列(中央値 22.0 s → 13.9 s)(f246add42)
- gate の機械の扱い: 予算は 3 群を数え、gate・land の後の sweep も ticket を取る (03da5fc0a, 1b39a154a)。Linux のコンテナは gate が立つ間
  残り、step 自身のコンテナは止める時に中身を `linux-stop-<mark>-…txt` に残して消える。手では `linux --step <mark> stop` (6db109726,
  146c97dfb)。`target/gate-logs` の消し跡とコンテナのログに上限 (6e64d07ea, 7054a7edc)。ディレクトリの鍵を FNV-1a に直したので、次の
  gate は step を一度走り直す (685456061)
- テスト選択(gate の graph): メソッドだけのファイル・`testkit`・inline tests の型・`use x as y` の子モジュール・char リテラルの括弧を
  正しく読み、選ぶ範囲が正しく広がる(直近 400 commits で 8 件、平均 549 → 557 ファイル)。`land` から gate への偽の依存を外し、
  `core/branch.rs` の到達は 331 → 144 ファイル。product の全ソースについてテストが固定する (55201c496, 979445fe1, 342bf2e5b, 6d5b30f32,
  3d989e3a6, ce3b215f1)
- land と許可: 新しい session id の最初の発話で古い id の許可を `moved` にし(lock が取れなくても)、古い id の hold も終わる。許可を書け
  ない時は開いたまま残さず session に言う。使用済みの許可での land は列より先に許可が断る。entry の無い開いた許可は誰の前にも出ない。
  使用済みの entry は次の読みで列から消える (a6c20d3e5, 9dcfa1e66, 9e5ab3da7, 20c249f76, face91378, ed3acd79a, 049999b62)
- main の守り: session の git の `branch -D main`・old 値を書かない `update-ref -d` を hook が断り、old 値を書かない `update-ref`・
  `branch -f` での main の巻き戻しも断る。hook が拒んだ fast-forward の後は本体 checkout を main の中身へ戻す (30901603f, 3b4b0dc55,
  8faf3821d)
- hook: SessionEnd(スリープでも来る)がチップの台帳と入った席を消さない (b01b1966a)。board が断った shell 行を実行回数に数えない
  (3ff44bf06)。言語の hook は中央値 10.6 → 7.0 ms で答えは同じ (a2aec06cf)
- ハーネス・preset: 雛形のコピー元は半日まで (93138b803)。止まったアプリの dump は同時に 2 つまで (321725762)。checkout の中に置いた run
  のフォルダが上のリポジトリを拾わない (02e2cab6e)。`--slow-git …:quiet` がリンクした worktree の rebase も見る (456ef1f03)。
  `tests/qml/stubs` で Rust の型を名乗る部品の代役を立てられる (92c67ab43)
- perf: harness の無い build は最初の行で終わる。`net` の行はフォントの walk を量れた時だけ。記録に走らせた git(ランチャーか本体か)を
  書く。`--compare` は方法の違いを `methods-apart.txt` に書く (ca4e2f262, 59069ca49, d26580163, 58eb44520)
- 規約の文: `.claude/rules/core.md` は「失敗の後に走ってよいのは読み取りと、着地した手が負う手順(`session::build::Landed`)」に、
  `.claude/rules/structure.md` は幅の機械化に、`.claude/rules/app-ui.md` の完了条件は page の保留を外した形に(8c9450254)、
  verify-ui スキルの動詞表と implement.md は新しい動詞・判定に合わせた
