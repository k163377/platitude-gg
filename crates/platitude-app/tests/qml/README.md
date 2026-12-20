# QMLのテスト

`tst_*.qml` は本体のQMLモジュールをQtの `qmltestrunner` に読ませる(Rustの登録型は入らない)。ここにあるのはRustのテストが
届かないもの。

`stubs/` は Rust の singleton の代役 — どれが誰に何を答えるかは各ファイルの冒頭。規則の正本は Rust 側のテストで、代役の
答えに寄りかかったテストは代役を試していることになる。

```
cargo xtask qmltest
cargo xtask linux qmltest
```
