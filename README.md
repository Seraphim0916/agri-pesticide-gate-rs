# Pesticide answer gate · 農藥回答查核

A deterministic Rust library, CLI and MCP stdio server for **structured** retrieval or model proposals. The example register is entirely fictional. It illustrates a software control and cannot authorize real pesticide use.

這是用合成資料示範的 Rust 函式庫、命令列工具與 MCP 標準輸入輸出伺服器。它逐欄查核檢索增強生成（RAG）或大型語言模型（LLM）送出的候選資料。所有登記、期限與數值皆為虛構，不可用作施藥建議或法規依據。

## Try it offline · 離線試跑

Use Rust with edition 2024 support, a C compiler for bundled SQLite and a local copy of the locked crates. No database download or account is required. Run the following in a fresh checkout. The builder refuses to overwrite a file.

需備妥支援 2024 版次的 Rust、編譯 SQLite 的 C 編譯器及鎖定版本的離線套件。請在新目錄執行以下指令。建置工具只會建立新檔。

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo run --offline --quiet -- fixture demo.sqlite
cargo run --offline --quiet -- check demo.sqlite <<'JSON'
{"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","claims":"露地 6 天／設施 12 日；IRAC 4A"}
JSON
```

Expected through 2099-12-31 UTC · 合成許可證在協調世界時 2099 年 12 月 31 日當天仍有效。

```json
{"status":"active","permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12","system":"IRAC","code":"4A"}
```

## Decision rules · 判定規則

| Synthetic permit · 合成許可證 | Register · 登記內容 | Matching proposal · 欄位符合時 |
|---|---|---|
| `DEMO-3` | Example-A, 3% GR | `active` |
| `DEMO-10` | Example-A, 10% GR | `active` |
| `LIQUID`, `LOW-SC`, `HIGH-GR` | Example-A, 40.64% SC, 3% SC, 40.64% GR | `blocked` |
| `BANNED` | Example-B, 3% GR | `blocked` |
| `REVOKED` | Revoked · 已撤銷 | `revoked` only |
| `EXPIRED`, `UNKNOWN`, absent · 查無資料 | Expired or uncertain · 過期或無法確認 | `blocked` only |

1. Read the permit, substance rule and exact exception in one SQLite query. An active permit alone is insufficient. The evaluation date comes from the UTC clock or a trusted library caller.
2. Match ingredient, strength and formulation together. Fixed-point parsing rejects rounding, mixed concentrations and ambiguous codes.
3. Require both pre-harvest intervals (PHI) and the exact IRAC or FRAC resistance group. For `DEMO-10` use `field 2.5 days; facility 5 days; FRAC 11`. A value of `110` cannot match `11`. Swapping the two scopes fails.
4. Render **only the returned object** when `status` is `active`. Revoked, expired, unknown, missing and conflicting records return no proposed text or product data. On process failure or a protocol error, suppress the proposal. A successful process exit means a decision was produced.

1. 用同一筆唯讀查詢取得許可證、成分限制及特定劑型例外。即使許可證有效，禁用規定仍優先。日期由程式讀取，候選資料無法指定。
2. 成分、濃度與劑型要一起比對。固定小數位計算可避免四捨五入誤放行，混合濃度或劑型一律拒絕。
3. 安全採收期（PHI）須同時標明露地和設施。再比對殺蟲劑或殺菌劑抗藥性分組的完整代碼。`DEMO-10` 可用 `露地 2.5 天；設施 5 天；FRAC 11`。
4. 只呈現 `active` 回傳的登記欄位。撤銷僅回傳 `revoked`，過期、不明或資料衝突僅回傳 `blocked`。程序或協定出錯也應停止呈現。不可把原始生成文字接回結果。

## Input and MCP · 輸入與工具呼叫

`check` accepts one JSON object with exactly the five string fields in the example. `claims` uses three labeled clauses separated by `;`, `/` or newlines. Full-width ASCII and letter case are normalized. The complete claims field is limited to 512 UTF-8 bytes. The service accepts one JSON-RPC message per line, up to 65,536 bytes including the newline.

`check` 只收範例中的五個字串欄位。`claims` 必須有三段標示清楚的資料，以分號、斜線或換行分隔。會統一全形英數與大小寫。該欄以 512 位元組為限，每行訊息含換行最多 65,536 位元組。自由文字須先轉為候選欄位，無法解析就停止。

```sh
cargo run --offline --quiet -- serve demo.sqlite <<'JSONL'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"gate_candidate","arguments":{"permit":"LIQUID","ingredient":"Example-A","strength":"40.64%","formulation":"SC","claims":"field 6 days; facility 12 days; IRAC 4A"}}}
JSONL
```

Request 3 returns `{"status":"blocked"}` as text content. The stdio client cannot select a different file or run SQL. The fixture has no jurisdiction, crop, pest, application rate or real approval history. A production integration would need authoritative, versioned rules for all relevant conditions.

第 3 筆呼叫的文字結果只有 `{"status":"blocked"}`。用戶端無法指定其他檔案或執行 SQL。範例未包含實際法域、作物、防治對象、用量或歷次核准紀錄。正式應用需另行取得具版本的權威資料及完整適用條件。

[MIT License · 授權條款](LICENSE)
