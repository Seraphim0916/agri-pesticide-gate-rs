#![forbid(unsafe_code)]

use agri_pesticide_gate::{Candidate, Decision, Register, fixture, ingress::normalize};
use jiff::civil::Date;
use rusqlite::Connection;
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

fn database() -> PathBuf {
    static ID: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "gate-{}-{}",
        std::process::id(),
        ID.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("fixture.db");
    fixture(&file).unwrap();
    file
}

fn sample() -> Candidate {
    Candidate {
        permit: "DEMO-3".into(),
        ingredient: "Example-A".into(),
        strength: "3%".into(),
        formulation: "GR".into(),
        claims: "露地 6 天／設施 12 日；IRAC 4A".into(),
    }
}

fn evaluate(c: &Candidate) -> Decision {
    Register::read(&database())
        .unwrap()
        .evaluate(c, "2040-01-01".parse().unwrap())
}

#[test]
fn allowed_output_is_canonical() {
    let c = Candidate {
        formulation: "粒劑".into(),
        strength: "３．００％".into(),
        claims: "設施栽培：１２日；露地栽培：６天；ｉｒａｃ：４ａ".into(),
        ..sample()
    };
    assert_eq!(
        json!(evaluate(&c)),
        json!({
            "status":"active", "permit":"DEMO-3","ingredient":"Example-A","strength":"3%",
            "formulation":"GR","expires":"2099-12-31","field_days":"6","facility_days":"12",
            "system":"IRAC","code":"4A"
        })
    );
}

#[test]
fn second_exception_and_fractional_phi() {
    let mut c = Candidate {
        permit: "DEMO-10".into(),
        strength: "10.0%".into(),
        claims: "field 2.5 days;facility 5 days;frac 11".into(),
        ..sample()
    };
    assert!(matches!(evaluate(&c), Decision::Active { .. }));
    c.claims = "field 2 days;facility 5 days;frac 11".into();
    assert_eq!(evaluate(&c), Decision::Blocked);
}

#[test]
fn statute_overrides_active_permit() {
    for (permit, ingredient, strength, form) in [
        ("LIQUID", "Example-A", "40.64%", "SC"),
        ("LOW-SC", "Example-A", "3%", "SC"),
        ("HIGH-GR", "Example-A", "40.64%", "GR"),
        ("BANNED", "Example-B", "3%", "GR"),
    ] {
        let c = Candidate {
            permit: permit.into(),
            ingredient: ingredient.into(),
            strength: strength.into(),
            formulation: form.into(),
            ..sample()
        };
        assert_eq!(evaluate(&c), Decision::Blocked);
    }
}

#[test]
fn even_an_exception_cannot_rescue_a_banned_substance() {
    let path = database();
    Connection::open(&path)
        .unwrap()
        .execute("UPDATE substances SET policy='banned'", [])
        .unwrap();
    let db = Register::read(&path).unwrap();
    assert_eq!(
        db.evaluate(&sample(), "2027-04-01".parse().unwrap()),
        Decision::Blocked
    );
}

#[test]
fn no_rejection_leaks_a_record() {
    for id in [
        "UNKNOWN",
        "EXPIRED",
        "NOT-LISTED",
        "DEMO-3' OR 1=1 --",
        "REVOKED",
    ] {
        let c = Candidate {
            permit: id.into(),
            ..sample()
        };
        let expected = if id == "REVOKED" {
            "revoked"
        } else {
            "blocked"
        };
        assert_eq!(json!(evaluate(&c)), json!({"status":expected}));
    }
}

#[test]
fn expiry_inclusive_then_closed() {
    let db = Register::read(&database()).unwrap();
    let date: Date = "2099-12-31".parse().unwrap();
    assert!(matches!(
        db.evaluate(&sample(), date),
        Decision::Active { .. }
    ));
    assert_eq!(
        db.evaluate(&sample(), "2100-01-01".parse().unwrap()),
        Decision::Blocked
    );
}

#[test]
fn incomplete_registry_fails_closed() {
    let path = database();
    let writer = Connection::open(&path).unwrap();
    let db = Register::read(&path).unwrap();
    for sql in [
        "UPDATE permits SET expires='2040-02-30'",
        "UPDATE permits SET expires=NULL",
        "UPDATE permits SET expires='2099-01-01', facility_phi=NULL",
        "DROP TABLE permits",
    ] {
        writer.execute(sql, []).unwrap();
        assert_eq!(
            db.evaluate(&sample(), "2040-01-01".parse().unwrap()),
            Decision::Blocked
        );
    }
}

#[test]
fn no_cross_product_substitution() {
    let c = Candidate {
        ingredient: "Example-B".into(),
        ..sample()
    };
    assert_eq!(evaluate(&c), Decision::Blocked);
    let c = Candidate {
        permit: "DEMO-10".into(),
        ..sample()
    };
    assert_eq!(evaluate(&c), Decision::Blocked);
}

