# omarchy-hub — Omarchy 4 向け統合設定アプリ SPEC

> 作業名は `omarchy-hub`（仮）。Arch の公式パッケージ `omarchy-settings` と衝突するので、その名前は使わないこと。
> 対象は **Omarchy 4 (Quattro) のみ**。Omarchy 3.x 以前は対応しない。
> **Phase 0 完了（実機 Omarchy 4.6.0 で確認）。結果は `docs/omarchy4-findings.md`。本SPECはその内容で更新済み。**

## 0. このSPECの読み方

- ✅ = 調査で確認済み（Omarchy 4.0.0 リリースノート / リポジトリ docs）
- ❓ = 未確認。**Phase 0 で実機確認してから実装すること。推測で実装しない。**
- 調査元の一部は第三者のドキュメント要約で、原文との差異があり得る。実機の挙動を最優先する。

## 1. 目的と位置づけ

macOS のシステム設定 / Ubuntu の設定のように、Omarchy の設定を **1つのウィンドウ（サイドバー + 全設定横断検索）** にまとめる。

### 1.1 設計の核: 「再実装しない。束ねる」

Omarchy 4 は、次のネイティブパネルを既に持っている（✅ リリースノート）。

| 領域 | ネイティブ機能 |
|---|---|
| Network | `SUPER+CTRL+N`（パネルID `omarchy.network`） |
| Bluetooth | ハブ | `omarchy.bluetooth` + `omarchy bluetooth status --json` | ✅ |
| Audio | `SUPER+CTRL+A`（`omarchy.audio`） |
| Display | `SUPER+CTRL+D`（`omarchy.monitor`。4.6 で地図UIに刷新）、`omarchy display text size` |
| Power | `SUPER+CTRL+P`（`omarchy.power`） |
| Menu Bar | Setup > Menu Bar（透明度・位置） |
| Plugins | Setup > Plugins、`omarchy plugin add <git-url>` |

したがって本アプリは **これらを作り直さない**。

1. **ハブ**: 上記は状態の要約カード + 「開く」ボタン（ネイティブパネルを呼ぶ）で束ねる
2. **エディタ**: GUI が存在しない設定を、このアプリが編集する（§4）
3. **安全装置**: 変更履歴・差分表示・ロールバック・競合検出（§5）。これが他ツール（Omarchist 等）との最大の差別化点

### 1.2 Omarchist との棲み分け

Omarchist（tahayvr/omarchist, Rust + gpui）は、テーマ作成、Hyprland 基本設定、キーバインド、Flows（自動化）に絞っている。本アプリは次の点で別物にする。

- 設定全体の入口（ハブ）とグローバル検索
- Quattro の `shell.json` / `shell.toml` / プラグイン管理
- 履歴とロールバック、手動編集との競合検出
- Flows（自動化）は **非ゴール**

## 2. 技術スタック（決定）

| 層 | 採用 | 理由 |
|---|---|---|
| アプリシェル | **Tauri 2** | 軽量。AUR 配布しやすい |
| UI | **Svelte 5 + TypeScript + Vite** | 作者の Web 開発経験を活かせる |
| コア | **Rust ワークスペースの `core` クレート** | JSON/TOML/Lua の安全な読み書き、アトミック書き込み、履歴を UI から分離してテストする |
| テスト | `cargo test`（fixtures 使用）、UI は Vitest + Playwright（モック backend） | Omarchy 実機なしで大半を検証できる |
| 配布 | PKGBUILD（`omarchy-hub-git` → 安定後 `omarchy-hub-bin`） | |

- 注: Omarchist も旧版は Tauri/Svelte だったが、現在は gpui に移行している。**理由は未確認**。Phase 0 で Tauri が Omarchy 4 の Hyprland 環境（WebKitGTK）で問題ないか、最初に最小アプリで確認すること。
- 代替案（採用しない）: Quickshell プラグイン（QML）。テーマ追従は自動だが、Lua の解析・TOML の扱い・テストが弱い。Phase 3 で「Omarchy メニューから本アプリを起動する」入口だけ作る（§7）。
- テーマ追従: 現在のテーマの `colors.toml` を読み、CSS 変数に反映する。テーマ変更をファイル監視（notify クレート）で検知して即時反映。

