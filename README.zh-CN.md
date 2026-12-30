<div align="center">

# agri-pesticide-gate-rs

<img src="docs/hero.zh-CN.png" alt="agri-pesticide-gate-rs 逐字段核查 RAG 或 LLM 给出的结构化候选数据，比对合成登记簿后返回 active、revoked 或 blocked" width="820"/>

[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-informational)](Cargo.toml)
[![rust](https://img.shields.io/badge/rust-edition%202024-orange)](Cargo.toml)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](src/lib.rs)

[English](README.md) · [繁體中文](README.zh-TW.md) · **简体中文** · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

> [!WARNING]
> 示例登记簿完全是虚构的。本项目演示的是一种软件管控机制，不能授权任何实际的农药使用。这里所有的登记、期限和数值，都不可用作施药建议或法规依据。

## agri-pesticide-gate-rs 是什么？

这是用合成数据演示的 Rust 库、命令行工具和 MCP 标准输入输出服务器，处理的是**结构化**的检索结果或模型提案。检索增强生成（RAG）流程或大语言模型（LLM）先把与农药相关的回答整理成五个字段，再由这道核查逐字段比对受信任的登记簿，只放行登记簿上本来就有的数据。已撤销、过期、不明、查无数据或相互冲突的内容，一律不予呈现。

## 离线试运行

需要准备支持 2024 版次的 Rust、用于编译内置 SQLite 的 C 编译器，以及锁定版本 crate 的本地副本。不需要下载数据库，也不需要账号。请在全新检出的目录中运行以下命令。构建工具只会创建新文件，不会覆盖已有文件。

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo run --offline --quiet -- fixture demo.sqlite
cargo run --offline --quiet -- check demo.sqlite <<'JSON'
{"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","claims":"露地 6 天／設施 12 日；IRAC 4A"}
JSON
```

合成许可证在协调世界时 2099 年 12 月 31 日当天仍然有效，在那之前预期的输出是：

```json
{"status":"active","permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12","system":"IRAC","code":"4A"}
```

## 命令

```
agri-pesticide-gate fixture|check|serve DATABASE
```

| 命令 | 作用 |
|---|---|
| `fixture DATABASE` | 创建合成的 SQLite 登记簿。绝不覆盖已有文件。 |
| `check DATABASE` | 从标准输入读取一条 JSON 候选数据，并打印一条判定结果。 |
| `serve DATABASE` | 启动 MCP 标准输入输出服务器，只提供 `gate_candidate` 这一个工具。 |

`check` 和 `serve` 以只读方式打开数据库。进程正常退出，表示已经产生判定结果；其他任何情况都应停止呈现该提案。

## 判定规则

| 合成许可证 | 登记内容 | 字段匹配时 |
|---|---|---|
| `DEMO-3` | Example-A，3% GR | `active` |
| `DEMO-10` | Example-A，10% GR | `active` |
| `LIQUID`、`LOW-SC`、`HIGH-GR` | Example-A，40.64% SC、3% SC、40.64% GR | `blocked` |
| `BANNED` | Example-B，3% GR | `blocked` |
| `REVOKED` | 已撤销 | 仅返回 `revoked` |
| `EXPIRED`、`UNKNOWN`、查无数据 | 过期或无法确认 | 仅返回 `blocked` |

1. 用同一次只读查询取得许可证、成分限制和特定剂型例外。即使许可证有效，禁用规定仍然优先。判定日期由程序从 UTC 时钟读取，或由受信任的库调用方提供；候选数据无法指定日期。
2. 成分、浓度和剂型要一起比对。定点数计算可避免四舍五入造成误放行；混合浓度或代码不明确时一律拒绝。
3. 安全间隔期（PHI）须同时标明露地和设施，再比对杀虫剂（IRAC）或杀菌剂（FRAC）抗药性分组的完整代码。`DEMO-10` 可用 `field 2.5 days; facility 5 days; FRAC 11`。`110` 无法冒充 `11`；把露地与设施对调也会失败。
4. 只有 `status` 为 `active` 时，才呈现**返回对象本身**的登记字段。撤销仅返回 `revoked`；过期、不明、查无数据或数据冲突仅返回 `blocked`，不附带任何提案文本或产品数据。进程失败或协议出错时也应停止呈现。不可把原始生成文本接回结果。

## 输入

`check` 只接受一个 JSON 对象，而且必须恰好是示例中的五个字符串字段：`permit`、`ingredient`、`strength`、`formulation` 和 `claims`。

- `claims` 必须有三段带明确标签的内容，以分号、斜线或换行分隔：露地期限、设施期限和抗药性分组。每种标签只能出现一次。
- 标签可用英文或繁体中文书写：`field` 或 `露地`、`facility` 或 `設施`、`IRAC` 或 `FRAC`。期限以 `days`、`天` 或 `日` 结尾。
- 会统一全角英文数字与大小写。
- 整个 `claims` 字段以 512 个 UTF-8 字节为限。

## MCP 服务器

服务每行接受一条 JSON-RPC 消息，含换行符最多 65,536 字节。

```sh
cargo run --offline --quiet -- serve demo.sqlite <<'JSONL'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"gate_candidate","arguments":{"permit":"LIQUID","ingredient":"Example-A","strength":"40.64%","formulation":"SC","claims":"field 6 days; facility 12 days; IRAC 4A"}}}
JSONL
```

第 3 个调用的文本结果只有 `{"status":"blocked"}`。客户端无法指定其他文件，也无法执行 SQL。服务器会响应 `initialize`、`ping`、`tools/list` 和 `tools/call`；在 `initialize` 之前发出的调用会被拒绝。

## 限制

示例未包含实际的法域、作物、防治对象、用量或历次核准记录。正式应用需要另行取得带版本的权威数据及完整的适用条件。自由文本须先转换为候选字段才能送入核查；无法解析就停止。

## 许可证

[MIT](LICENSE)
