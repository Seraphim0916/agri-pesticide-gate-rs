<div align="center">

# agri-pesticide-gate-rs

<img src="docs/hero.zh-TW.png" alt="agri-pesticide-gate-rs 逐欄查核 RAG 或 LLM 送出的結構化候選資料，比對合成登記簿後回傳 active、revoked 或 blocked" width="820"/>

[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-informational)](Cargo.toml)
[![rust](https://img.shields.io/badge/rust-edition%202024-orange)](Cargo.toml)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](src/lib.rs)

[English](README.md) · **繁體中文** · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

> [!WARNING]
> 範例登記簿完全是虛構的。本專案示範的是一種軟體管控機制，無法授權任何實際的農藥使用。這裡所有的登記、期限與數值，都不可用作施藥建議或法規依據。

## agri-pesticide-gate-rs 是什麼？

這是用合成資料示範的 Rust 函式庫、命令列工具與 MCP 標準輸入輸出伺服器，處理的是**結構化**的檢索結果或模型提案。檢索增強生成（RAG）流程或大型語言模型（LLM）先把農藥相關的回答整理成五個欄位，再由這道查核逐欄比對受信任的登記簿，只放行登記簿上本來就有的資料。已撤銷、過期、不明、查無資料或互相衝突的內容，一律不予呈現。

## 離線試跑

需備妥支援 2024 版次的 Rust、用來編譯內建 SQLite 的 C 編譯器，以及鎖定版本套件的本機副本。不需要下載資料庫，也不需要帳號。請在全新簽出的目錄執行以下指令。建置工具只會建立新檔，不會覆寫既有檔案。

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo run --offline --quiet -- fixture demo.sqlite
cargo run --offline --quiet -- check demo.sqlite <<'JSON'
{"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","claims":"露地 6 天／設施 12 日；IRAC 4A"}
JSON
```

合成許可證在協調世界時 2099 年 12 月 31 日當天仍有效，在那之前預期的輸出是：

```json
{"status":"active","permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12","system":"IRAC","code":"4A"}
```

## 指令

```
agri-pesticide-gate fixture|check|serve DATABASE
```

| 指令 | 作用 |
|---|---|
| `fixture DATABASE` | 建立合成的 SQLite 登記簿。絕不覆寫既有檔案。 |
| `check DATABASE` | 從標準輸入讀取一筆 JSON 候選資料，並印出一筆判定結果。 |
| `serve DATABASE` | 啟動 MCP 標準輸入輸出伺服器，只提供 `gate_candidate` 這一個工具。 |

`check` 與 `serve` 以唯讀方式開啟資料庫。程序正常結束，代表已經產生判定結果；其他任何情況都應停止呈現該提案。

## 判定規則

| 合成許可證 | 登記內容 | 欄位符合時 |
|---|---|---|
| `DEMO-3` | Example-A，3% GR | `active` |
| `DEMO-10` | Example-A，10% GR | `active` |
| `LIQUID`、`LOW-SC`、`HIGH-GR` | Example-A，40.64% SC、3% SC、40.64% GR | `blocked` |
| `BANNED` | Example-B，3% GR | `blocked` |
| `REVOKED` | 已撤銷 | 僅回傳 `revoked` |
| `EXPIRED`、`UNKNOWN`、查無資料 | 過期或無法確認 | 僅回傳 `blocked` |

1. 用同一筆唯讀查詢取得許可證、成分限制及特定劑型例外。即使許可證有效，禁用規定仍優先。判定日期由程式從 UTC 時鐘讀取，或由受信任的函式庫呼叫端提供；候選資料無法指定日期。
2. 成分、濃度與劑型要一起比對。固定小數位計算可避免四捨五入造成誤放行；混合濃度或代碼不明確時一律拒絕。
3. 安全採收期（PHI）須同時標明露地和設施，再比對殺蟲劑（IRAC）或殺菌劑（FRAC）抗藥性分組的完整代碼。`DEMO-10` 可用 `露地 2.5 天；設施 5 天；FRAC 11`。`110` 無法冒充 `11`；把露地與設施對調也會失敗。
4. 只有 `status` 為 `active` 時，才呈現**回傳物件本身**的登記欄位。撤銷僅回傳 `revoked`；過期、不明、查無資料或資料衝突僅回傳 `blocked`，不附任何提案文字或產品資料。程序失敗或協定出錯時也應停止呈現。不可把原始生成文字接回結果。

## 輸入

`check` 只接受一個 JSON 物件，而且必須恰好是範例中的五個字串欄位：`permit`、`ingredient`、`strength`、`formulation` 與 `claims`。

- `claims` 必須有三段標示清楚的資料，以分號、斜線或換行分隔：露地期限、設施期限與抗藥性分組。每種標示只能出現一次。
- 標示可用英文或繁體中文：`field` 或 `露地`、`facility` 或 `設施`、`IRAC` 或 `FRAC`。期限以 `days`、`天` 或 `日` 結尾。
- 會統一全形英數與大小寫。
- 整個 `claims` 欄位以 512 個 UTF-8 位元組為限。

## MCP 伺服器

服務每行接受一則 JSON-RPC 訊息，含換行字元最多 65,536 位元組。

```sh
cargo run --offline --quiet -- serve demo.sqlite <<'JSONL'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"gate_candidate","arguments":{"permit":"LIQUID","ingredient":"Example-A","strength":"40.64%","formulation":"SC","claims":"field 6 days; facility 12 days; IRAC 4A"}}}
JSONL
```

第 3 筆呼叫的文字結果只有 `{"status":"blocked"}`。用戶端無法指定其他檔案，也無法執行 SQL。伺服器會回應 `initialize`、`ping`、`tools/list` 與 `tools/call`；在 `initialize` 之前送出的呼叫會被拒絕。

## 限制

範例未包含實際法域、作物、防治對象、用量或歷次核准紀錄。正式應用需另行取得具版本的權威資料及完整適用條件。自由文字須先轉為候選欄位才能送進查核；無法解析就停止。

## 授權

[MIT](LICENSE)