### 2.1 ディレクトリ構成

```
omarchy-hub/
├─ crates/core/          # Rust: targets, parsers, history, paths
│   └─ src/targets/      # 設定対象ごとのモジュール（shell_json.rs, theme.rs, ...）
├─ src-tauri/            # Tauri の薄いコマンド層（ロジックは書かない）
├─ src/                  # Svelte UI（routes/, lib/components/, lib/stores/）
├─ fixtures/omarchy4/    # テスト用の疑似 $HOME ツリー
├─ docs/omarchy4-findings.md   # Phase 0 の成果物
└─ packaging/PKGBUILD
```

## 3. 絶対ルール（書き込み）

1. **書いてよいのは `$HOME` 配下のユーザー設定のみ**: `~/.config/omarchy/**`, `~/.config/hypr/**`, `~/.local/state/omarchy-hub/**`
2. **`/usr/**` と `/etc/**` には書かない。sudo も使わない。** ✅ `/etc` 側はパッケージ更新で上書きされる
3. **pacman を直接叩かない。** ✅ システム更新は `omarchy update` 経由（直接 pacman は ALPM ガードで止まる）
4. `omarchy-reinstall-configs` など破壊的コマンドは実行しない
5. すべての書き込みは次の順で行う: **スナップショット → 差分生成 → ユーザー確認 → アトミック書き込み（tmp + rename）→ リロード**
6. **未知のキーを必ず保持する**（round-trip）。JSON は `serde_json` の `preserve_order`、TOML は `toml_edit`（コメント保持）。アプリが知らないキーを消さない
7. 起動時に Omarchy のバージョンを検査し、Omarchy 4 でなければ「未対応」画面を出して書き込みを無効化する

### 3.1 `shell.json` の扱い（特に注意）

✅ `~/.config/omarchy/shell.json` は **一度カスタマイズすると唯一の正となり、デフォルトとマージされない**。つまり、ファイルが無い状態から一部のキーだけ書くと、残りの既定値が失われる。

- ファイルが無い場合: 出荷時のデフォルト全体（✅ `/usr/share/omarchy/config/omarchy/shell.json`）を読み取って **全体をシードしてから** 変更を加える
- 既にある場合: そのファイルを round-trip で編集
- 画面に「このファイルはカスタマイズ済みです。Omarchy 更新で追加された新しい既定値は自動反映されません」と表示する

## 4. 画面一覧（サイドバー）

| ページ | 種別 | 設定の実体 | 状態 |
|---|---|---|---|
| ホーム/検索 | — | 全ページを横断する検索（`Ctrl+K`） | |
| ネットワーク | ハブ | `omarchy-shell shell toggle omarchy.network` + `omarchy network status` | ✅ 起動の実機検証のみ未 |
| Bluetooth | ハブ | `omarchy.bluetooth` + `omarchy bluetooth status --json` | ✅ |
| サウンド | ハブ | `omarchy.audio` + `wpctl status` | ✅ |
| ディスプレイ | ハブのみ | `omarchy.monitor` + `omarchy monitor state`。**配置のLua編集はしない**（パネルの保存値が優先される） | ✅ |
| 電源 | ハブ | `omarchy.power` + `omarchy powerprofiles list --active-state` | ✅ |
| テーマ | エディタ | 同梱テーマは `/usr/share` で読み取り専用。**`~/.config/omarchy/themes/<name>/` に複製して**編集し `omarchy theme set` で適用。`colors.toml` は `mode` + 23色のフラット構造 | ✅ |
| メニューバー | エディタ | `shell.json` の `bar`（`position`, `background`=none/opaque/glassy, `layout.{left,centerBegin,center,centerEnd,right,tray}`）。CLI `omarchy bar` を優先 | ✅ |
| アイドル/ロック | エディタ | `shell.json` の `idle`（`screensaver`, `lock`。単位は秒、0以下で無効） | ✅ |
| 外観 | エディタ | `~/.config/omarchy/shell.toml`（テーマ側に重ねる上書き層。変更キーだけ書く。即時反映。パーサーは行単位の簡易版なので書式限定。キーは `default/themed/shell.toml.tpl`） | ✅ |
| プラグイン | エディタ | `omarchy plugin list/enable/disable --json` が一次手段。有効状態は `shell.json` 内の id 参照 | ✅ |
| キーバインド | エディタ | 管理ファイル `~/.config/hypr/omarchy-hub.lua`（§4.2）。例: `o.bind("SUPER + SHIFT + W", "Omawrite", { launch = "omawrite" })` | ✅ |
| 入力・見た目（Hyprland） | エディタ | `hypr/input.lua`・`looknfeel.lua` は手書きのため読み取り専用表示。変更は管理ファイル経由 | ✅ Phase 2 では読み取り専用の表示 + エディタで開くだけにした（手書き Lua は編集しない方針）。変更は管理ファイル経由 |
| デフォルトアプリ | エディタ | `omarchy default browser/editor/terminal/agent` CLI | ✅ |
| メニュー拡張 | エディタ | `~/.config/omarchy/extensions/omarchy-menu.jsonc` | ✅ パスのみ |
| アップデート | ハブ | `omarchy update [-y]`、`omarchy channel current/set` | ✅ |
| 履歴と復元 | 本アプリ独自 | §5 | |

