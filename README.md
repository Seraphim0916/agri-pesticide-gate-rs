<div align="center">

# agri-pesticide-gate-rs

<img src="docs/hero.png" alt="agri-pesticide-gate-rs checks structured RAG or LLM proposals field by field against a synthetic register and returns active, revoked or blocked" width="820"/>

[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-informational)](Cargo.toml)
[![rust](https://img.shields.io/badge/rust-edition%202024-orange)](Cargo.toml)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](src/lib.rs)

**English** · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [한국어](README.ko.md)

</div>

> [!WARNING]
> The example register is entirely fictional. This project illustrates a software control and cannot authorize real pesticide use. Do not treat any permit, interval or value here as agronomic advice or a legal basis.

## What is agri-pesticide-gate-rs?

A deterministic Rust library, CLI and MCP stdio server for **structured** retrieval or model proposals. A retrieval-augmented (RAG) pipeline or a large language model (LLM) proposes a pesticide answer as five fields; the gate checks every field against a trusted register and lets only the register's own rows through. Anything revoked, expired, unknown, missing or conflicting is suppressed.

## Try it offline

Use Rust with edition 2024 support, a C compiler for bundled SQLite and a local copy of the locked crates. No database download or account is required. Run the following in a fresh checkout. The builder refuses to overwrite a file.

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo run --offline --quiet -- fixture demo.sqlite
cargo run --offline --quiet -- check demo.sqlite <<'JSON'
{"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","claims":"露地 6 天／設施 12 日；IRAC 4A"}
JSON
```

Expected through 2099-12-31 UTC:

```json
{"status":"active","permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12","system":"IRAC","code":"4A"}
```

## Commands

```
agri-pesticide-gate fixture|check|serve DATABASE
```

| Command | What it does |
|---|---|
| `fixture DATABASE` | Create the synthetic SQLite register. An existing file is never overwritten. |
| `check DATABASE` | Read one JSON candidate on stdin and print one decision. |
| `serve DATABASE` | Run the MCP stdio server with the single tool `gate_candidate`. |

`check` and `serve` open the database read-only. A successful process exit means a decision was produced; on any other outcome, suppress the proposal.

## Decision rules

| Synthetic permit | Register | Matching proposal |
|---|---|---|
| `DEMO-3` | Example-A, 3% GR | `active` |
| `DEMO-10` | Example-A, 10% GR | `active` |
| `LIQUID`, `LOW-SC`, `HIGH-GR` | Example-A, 40.64% SC, 3% SC, 40.64% GR | `blocked` |
| `BANNED` | Example-B, 3% GR | `blocked` |
| `REVOKED` | Revoked | `revoked` only |
| `EXPIRED`, `UNKNOWN`, absent | Expired or uncertain | `blocked` only |

1. Read the permit, substance rule and exact exception in one SQLite query. An active permit alone is insufficient. The evaluation date comes from the UTC clock or a trusted library caller.
2. Match ingredient, strength and formulation together. Fixed-point parsing rejects rounding, mixed concentrations and ambiguous codes.
3. Require both pre-harvest intervals (PHI) and the exact IRAC or FRAC resistance group. For `DEMO-10` use `field 2.5 days; facility 5 days; FRAC 11`. A value of `110` cannot match `11`. Swapping the two scopes fails.
4. Render **only the returned object** when `status` is `active`. Revoked, expired, unknown, missing and conflicting records return no proposed text or product data. On process failure or a protocol error, suppress the proposal.

## Input

`check` accepts one JSON object with exactly the five string fields in the example: `permit`, `ingredient`, `strength`, `formulation` and `claims`.

- `claims` uses three labeled clauses separated by `;`, `/` or newlines: a field interval, a facility interval and a resistance group. Each label may appear once.
- Labels may be written in English or Traditional Chinese: `field` or `露地`, `facility` or `設施`, `IRAC` or `FRAC`. Intervals end in `days`, `天` or `日`.
- Full-width ASCII and letter case are normalized.
- The complete `claims` field is limited to 512 UTF-8 bytes.

## MCP server

The service accepts one JSON-RPC message per line, up to 65,536 bytes including the newline.

```sh
cargo run --offline --quiet -- serve demo.sqlite <<'JSONL'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"gate_candidate","arguments":{"permit":"LIQUID","ingredient":"Example-A","strength":"40.64%","formulation":"SC","claims":"field 6 days; facility 12 days; IRAC 4A"}}}
JSONL
```

Request 3 returns `{"status":"blocked"}` as text content. The stdio client cannot select a different file or run SQL. The server answers `initialize`, `ping`, `tools/list` and `tools/call`; calls made before `initialize` are refused.

## Limits

The fixture has no jurisdiction, crop, pest, application rate or real approval history. A production integration would need authoritative, versioned rules for all relevant conditions. Free text must be converted into candidate fields before it reaches the gate; if it cannot be parsed, stop.

## License

[MIT](LICENSE)
