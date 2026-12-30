<div align="center">

# agri-pesticide-gate-rs

<img src="docs/hero.ko.png" alt="agri-pesticide-gate-rs는 RAG나 LLM이 내놓은 구조화된 후보를 합성 등록부와 필드별로 대조하고 active, revoked, blocked 중 하나를 반환합니다" width="820"/>

[![license](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
[![version](https://img.shields.io/badge/version-0.1.0-informational)](Cargo.toml)
[![rust](https://img.shields.io/badge/rust-edition%202024-orange)](Cargo.toml)
[![unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](src/lib.rs)

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · **한국어**

</div>

> [!WARNING]
> 예제 등록부는 전부 가상의 데이터입니다. 이 프로젝트는 소프트웨어 통제 방식을 보여 주는 예시이며 실제 농약 사용을 허가할 수 없습니다. 여기에 나오는 허가증, 기간, 수치를 영농 조언이나 법적 근거로 삼지 마세요.

## agri-pesticide-gate-rs란?

**구조화된** 검색 결과나 모델 제안을 다루는, 결정적으로 동작하는 Rust 라이브러리이자 CLI, MCP stdio 서버입니다. 검색 증강 생성(RAG) 파이프라인이나 대규모 언어 모델(LLM)이 농약에 관한 답변을 다섯 개의 필드로 제안하면, 이 게이트가 모든 필드를 신뢰할 수 있는 등록부와 대조해 등록부에 있는 행만 통과시킵니다. 취소되었거나, 만료되었거나, 알 수 없거나, 없거나, 서로 충돌하는 내용은 표시되지 않습니다.

## 오프라인으로 실행해 보기

edition 2024를 지원하는 Rust, 내장 SQLite를 빌드할 C 컴파일러, 잠긴 버전의 크레이트 로컬 사본이 필요합니다. 데이터베이스를 내려받거나 계정을 만들 필요는 없습니다. 새로 체크아웃한 디렉터리에서 아래 명령을 실행하세요. 픽스처 생성은 기존 파일을 덮어쓰지 않습니다.

```sh
cargo test --offline
cargo clippy --offline --all-targets -- -D warnings
cargo run --offline --quiet -- fixture demo.sqlite
cargo run --offline --quiet -- check demo.sqlite <<'JSON'
{"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","claims":"露地 6 天／設施 12 日；IRAC 4A"}
JSON
```

UTC 기준 2099-12-31까지는 다음과 같이 출력됩니다.

```json
{"status":"active","permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12","system":"IRAC","code":"4A"}
```

## 명령

```
agri-pesticide-gate fixture|check|serve DATABASE
```

| 명령 | 동작 |
|---|---|
| `fixture DATABASE` | 합성 SQLite 등록부를 만듭니다. 기존 파일은 절대 덮어쓰지 않습니다. |
| `check DATABASE` | 표준 입력에서 JSON 후보 하나를 읽고 판정 하나를 출력합니다. |
| `serve DATABASE` | `gate_candidate` 도구 하나만 제공하는 MCP stdio 서버를 실행합니다. |

`check`와 `serve`는 데이터베이스를 읽기 전용으로 엽니다. 프로세스가 정상 종료되었다면 판정이 나온 것입니다. 그 밖의 경우에는 제안을 표시하지 마세요.

## 판정 규칙

| 합성 허가증 | 등록 내용 | 필드가 일치할 때 |
|---|---|---|
| `DEMO-3` | Example-A, 3% GR | `active` |
| `DEMO-10` | Example-A, 10% GR | `active` |
| `LIQUID`, `LOW-SC`, `HIGH-GR` | Example-A, 40.64% SC, 3% SC, 40.64% GR | `blocked` |
| `BANNED` | Example-B, 3% GR | `blocked` |
| `REVOKED` | 취소됨 | `revoked`만 반환 |
| `EXPIRED`, `UNKNOWN`, 없음 | 만료되었거나 확인 불가 | `blocked`만 반환 |

1. 허가증, 성분 규칙, 정확히 일치하는 예외를 한 번의 SQLite 쿼리로 읽습니다. 허가증이 유효하다는 것만으로는 충분하지 않습니다. 평가 날짜는 UTC 시계 또는 신뢰할 수 있는 라이브러리 호출자가 제공합니다.
2. 성분, 농도, 제형을 함께 대조합니다. 고정 소수점 파싱으로 반올림, 혼합 농도, 모호한 코드를 거부합니다.
3. 수확 전 사용 제한 기간(PHI)은 노지와 시설 두 가지가 모두 있어야 하고, IRAC 또는 FRAC 저항성 그룹도 정확히 일치해야 합니다. `DEMO-10`에는 `field 2.5 days; facility 5 days; FRAC 11`을 사용합니다. `110`은 `11`과 일치하지 않습니다. 두 구분을 서로 바꿔도 실패합니다.
4. `status`가 `active`일 때 **반환된 객체만** 표시하세요. 취소, 만료, 불명, 누락, 충돌 상태의 기록에는 제안된 텍스트나 제품 데이터가 반환되지 않습니다. 프로세스가 실패하거나 프로토콜 오류가 나면 제안을 표시하지 마세요.

## 입력

`check`는 예제에 있는 다섯 개의 문자열 필드(`permit`, `ingredient`, `strength`, `formulation`, `claims`)만 가진 JSON 객체 하나를 받습니다.

- `claims`는 레이블이 붙은 세 개의 절을 `;`, `/` 또는 줄바꿈으로 구분해 씁니다. 노지 기간, 시설 기간, 저항성 그룹입니다. 각 레이블은 한 번만 쓸 수 있습니다.
- 레이블은 영어나 번체 중국어로 쓸 수 있습니다: `field` 또는 `露地`, `facility` 또는 `設施`, `IRAC` 또는 `FRAC`. 기간은 `days`, `天`, `日` 중 하나로 끝납니다.
- 전각 영숫자와 대소문자는 정규화됩니다.
- `claims` 필드 전체는 UTF-8 기준 512바이트로 제한됩니다.

## MCP 서버

서비스는 한 줄에 JSON-RPC 메시지 하나를 받으며, 줄바꿈을 포함해 최대 65,536바이트입니다.

```sh
cargo run --offline --quiet -- serve demo.sqlite <<'JSONL'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"1"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"gate_candidate","arguments":{"permit":"LIQUID","ingredient":"Example-A","strength":"40.64%","formulation":"SC","claims":"field 6 days; facility 12 days; IRAC 4A"}}}
JSONL
```

3번 요청은 텍스트 콘텐츠로 `{"status":"blocked"}`를 반환합니다. stdio 클라이언트는 다른 파일을 선택하거나 SQL을 실행할 수 없습니다. 서버는 `initialize`, `ping`, `tools/list`, `tools/call`에 응답하며, `initialize` 이전의 호출은 거부합니다.

## 한계

픽스처에는 관할 지역, 작물, 방제 대상, 사용량, 실제 승인 이력이 들어 있지 않습니다. 실제 서비스에 적용하려면 관련된 모든 조건에 대해 권위 있고 버전이 관리되는 규칙이 따로 필요합니다. 자유 형식의 텍스트는 게이트에 넘기기 전에 후보 필드로 변환해야 하며, 파싱할 수 없으면 거기서 멈추세요.

## 라이선스

[MIT](LICENSE)