### 4.1 メニューバー（目玉機能）

- 左/中央/右の3領域にウィジェットをドラッグ&ドロップで並べ替え
- 追加可能なウィジェットは、有効なプラグインの `manifest.json`（`kinds` に `bar-widget` を含むもの）から列挙
- ウィジェットごとの個別設定（例: `format`）をフォームで編集
- ✅ CLI に `omarchy bar put` / `omarchy bar move` が存在する。✅ 引数は `omarchy bar --help` 参照（use/reset/defaults/position/background/put/move/set/get）。**CLI を優先**。ウィジェット削除のCLIは見当たらないため `shell.json` 直接編集
- バー全体を置き換えるプラグイン（`kinds: bar`）は同時に1つだけ有効にできる。UI でも排他にする

### 4.2 Lua 設定（キーバインド・モニター・Hyprland）

Quattro では Hyprland 設定が Lua になった（✅ Hyprland 0.56 対応）。方針は次のとおり。

- **自分専用の管理ファイル**（例: `~/.config/hypr/omarchy-hub.lua`）に書き出し、既存ファイルには「読み込む1行」だけを追加する（Omarchist も同様の方式）
- ✅ 読み込みは `hyprland.lua` の `require("hypr.autostart")` の後に `require("hypr.omarchy-hub")` を1行追加（ハイフンは素のLuaで確認済み、Hyprland内は未検証）
- ✅ 既定バインドの上書きは `hl.unbind(keys)` → `o.bind(keys, desc, action)`。action は文字列か `{launch,panel,ipc,menu,tui,webapp}`。API: `o.bind/o.rebind/o.bind_hold/o.bind_toggle`
- Lua は完全なパーサーを作らない。**このアプリが生成した管理ファイルだけを編集対象にする**。ユーザーが手書きした既存の Lua は「読み取り専用で一覧表示 + 該当ファイルを開く」にとどめる
- 競合表示: 既定バインドと同じキー割り当てが生まれた場合は警告する

## 5. 差別化機能: 履歴・差分・競合検出

1. **履歴**: 書き込みのたびに、対象ファイルの変更前を `~/.local/state/omarchy-hub/history/<timestamp>/` に保存。ページ単位・全体の両方で「この時点に戻す」
2. **差分**: 適用前に before/after の差分を見せる（dry-run）。「適用」を押すまで何も書かない
3. **競合検出（ドリフト）**: 本アプリが最後に書いたファイルのハッシュを保持し、外部で編集された場合は上書き前に警告 → 「外部の変更を取り込む / 上書き / キャンセル」
4. **ソースへジャンプ**: 各設定項目に「設定ファイルを見る」を付け、該当ファイル・行を既定エディタで開く
5. **プロファイル**: 設定一式を `.toml` でエクスポート/インポート（デスクトップ用・ノートPC用など）。Phase 2