#[test]
fn ambiguous_strengths_and_form_codes_are_rejected() {
    for strength in [
        "3",
        "-3%",
        "03%",
        "3e0%",
        "3.001%",
        "13%",
        "3% 40.64%",
        "3% SC",
        "3%%",
        "3.%",
        "3.0.0%",
        "4294967296%",
    ] {
        assert_eq!(
            evaluate(&Candidate {
                strength: strength.into(),
                ..sample()
            }),
            Decision::Blocked
        );
    }
    for form in ["SC", "GR SC", "WGR", "GR+EC", "液劑", "粒劑混合物", ""] {
        assert_eq!(
            evaluate(&Candidate {
                formulation: form.into(),
                ..sample()
            }),
            Decision::Blocked
        );
    }
}

#[test]
fn intervals_and_resistance_codes_do_not_bleed() {
    for claims in [
        "露地 12天;設施 6天;IRAC 4A",
        "設施 12日;露地 16日;IRAC 4A",
        "露地 6天;設施 12天;IRAC 14A",
        "露地 6天;設施 12天;IRAC 4AB",
        "露地 6天;設施 12天;FRAC 4A",
        "露地 6天;設施 12天;IRAC 4A%",
        "露地 6天;設施 12天;IRAC 4A;SC 40.64%",
        "露地 6天;露地 6天;設施 12天;IRAC 4A",
        "露地 -6天;設施 12天;IRAC 4A",
        "PHI 12天;IRAC 4A",
    ] {
        assert_eq!(
            evaluate(&Candidate {
                claims: claims.into(),
                ..sample()
            }),
            Decision::Blocked
        );
    }
    assert!(normalize(&"x".repeat(513)).is_none());
    assert!(normalize("露地 6日;溫室 12天;殺蟲劑抗藥性分組 4a").is_some());
}

#[test]
fn fixture_refuses_overwrite_and_missing_input() {
    let path = database();
    assert!(fixture(&path).is_err());
    assert!(Register::read(&path.with_extension("missing")).is_err());
    assert!(!path.with_extension("missing").exists());
}

fn invoke(command: &str, input: &str) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_agri-pesticide-gate"))
        .arg(command)
        .arg(database())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

fn valid() -> serde_json::Value {
    json!({"permit":"DEMO-3","ingredient":"Example-A","strength":"3%","formulation":"GR",
        "claims":"FIELD 6 days; FACILITY 12 days; IRAC 4A"})
}

#[test]
fn cli_never_echoes_unknown_or_extra_fields() {
    assert!(invoke("check", &valid().to_string()).contains("\"active\""));
    let mut c = valid();
    c["text"] = json!("untrusted-sentinel");
    for input in [
        c.to_string(),
        "{".to_owned(),
        "x".repeat(65537),
        valid()
            .to_string()
            .replacen('{', "{\"strength\":\"40%\",", 1),
    ] {
        assert_eq!(invoke("check", &input).trim(), r#"{"status":"blocked"}"#);
    }
}

#[test]
fn mcp_round_trip_without_notification_or_rejected_text() {
    let mut expired = valid();
    expired["permit"] = json!("EXPIRED");
    let call = |id, args| json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"gate_candidate","arguments":args}});
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        call(3, valid()),
        call(4, expired),
        call(5, json!({"text":"untrusted-sentinel"})),
        json!({"jsonrpc":"2.0","id":6,"method":"unexpected"}),
    ];
    let input = requests.map(|r| r.to_string()).join("\n");
    let output = invoke("serve", &input);
    let replies: Vec<serde_json::Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 6);
    for (i, r) in replies.iter().enumerate() {
        assert_eq!(r["id"], i + 1);
    }
    assert_eq!(replies[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[1]["result"]["tools"][0]["name"], "gate_candidate");
    assert!(
        replies[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("active")
    );
    assert_eq!(
        replies[3]["result"]["content"][0]["text"],
        r#"{"status":"blocked"}"#
    );
    assert_eq!(replies[4]["error"]["code"], -32602);
    assert_eq!(replies[5]["error"]["code"], -32601);
    assert!(!output.contains("untrusted-sentinel") && !output.contains("EXPIRED"));
}

#[test]
fn mcp_recovers_after_bad_frames() {
    let input = format!(
        "{{\n{}\n{{\"jsonrpc\":\"2.0\",\"method\":\"ping\",\"id\":\"ok\"}}\n",
        "x".repeat(70000)
    );
    let output = invoke("serve", &input);
    assert_eq!(output.lines().count(), 3);
    assert!(output.contains("-32700") && output.contains("-32600") && output.contains("\"ok\""));
}
