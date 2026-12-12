//! Minimal sequential MCP stdio server. No resources, prompts or network listener.
use rustcraft_net::agent::{GUIDE, schema};
use serde_json::{Value, json};

#[derive(Default, PartialEq, Eq)]
pub(super) enum Protocol {
    #[default]
    New,
    AwaitingInitialized,
    Ready,
}

pub(super) enum Request {
    Play(Value, Value),
    Reply(Value),
    Notification,
}

fn success(id: Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

pub(super) fn tool_result(id: Value, result: Value) -> Value {
    success(
        id,
        json!({"content":[{"type":"text","text":result.to_string()}],"isError":result.get("error").is_some()}),
    )
}

impl Protocol {
    pub(super) fn request(&mut self, parsed: Result<Value, String>) -> Request {
        use Request::*;
        let request = match parsed {
            Ok(value) => value,
            Err(e) => return Reply(error(Value::Null, -32700, &e)),
        };
        let Some(method) = request["method"].as_str() else {
            return Reply(error(Value::Null, -32600, "Invalid request"));
        };
        if request["jsonrpc"] != "2.0" {
            return Reply(error(Value::Null, -32600, "Invalid request"));
        }
        let Some(id) = request.get("id").cloned() else {
            if method == "notifications/initialized" && *self == Self::AwaitingInitialized {
                *self = Self::Ready;
            }
            return Notification;
        };
        if !(id.is_string() || id.is_i64() || id.is_u64()) {
            return Reply(error(Value::Null, -32600, "Invalid id"));
        }
        let params = &request["params"];
        let response = match method {
            "initialize" if *self != Self::New => {
                return Reply(error(id, -32600, "Already initialized"));
            }
            "initialize" => {
                if !params["protocolVersion"].is_string()
                    || !params["capabilities"].is_object()
                    || !params["clientInfo"]["name"].is_string()
                    || !params["clientInfo"]["version"].is_string()
                {
                    return Reply(error(
                        id,
                        -32602,
                        "Expected protocolVersion, capabilities and clientInfo",
                    ));
                }
                let version = params["protocolVersion"]
                    .as_str()
                    .filter(|v| matches!(*v, "2024-11-05" | "2025-03-26" | "2025-06-18"))
                    .unwrap_or("2025-11-25");
                *self = Self::AwaitingInitialized;
                json!({"protocolVersion":version,"capabilities":{"tools":{}},
                    "serverInfo":{"name":"rustcraft-agent","version":env!("CARGO_PKG_VERSION")},
                    "instructions":GUIDE})
            }
            "ping" => json!({}),
            _ if *self != Self::Ready => {
                return Reply(error(id, -32002, "Complete initialization first"));
            }
            "tools/list" => {
                json!({"tools":[{"name":"play","description":GUIDE,"inputSchema":schema()}]})
            }
            "tools/call" if params["name"] == "play" => {
                return Play(
                    id,
                    params
                        .get("arguments")
                        .cloned()
                        .unwrap_or_else(|| json!({})),
                );
            }
            "tools/call" => return Reply(error(id, -32602, "Unknown tool")),
            _ => return Reply(error(id, -32601, "Unknown method")),
        };
        Reply(success(id, response))
    }
}