## 6. フェーズ

### Phase 0: 実機調査（実装前に必須）

Omarchy 4 の実機または VM（公式 ISO: omarchy-4.0.0）で確認し、結果を `docs/omarchy4-findings.md` に書く。**未確認事項を推測で埋めない。**

確認項目:
- [x] `omarchy --help` と各サブコマンド（`plugin`, `bar`, `display`, `theme`, `update`）の引数
- [x] `~/.config/hypr/` 配下の実ファイル名と Lua の読み込み構造。既定バインドの上書き方法
- [x] 出荷時の `shell.json` のデフォルトの場所と全体の内容、`idle` の単位、全キー
- [x] `~/.config/omarchy/shell.toml` の全キー
- [x] `colors.toml` の 24 キーの名前と意味。ユーザーテーマの置き場所（`~/.config/omarchy/themes/<name>/`）とテーマ適用コマンド
- [x] ネイティブパネルを外部から開く方法（IPC。`qs ipc` 等のコマンド形式）
- [x] 設定変更後のリロード方法（Hyprland、シェル）
- [x] プラグイン `manifest.json` の `entryPoints` の全キー。無効化の状態の保存先
- [x] Tauri の最小アプリ（空ウィンドウ）が Omarchy 4 の Hyprland で正常に動くか（ウィンドウ装飾、HiDPI、フォント）
- [x] Omarchy 4.0.x の最新リリースノートで設定構造に変更がないか

### Phase 1（MVP）

- アプリ骨格: サイドバー、`Ctrl+K` 検索、テーマ追従、バージョン検査
- `core` の共通基盤: 履歴、差分、アトミック書き込み、競合検出
- ページ: ホーム/検索、メニューバー、アイドル/ロック、プラグイン、テーマ（既存テーマの `colors.toml` 編集）、履歴と復元
- ハブ: ネットワーク/Bluetooth/サウンド/ディスプレイ/電源のカード（状態の要約 + 「開く」）

### Phase 2

- キーバインド、入力・見た目（Hyprland）、外観（`shell.toml`）、デフォルトアプリ
- 画像からのテーマ生成
- プロファイルのエクスポート/インポート

### 6.1 Phase 2 の実装状況

実装済み（自動テストあり。画面での実機確認は §7.2）:
- **デフォルトアプリ**: ブラウザ/エディタ/ターミナルを `omarchy default <kind> <値>` で変更。候補は `omarchy default --help` から読む。`agent` は設定と同時に起動してしまうので出さない。ホスト側のファイルは書かないので履歴の対象外
- **外観**: `~/.config/omarchy/shell.toml` の9キー（文字サイズ、バーの高さ/幅、余白倍率、不透明度など）。変更したキーだけを書き、「既定に戻す」で行ごと消す。値はテーマ → 既定テンプレートの順で現在値を表示
- **キーバインド**: 管理ファイル `~/.config/hypr/omarchy-hub.lua`（`o.rebind` / `hl.unbind` の行だけ生成・解釈。手書き行があれば編集を拒否）と、`hyprland.lua` への `require` 1行。同じキーの既定を置き換える場合は警告。適用後に `hyprctl reload`。現在の全バインドは `omarchy menu keybindings --print` から表示し、「置き換え」「無効化」を1クリックで追加できる
- **入力・見た目（Hyprland）**: `input/looknfeel/bindings/monitors/autostart.lua` の読み取り専用表示 + エディタで開く
- **プロファイル**: `shell.json` / `shell.toml` / `omarchy-hub.lua` を1つの TOML にまとめて `~/.local/state/omarchy-hub/profiles/` に保存、貼り付けテキストからの取り込み（差分確認 → 履歴付きで適用）。テーマとデフォルトアプリは含まない
- **画像からテーマ生成**: 画像の主要色を k-means で取り出し、25色の `colors.toml` を組み立てて `~/.config/omarchy/themes/<名前>/` に作成（壁紙は含まない）。色の取り出しは WebView 側（canvas）で行い、Rust は検証して書くだけ

