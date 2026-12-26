# Metageitonion

GNOME デスクトップ向けの、USI（Universal Shogi Interface）エンジンと対局するネイティブ将棋アプリです。
Rust + GTK4 + libadwaita + Blueprint + SQLite で実装しています。

## 主な機能

- 人間 vs エンジンの対局（先手・後手の選択、思考設定 `movetime` / `depth` / `nodes`）
- 盤面・持ち駒のカスタム GTK4 描画。クリックとドラッグ＆ドロップで指し手を入力
- 成り選択 `AdwAlertDialog`（強制成りでは表示しない）
- 反則判定（二歩、打ち歩詰め、行き所のない駒、王手放置、自玉への王手、移動規則違反、
  成りの規則違反、持ち駒違反、手番違反、連続王手の千日手）と千日手引き分け
- 投了（確認ダイアログ）、対局の中断と再開
- エンジン管理（実行ファイル登録時の `usi` プローブ、USI オプション UI の自動生成、複数プロファイル）
- 解析表示（評価値、読み筋、深さ、NPS）と設定による表示切り替え
- 終局後の評価値グラフと悪手候補マーキング
- 棋譜入出力（KIF / CSA / SFEN）、棋譜ナビゲーション、対局履歴の並べ替え・検索
- 盤面反転、盤・駒テーマ切り替え、最終手ハイライト
- SQLite による対局・棋譜・エンジン設定・アプリ設定の永続化（着手ごとに保存）

UI には WebKit / WebView / HTML を使用していません。ゲーム層・エンジン層・永続化層は GTK に依存しません。

## ビルドに必要なもの

- Rust 安定版（edition 2024 対応）
- GTK 4.14 以上、libadwaita 1.5 以上（開発パッケージ）
- `blueprint-compiler`
- `glib-compile-resources`（`glib2-devel` / `libglib2.0-dev` など）

### ビルドと実行

```sh
cargo build --release
cargo run --release
```

オフライン環境では `cargo ... --offline` を付けてください。

### テストとリント

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo fmt --check
```

- ゲーム層: 反則・境界ケース・千日手・終局判定のテスト（`tests/game_rules.rs`, `tests/game_special.rs`）
- エンジン層: USI パーサのテスト（`tests/usi_parser.rs`）
- 棋譜層: KIF / CSA / SFEN の往復テスト（`tests/kifu.rs`）
- 永続化層: インメモリ SQLite でのマイグレーション・リポジトリテスト（`tests/db.rs`）
- UI の手動確認項目は [`docs/manual-ui-checklist.md`](docs/manual-ui-checklist.md) を参照してください。

## 使い方

1. 「エンジン管理」から USI エンジンの実行ファイル（例: TaneuraOu）を登録します。
   登録時に `usi` を送信し、`id name` / `id author` / `option` 定義を取得して保存します。
2. 必要に応じて USI オプション（`check` / `spin` / `combo` / `button` / `string` / `filename`）を編集します。
   `filename` 型のオプションから NNUE 評価関数ファイルのパスを指定できます。
3. 「新規対局」で先手/後手、エンジンプロファイル、思考設定を選んで対局を開始します。
4. 対局は着手ごとに SQLite に保存されます。中断した対局は履歴から再開できます。

データベースは XDG データディレクトリの `metageitonion/metageitonion.db`
（通常は `~/.local/share/metageitonion/metageitonion.db`）に保存されます。
マイグレーションは `migrations/` の SQL を `PRAGMA user_version` で管理しながら起動時に適用します。

## Flatpak パッケージングとエンジン実行方式

マニフェストは [`flatpak/io.github.chihiro.Metageitonion.yml`](flatpak/io.github.chihiro.Metageitonion.yml) にあります。
GNOME SDK と Rust ツールチェインを含む Flatpak ビルド環境で、依頼に応じてビルドしてください。

### エンジン実行方式（採用方針）

Flatpak のサンドボックス内では、ホスト側の任意の実行ファイルを直接起動できません。
本アプリは **`flatpak-spawn --host` でホスト側の USI エンジンを起動する方式** を採用しています。

- サンドボックス内（環境変数 `FLATPAK_ID` が設定されている場合）では、
  エンジン起動時に `flatpak-spawn --host --directory=<エンジンのディレクトリ> <エンジンパス>` を実行します。
- そのためマニフェストの `finish-args` に `--talk-name=org.freedesktop.Flatpak` を設定しています。
- エンジン管理画面には **ホスト側のファイルシステムから見た実行ファイルの絶対パス** を登録してください。
- NNUE 評価関数ファイルなどのパスは、USI オプションの `filename` 型として設定 UI から指定できます。
  エンジンはホスト側で動作するため、ホスト側で読み取り可能な絶対パスを指定してください。
- エンジンを同梱する方式は、エンジンおよび評価関数ファイルのライセンス確認が必要なため採用していません。

Flatpak 外で実行する場合は、通常どおり指定したエンジン実行ファイルを直接起動します。

## アーキテクチャ

```
UI層（src/ui, src/app.rs, data/ui/*.blp）
  │
アプリ層（src/session）
  ├─ ゲーム層（src/game, src/kifu）: GTK 非依存
  ├─ エンジン層（src/engine）: GTK 非依存、USI 子プロセスとパーサ
  └─ 永続化層（src/db）: GTK 非依存、SQLite ワーカースレッド
```

- エンジン I/O は専用スレッドと `async-channel`、DB は専用ワーカースレッドで処理し、UI スレッドをブロックしません。
- 盤面・持ち駒・評価値グラフは `snapshot()` によるネイティブ描画です。
- 合法手・移動可能駒のハイライトは表示しません（選択駒と最終手のみ強調）。

## ライセンス

GPL-3.0-or-later
