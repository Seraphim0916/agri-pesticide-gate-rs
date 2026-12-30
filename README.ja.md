<div align="center">

# agri-pesticide-gate-rs

<img src="docs/hero.ja.png" alt="agri-pesticide-gate-rs は RAG や LLM が出した構造化候補を合成の登録簿と項目ごとに照合し、active・revoked・blocked のいずれかを返します" width="820"/>

[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-informational)](Cargo.toml)
[![rust](https://img.shields.io/badge/rust-edition%202024-orange)](Cargo.toml)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](src/lib.rs)

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · **日本語** · [한국어](README.ko.md)

</div>

> [!WARNING]
> サンプルの登録簿は完全に架空のものです。このプロジェクトはソフトウェアによる制御の例を示すもので、実際の農薬使用を許可するものではありません。ここに出てくる許可証・日数・数値を、栽培上の助言や法的根拠として扱わないでください。

## agri-pesticide-gate-rs とは

**構造化された**検索結果やモデルの提案を対象とする、決定的に動作する Rust のライブラリ、CLI、MCP stdio サーバーです。検索拡張生成（RAG）のパイプラインや大規模言語モデル（LLM）が農薬に関する回答を 5 つのフィールドとして提案し、このゲートがすべてのフィールドを信頼できる登録簿と照合して、登録簿にある行だけを通します。取り消し済み、期限切れ、不明、該当なし、矛盾のあるものは表示させません。

## オフラインで試す

edition 2024 に対応した Rust、同梱の SQLite をビルドするための C コンパイラ、ロックされたクレートのローカルコピーを用意してください。データベースのダウンロードもアカウントも不要です。チェックアウトしたばかりの状態で次のコマンドを実行します。フィクスチャの作成は既存のファイルを上書きしません。

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo run --offline --quiet -- fixture demo.sqlite
cargo run --offline --quiet -- check demo.sqlite <<'JSON'
{"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","claims":"露地 6 天／設施 12 日；IRAC 4A"}
JSON
```

UTC の 2099-12-31 までは、次の出力になります。

```json
{"status":"active","permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12","system":"IRAC","code":"4A"}
```

## コマンド

```
agri-pesticide-gate fixture|check|serve DATABASE
```

| コマンド | 動作 |
|---|---|
| `fixture DATABASE` | 合成の SQLite 登録簿を作成します。既存のファイルは決して上書きしません。 |
| `check DATABASE` | 標準入力から JSON の候補を 1 件読み取り、判定を 1 件出力します。 |
| `serve DATABASE` | ツール `gate_candidate` だけを提供する MCP stdio サーバーを起動します。 |

`check` と `serve` はデータベースを読み取り専用で開きます。プロセスが正常終了した場合は、判定が出力されています。それ以外の場合は、提案を表示しないでください。

## 判定ルール

| 合成の許可証 | 登録内容 | 項目が一致した場合 |
|---|---|---|
| `DEMO-3` | Example-A、3% GR | `active` |
| `DEMO-10` | Example-A、10% GR | `active` |
| `LIQUID`、`LOW-SC`、`HIGH-GR` | Example-A、40.64% SC、3% SC、40.64% GR | `blocked` |
| `BANNED` | Example-B、3% GR | `blocked` |
| `REVOKED` | 取り消し済み | `revoked` のみ |
| `EXPIRED`、`UNKNOWN`、該当なし | 期限切れまたは確認不能 | `blocked` のみ |

1. 許可証、成分ごとの規則、厳密に一致する例外を、1 回の SQLite クエリで読み取ります。許可証が有効というだけでは不十分です。評価日は UTC の時計、または信頼できるライブラリ呼び出し元から与えられます。
2. 成分、濃度、剤型をまとめて照合します。固定小数点での解析により、丸め、混合濃度、あいまいなコードを拒否します。
3. 収穫前日数（PHI）は露地と施設の両方が必要で、IRAC または FRAC の抵抗性分類も完全に一致しなければなりません。`DEMO-10` には `field 2.5 days; facility 5 days; FRAC 11` を使います。`110` は `11` に一致しません。2 つの区分を入れ替えても失敗します。
4. `status` が `active` のときに、**返されたオブジェクトだけ**を表示してください。取り消し済み、期限切れ、不明、該当なし、矛盾のあるレコードについては、提案されたテキストも製品データも返しません。プロセスの失敗やプロトコルエラーの場合も、提案を表示しないでください。

## 入力

`check` が受け付けるのは、例にある 5 つの文字列フィールド（`permit`、`ingredient`、`strength`、`formulation`、`claims`）だけを持つ JSON オブジェクト 1 つです。

- `claims` は、ラベルの付いた 3 つの節を `;`、`/`、または改行で区切って書きます。露地の日数、施設の日数、抵抗性分類の 3 つです。各ラベルは 1 回しか使えません。
- ラベルは英語または繁体字中国語で書けます：`field` または `露地`、`facility` または `設施`、`IRAC` または `FRAC`。日数の末尾は `days`、`天`、`日` のいずれかです。
- 全角の英数字と大文字・小文字は正規化されます。
- `claims` フィールド全体は UTF-8 で 512 バイトまでです。

## MCP サーバー

サービスは 1 行につき 1 つの JSON-RPC メッセージを受け付けます。改行を含めて 65,536 バイトまでです。

```sh
cargo run --offline --quiet -- serve demo.sqlite <<'JSONL'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"gate_candidate","arguments":{"permit":"LIQUID","ingredient":"Example-A","strength":"40.64%","formulation":"SC","claims":"field 6 days; facility 12 days; IRAC 4A"}}}
JSONL
```

リクエスト 3 は、テキストコンテンツとして `{"status":"blocked"}` を返します。stdio クライアントは別のファイルを選ぶことも、SQL を実行することもできません。サーバーは `initialize`、`ping`、`tools/list`、`tools/call` に応答し、`initialize` より前の呼び出しは拒否します。

## 制限

フィクスチャには、管轄、作物、対象病害虫、使用量、実際の承認履歴は含まれていません。本番で利用するには、関係するすべての条件について、権威があり、バージョン管理されたルールが別途必要です。自由記述のテキストは、ゲートに渡す前に候補のフィールドへ変換してください。解析できない場合は、そこで止めます。

## ライセンス

[MIT](LICENSE)