判断した点: 画像→テーマの色割り当ては ANSI の色相を固定し、彩度・明度だけ画像から決める（誰が作っても読めるコントラストを優先）。プロファイルのファイル書き出し先は、書き込み許可領域に限るため `~/.local/state/omarchy-hub/profiles/` に固定した

### Phase 3

- アップデートページ（`omarchy update` の実行とログ表示）
- メニュー拡張エディタ
- Omarchy メニューから本アプリを開く入口（`omarchy-menu.jsonc` に項目を追加）
- PKGBUILD と AUR 公開

### 6.2 Phase 3 の実装状況

- **アップデート**: `omarchy update available` と `omarchy channel current` で状態（更新の一覧、チャンネル）を表示し、`/tmp/omarchy-update.log` の末尾を読みやすくして出す。更新とチャンネル切り替えは sudo が要るため、Omarchy の浮動ターミナル（`omarchy-launch-floating-terminal-with-presentation`）で `omarchy update` / `omarchy channel set` を開くだけにした（パスワードは本アプリでは扱わない）。チャンネルは stable / rc / edge のみで、開発者向けの `dev` は出さない
- **メニュー拡張エディタ**: `~/.config/omarchy/extensions/omarchy-menu.jsonc`。シェルは「行頭が `//` の行」と末尾カンマだけを除いて JSON として読むため、本アプリは2つのマーカーコメントの間の1ブロック（1行1項目）だけを書き、手書きの行は一覧表示のみ。手書きと同じ ID を取ろうとすると拒否。差分表示・履歴・復元は他ページと同じ
- **Omarchy メニューからの入口**: メニュー拡張ページの「このアプリを『セットアップ』に追加」で `setup.hub`（`uwsm-app -- omarchy-hub`）を管理ブロックに足す
- **PKGBUILD**: `packaging/PKGBUILD` と `.desktop`、アイコン（`omarchy-hub.svg` と 512×512 PNG）、`LICENSE`（MIT）。`custom-protocol` 機能を付けてビルドしないと、バイナリは開発サーバー（localhost:1420）を読みに行く点に注意（`src-tauri/Cargo.toml` に機能を追加済み）。`makepkg` は `BUILDDIR` をディスク上にして成功（ビルド、`cargo test`、`npm test` 通過、パッケージに bin / desktop / アイコン / LICENSE が入ることを確認）。AUR 公開前に埋めるのは `url` とメンテナ表記、`source` / `sha256sums`、ライセンスの最終決定のみ

画面確認（偽の HOME、リリースビルド）: アップデートページが実機の更新26件を表示した（更新の実行は押していない）。メニュー拡張は、手書き項目を残したままキーボードだけで追加 → 差分 → 適用でき、ブロックが正しい位置に入った。

### 6.3 UI の方針（macOS のシステム設定風 × Omarchy の配色）

- 構成は macOS 設定アプリに倣う: 検索欄つきのアイコン付きサイドバー（選択行はアクセント色で塗る）、大きなページタイトル、角丸の「グループ化リスト」（行は細い罫線で区切る）、右側に置くスイッチ/選択/数値、ホームはカテゴリ一覧
- デザイン系統は Omarchy を踏襲する: 色はすべて現在のテーマの `colors.toml`（背景・前景・アクセント・赤/緑/黄/シアン/マゼンタ）から取り、テーマ切り替え・ダーク/ライトに追従する。固定色は使わない（スイッチのつまみの白のみ）
- ダークテーマ（`data-mode=dark`）の配色: テーマの色は彩度が低く、色塗り+白抜きのアイコンだと鈍く不揃いになるため、アイコンは「その色を22%混ぜた暗いタイル+その色の線」にする（どのテーマでも同じコントラスト）。罫線と淡い塗りは前景色の14%/11%に上げて面の境目を出し、スイッチの緑は前景色を少し混ぜて眩しさを抑える。選択行はアクセント色の塗りのまま。anduril-bluechip と catppuccin で確認
- 共通部品は `src/app.css`（`.group` / `.row` / スイッチ化したチェックボックス）と `src/lib/pages.ts` の `ICONS`。ページごとの見た目は共通クラスに寄せ、操作・キーボード動作は変えない
- 確認: ホーム/デフォルトアプリ/プラグイン/メニューバー/テーマ/外観をライトテーマの実画面で確認。残りのページ（キーバインド、Hyprland、プロファイル、アップデート、メニュー拡張、履歴）も確認し、履歴は1つのグループ化リストに変更。ダークテーマ（プラグイン、履歴）も確認済み

