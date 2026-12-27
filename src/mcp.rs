use agri_pesticide_gate::{Candidate, Register};
use jiff::civil::Date;
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};

const TOOL: &str = "gate_candidate";
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

#[derive(Deserialize)]
struct Request {
    jsonrpc: String,
    #[serde(default)]
    id: Option<Value>,
    method: String,
    params: Option<Box<RawValue>>,
}

#[derive(Deserialize)]
struct Call {
    name: String,
    arguments: Candidate,
}

fn tool() -> Value {
    json!({
        "name": TOOL, "description": "Validate a structured proposal against the synthetic register. Only active rows pass.",
        "inputSchema": {
            "type": "object", "additionalProperties": false,
            "required": ["permit","ingredient","strength","formulation","claims"],
            "properties": {
                "permit":{"type":"string"}, "ingredient":{"type":"string"},
                "strength":{"type":"string"}, "formulation":{"type":"string"},
                "claims":{"type":"string","description":"FIELD 6 days; FACILITY 12 days; IRAC 4A"}
            }
        }
    })
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

pub fn invalid_request() -> Value {
    error(Value::Null, -32600, "Invalid request")
}

#[derive(Default)]
pub struct Server {
    initialized: bool,
}

impl Server {
    pub fn handle(&mut self, line: &[u8], db: &Register, date: Date) -> Option<Value> {
        let req: Request = match serde_json::from_slice(line) {
            Ok(request) => request,
            Err(e) if e.is_syntax() || e.is_eof() => {
                return Some(error(Value::Null, -32700, "Parse error"));
            }
            Err(_) => return Some(invalid_request()),
        };
        if req.jsonrpc != "2.0" {
            return Some(invalid_request());
        }
        let id = req.id?;
        if !(id.is_string() || id.is_i64() || id.is_u64()) {
            return Some(invalid_request());
        }
        let params = req.params.as_deref().map_or("{}", RawValue::get);
        let result = match req.method.as_str() {
            "initialize" => {
                let options: Value = serde_json::from_str(params).ok()?;
                let requested = options["protocolVersion"].as_str().unwrap_or("");
                let version = if VERSIONS.contains(&requested) {
                    requested
                } else {
                    VERSIONS[0]
                };
                self.initialized = true;
                json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
                       "serverInfo":{"name":"agri-pesticide-gate","version":env!("CARGO_PKG_VERSION")}})
            }
            "ping" => json!({}),
            _ if !self.initialized => return Some(error(id, -32002, "Initialize first")),
            "tools/list" => json!({"tools":[tool()]}),
            "tools/call" => {
                let Ok(call) = serde_json::from_str::<Call>(params) else {
                    return Some(error(id, -32602, "Invalid arguments"));
                };
                if call.name != TOOL {
                    return Some(error(id, -32602, "Unknown tool"));
                }
                let decision = json!(db.evaluate(&call.arguments, date));
                json!({"content":[{"type":"text","text":decision.to_string()}],"isError":false})
            }
            _ => return Some(error(id, -32601, "Method not found")),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
}
