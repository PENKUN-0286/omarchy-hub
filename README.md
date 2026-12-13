# Omarchy Hub

日本語 | [English](README.en.md)

Omarchy 4 の設定を1つのウィンドウにまとめるアプリです。macOS のシステム設定のようなサイドバー付きの画面で、Omarchy の見た目（テーマの色）にそのまま追従します。

> **注意** 対象は Omarchy 4（Quattro）のみです。非公式のアプリで、Omarchy 3.x 以前には対応しません。

| ダーク（Tokyo Night） | ライト（Catppuccin Latte） |
|---|---|
| ![ダーク](docs/screenshots/dark.png) | ![ライト](docs/screenshots/light.png) |

色は Omarchy のテーマ（`colors.toml`）から取るので、テーマを替えると画面もそれに合わせて変わります。

## 方針

Omarchy が持っているネイティブのパネル（ネットワーク、Bluetooth、サウンド、ディスプレイ、電源）は作り直さず、そのまま開きます。足りない部分、つまり設定ファイルを編集するものだけを、このアプリが担当します。

設定を書き換える操作は、すべて次の流れを通ります。

1. 変更内容を計画（Plan）にする
2. 差分を表示して確認する
3. 変更前のスナップショットを保存する
4. 他のツールが先にファイルを変えていないか確認する
5. 原子的に書き込み、履歴に残す

履歴画面から、いつでも「この時点に戻す」ができます。書き込む場所は `~/.config/omarchy`、`~/.config/hypr`、`~/.local/state/omarchy-hub` に限っています。

## できること

- **Omarchy パネル** ネットワーク / Bluetooth / サウンド / ディスプレイ / 電源を開く
- **メニューバー・プラグイン** バーの項目と配置、プラグインの有効/無効
- **テーマ** 切り替えと更新
- **アイドル/ロック** 画面ロックと省電力までの時間
- **キーバインド** 一覧と衝突の確認
- **入力・見た目（Hyprland）** 管理用の `omarchy-hub.lua` に書き出す（手書きの設定は触らない）
- **外観** フォントサイズなど
- **デフォルトアプリ** ブラウザ、エディタなど
- **メニュー拡張** Omarchy のメニューに項目を追加（管理ブロックだけを編集）
- **アップデート** `omarchy update` とチャンネル切り替えを専用ターミナルで実行
- **プロファイル** 設定一式の書き出しと取り込み（差分を見てから適用）
- **履歴と復元**
- 全設定の横断検索（`Ctrl+K`）、ライト/ダーク両対応
- **言語** 日本語と英語。サイドバー下で切り替えます（初期値はシステムの言語）

## インストール

Arch / Omarchy 上でソースからパッケージを作ります。

```bash
git clone https://github.com/PENKUN-0286/omarchy-hub.git
cd omarchy-hub/packaging
makepkg -si
```

必要なもの: `rust`, `cargo`, `nodejs`, `npm`（ビルド時）、`omarchy`, `webkit2gtk-4.1`, `gtk3`（実行時）。

## 開発

```bash
npm ci
npm run tauri dev        # 開発
npm run check            # 型チェック
npm test                 # フロントのテスト
cargo test               # Rust のテスト（crates/core）
```

リリース用のバイナリは `cargo build --release -p omarchy-hub --features custom-protocol` で作ります。`custom-protocol` を付けないと、開発サーバー（localhost:1420）を読みに行くので注意してください。

## 翻訳

画面の文言は `src/lib/locales/en.ts` にあります。日本語の原文がキーで、値が英語です。言語を足すときは、同じ形のファイルを足して `src/lib/i18n.svelte.ts` に登録します。画面に翻訳のない文言があると `npm test` が失敗します。

## 構成

- `crates/core` 設定の読み書きの中核（Plan、差分、スナップショット、履歴）
- `src-tauri` Tauri 2 のアプリ本体
- `src` Svelte 5 + TypeScript の画面
- `packaging` PKGBUILD、`.desktop`、アイコン
- `SPEC.md` 仕様と確認結果、`docs/omarchy4-findings.md` 実機での調査メモ

## AUR 用 PKGBUILD

`packaging/aur/PKGBUILD` は、GitHub のリリース tarball からビルドする版です。`packaging/PKGBUILD` は、手元のチェックアウトからビルドする版です。

## ライセンス

MIT（`LICENSE` を参照）