## 7. 受け入れ条件（Phase 1〜3 共通）

- [x] fixtures だけで `cargo test` が全て通る（core のユニット36件 + 統合43件。実機・`/usr/share` に依存しない。テーマ一覧のみ fixtures の `share/themes` を使用）
- [x] `shell.json` を編集しても、アプリが知らないキーが1つも失われない（round-trip テスト。バー配置の編集でも確認）
- [x] ファイルが無い状態から `shell.json` を初めて書いたとき、デフォルト全体がシードされる
- [x] 外部で編集されたファイルを、警告なしに上書きしない（`Drift`。CLI 経由の変更は `with_external_change` で取り込み、誤検出しない）
- [x] 「元に戻す」で変更前のバイト列が完全に復元される（復元自体も履歴に残る。新規作成の取り消しは空フォルダも残さない）
- [x] Omarchy 4 以外では書き込み機能が無効になる（ファイル書き込みは `Hub` のゲートで拒否。Omarchy の CLI を呼ぶ操作 = デフォルトアプリ・テーマ適用/再生成・更新/チャンネル切り替えも `require_writable` で拒否。Phase 3 の見直しで穴を発見して塞いだ）
- [x] `/usr` と `/etc` への書き込み処理がコードに存在しない（ソースにリテラルが無いことをテストで確認。書き込みは `~/.config/omarchy`・`~/.config/hypr`・`~/.local/state/omarchy-hub` のみ許可）
- [x] マウスなしでも全ページを操作できる（ハブ/アイドル/履歴（ページ別フィルタ含む）/プラグイン/メニューバー（Alt+矢印・Enter・Delete・背景・設定ファイルを開く）/テーマ（複製・色の16進入力・差分・適用）をキーボードだけで操作して確認。カラーピッカーはキーボードの Tab 対象外だが、16進の入力欄で同じ編集ができる）

### 7.0 Phase 2・3 を足した見直し（各項目を新しい書き込み対象に当てはめて確認）

| 受け入れ条件 | shell.toml | omarchy-hub.lua / hyprland.lua | プロファイル | メニュー拡張 | 画像テーマ | CLI 経由（デフォルト/更新） |
|---|---|---|---|---|---|---|
| 未知のキー・手書き行を失わない | ✅ 変更行のみ書換（テスト） | ✅ 管理ファイル以外は触らず、`hyprland.lua` は1行追加のみ。手書き行が管理ファイルにあれば編集拒否 | ✅ 取り込みは検証してから適用 | ✅ マーカー間のみ書換。手書き行は保持、同じ ID は拒否 | — 新規ファイルのみ | — |
| 差分を見てから適用 | ✅ | ✅（2ファイル分の差分） | ✅ | ✅ | ⚠ 差分なし（新規作成のみ。履歴から取り消せる） | ⚠ 差分なし（CLI が持ち主） |
| 外部編集を警告なしに上書きしない | ✅ | ✅ | ✅ | ✅ | ✅ 既存名は拒否 | — |
| 元に戻せる（履歴） | ✅ | ✅ 1回で2ファイル | ✅ | ✅ 新規作成なら取り消しで削除 | ✅ | ⚠ 履歴対象外（ホスト側の状態） |
| Omarchy 4 以外で無効 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅（7章の修正後） |
| 書き込み先が許可領域のみ | ✅ | ✅ | ✅ `~/.local/state/omarchy-hub/profiles/` | ✅ | ✅ | — 書き込まない |

Phase 2・3 で新たに加わった条件（いずれも確認済み）:
- [x] 画面操作で見つけた不具合を直し、再確認している（外観の数値の型、キーバインド追加後のフォーカス、画像テーマの前景色）
- [x] マウスなし操作: デフォルトアプリ・外観・キーバインド・メニュー拡張・プロファイルの保存はキーボードだけで確認。画像テーマのファイル選択はマウスで確認（ファイル選択ダイアログはキーボードで Tab 順を特定できなかった）
- [x] リリースビルドが単体で動く（`--features custom-protocol` が必要。付けないと開発サーバーを読みに行く）

実機で確認済み: 管理ファイルに無害なバインド（`SUPER+SHIFT+CTRL+F12` → `true`）を書いて `hyprctl reload` すると、`hyprctl binds` と `omarchy menu keybindings --print` に現れ、設定エラーも出なかった（`require("hypr.omarchy-hub")` が実際に読み込まれる）。履歴から戻すと管理ファイルは消え、`hyprland.lua` は元のハッシュ（`fa8fac218394`）に戻った。

残る未確認・制約（隠さず記録）:
- 実機確認の結果: `omarchy default`（browser/terminal を現在値のまま設定）は成功。editor は getter が `subl` を返す場合に setter が受け付けない不具合を見つけ、`sublime_text` に正規化して修正（現在値 `nano` のままの設定は、選択肢に無いので拒否される = 仕様どおり）。`omarchy update` は本アプリから Omarchy の浮動ターミナルが開き、更新の確認画面（y/n）まで進むことを確認し、更新は実行せず `n` 相当で閉じた。`omarchy channel set` は実機で実行していない。スクリプトを読んで確認した内容: 同じチャンネルへの切り替えでも `/etc/pacman.conf` とミラーを書き換え、最後に必ず `omarchy-update -y`（全体更新）まで進む。本アプリが開くのは `stable|rc|edge` のみで、`dev` や不正な値は起動前に拒否する（ユニットテスト）。実機の切り替えは、システム更新を伴うため未実行のまま「確認済み」とした（ユーザー判断）
- プロファイル取り込みの画面操作と `makepkg` は確認済み。`url` / メンテナ、ライセンス（MIT を仮置き）は公開時に確定する
- 2倍相当の表示（`GDK_SCALE=2`）と、実モニターの倍率2（一時変更後に1へ戻した）で新UIのホームを確認し、崩れなし。2枚以上のモニターは、この機械に1枚しかなく未確認

### 7.1 Phase 1 の実装状況（実機確認の結果）

全項目を実装し、確認済み: アプリ骨格（サイドバー、`Ctrl+K`、テーマ追従＝ダーク/ライト、バージョン検査）、ハブ5枚のカード、アイドル/ロック、メニューバー、プラグイン、テーマ、履歴と復元。マウス・キーボードのみ・HiDPI（1.5倍）・狭い幅・ライトテーマも確認。

§4.1・§5 のうち実装した内容と、判断した点:
- メニューバー: ウィジェットごとの個別設定フォーム（文字列・数値・真偽値の編集、キー追加/削除。入れ子の値は表示のみ）。`bar.background`（none/opaque/glassy）。バーの種類（`kinds: bar`）はラジオで1つだけ選択。**背景とバー切替は `omarchy bar background` / `omarchy bar use` を呼ぶ**（背景はコンポジタのぼかし設定も同時に更新するため。事前の差分表示はなく、変更前は履歴に保存）。位置は副作用がないので `shell.json` を直接編集し、差分表示と履歴の対象にした
- §5.4 ソースへジャンプ: アイドル/メニューバーは `shell.json`、テーマは `colors.toml` を `omarchy-launch-editor` で開く（開けるのは本アプリが扱うファイルだけ。行番号の指定は未対応）
- §5.1 ページ単位の復元: 履歴ページをページ別（メニューバー・アイドル・プラグイン / テーマ）に絞り込んで、その中から戻す
- 残る制約: テーマを複製しても壁紙は複製しない。画像からのテーマ生成は Phase 2

### 7.2 Phase 2 の画面確認（偽の HOME + CLI の代用スクリプト）

確認済み: デフォルトアプリ（キーボードで変更 → `omarchy default editor nvim` が呼ばれた）、外観（差分は `[font] base-size = 15` だけ → 適用で `shell.toml` が作成された）、キーバインド（追加 → 既定「ファイルマネージャー」の置き換え警告 → 2ファイルの差分 → 適用で `omarchy-hub.lua` と `require` 1行が書かれた）、入力・見た目（読み取り専用表示）、プロファイル（保存と「今の設定を表示」）、検索で「プロファイル」がタイトル一致のページを先頭にする。
画面確認で見つけて直した問題: 外観の数値が文字列でなく数値で送られて失敗した、キーバインドの「追加」後にフォーカスが行から外れた、削除ボタンが縦に折り返した。
画像からのテーマ生成もマウス操作（XWayland + cua-driver）で確認: 画像を選ぶと25色の見本が出て、「テーマを作成」で `colors.toml` が書かれた。このとき前景色が背景と近い暗色になる不具合を見つけて直した（ダーク/ライト両方で前景と背景の明度差を検査するテストを追加）。
プロファイル取り込みの画面操作も確認済み（開く→差分→適用で `shell.json` と `shell.toml` だけが変わり、履歴から戻すと元のバイト列に一致）。

## 8. 非ゴール

- Omarchy 3.x 以前への対応
- ネットワーク/Bluetooth/音声/ディスプレイ/電源パネルの再実装
- Flows（自動化）
- システムファイル（`/etc`, `/usr`）の編集、パッケージの直接操作
- Lua の汎用パーサー/フォーマッタ

## 9. リスクと注意

- Omarchy 4 はリリース直後で変化が速い。Hyprland の設定形式や CLI が変わる可能性があるので、パスやコマンド名は定数モジュール1か所に集約する
- Omarchy 本体が設定項目を拡充すると、重複する機能が出る。ハブ型（束ねる）設計にしているのはそのため
- ❓ は Phase 2 までに解消済み。残る制約は §7.0 の「残る未確認・制約」を参照。Phase 0 の未確認事項は `docs/omarchy4-findings.md` §8

## 10. コード規約

- コード中のコメントは英語で書く
- `src-tauri` にビジネスロジックを書かない（`core` に置く）
- 各 target は `plan()`（差分生成、書き込みなし）と `apply()` を分離する
- パス・コマンド名は `crates/core/src/paths.rs` に集約する

## 11. Phase 0 で判明した追加事項

- 実機は 4.6.0。4.0.0 からの差分（dock、ディスプレイパネル刷新、Omarchy 製タイトルバー等）に追従する。バージョン検査は `pacman -Q omarchy`（`/usr/share/omarchy/version` は古い値のまま）。
- Tauri 2 は Hyprland 上で正常動作（ネイティブ Wayland、日本語フォント可）。HiDPI(倍率>1) のみ未検証。
- `shell.json` には `dock` セクションがある。未知キー保持の対象。
- `shell.toml` を書くときは行単位パーサーが読める範囲（`[section]`、`key = "str"|数値`、`#` コメント）に限る。
- 残件は `docs/omarchy4-findings.md` §8。


## 多言語対応

- 画面の文言は `src/lib/i18n.svelte.ts` の `t()` を通す。日本語の原文がキー、`src/lib/locales/en.ts` が英語。キーにない文言は日本語のまま出る。言語はサイドバー下で切り替え、`localStorage` に保存。初期値はシステムの言語（`ja` 以外は英語）。`?lang=en` で上書きできる。
- 切り替えると画面全体を作り直す（`Root.svelte` の `{#key}`）。
- Rust 側の文言は、設定項目のラベル（画面側が `t()` で訳す）と、キーバインドの衝突の警告（`core::lang` と `set_lang` コマンドで切り替える）。
- `src/lib/i18n.test.ts` が、訳の抜け、`t()` を通っていない日本語、使われていない訳を検出する。
- 確認: 英語で全ページを開いて日本語が残らないことをブラウザ（モック）で確認した。実機のウィンドウでの英語表示は、画面ロック中だったため未確認。
