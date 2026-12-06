//! MONO42 Studio MCP 서버의 프로토콜 부분: JSON-RPC 2.0, stdio 줄 단위 (Model Context Protocol).
//!
//! 도구 구현은 앱(`crates/app/src/mcp_tools.rs`)이 [`Handler`] 로 준다. 이 크레이트는 주고받기만 한다.
//! 규칙: stdout 에는 JSON-RPC 메시지만 쓴다 (기록은 stderr). 설계 · 도구 목록: `docs/07-mcp.md`.

use std::io::{BufRead, Write};

use serde_json::{json, Value};

/// 지원하는 프로토콜 판 (최신이 앞). 클라이언트가 이 중 하나를 말하면 그대로, 아니면 첫 번째.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    /// JSON Schema (`{"type":"object", ...}`).
    pub input_schema: Value,
}

pub enum Content {
    Text(String),
    /// PNG 바이트. 클라이언트(Claude)가 그림으로 본다.
    Png(Vec<u8>),
}

#[derive(Default)]
pub struct ToolResult {
    pub content: Vec<Content>,
    /// 도구는 돌았지만 결과가 실패 (게임 오류 · 잘못된 인자). Claude 가 읽고 고치게 내용과 함께 준다.
    pub is_error: bool,
}

impl ToolResult {
    pub fn text(s: impl Into<String>) -> Self {
        Self { content: vec![Content::Text(s.into())], is_error: false }
    }
    pub fn error(s: impl Into<String>) -> Self {
        Self { content: vec![Content::Text(s.into())], is_error: true }
    }
}

pub trait Handler {
    fn tools(&self) -> Vec<ToolDef>;
    fn call(&mut self, name: &str, args: &Value) -> ToolResult;
}

pub struct Server<H: Handler> {
    pub handler: H,
    pub name: &'static str,
    pub version: &'static str,
    /// initialize 응답의 instructions (클라이언트가 모델에게 보여 줌).
    pub instructions: String,
}

impl<H: Handler> Server<H> {
    /// 한 줄(JSON-RPC 메시지)을 처리한다. 응답이 있으면 한 줄 JSON. 알림(id 없음)에는 응답하지 않는다.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        let msg: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => return Some(error_resp(Value::Null, -32700, &format!("parse error: {e}"))),
        };
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let id = match id {
            Some(id) if !id.is_null() => id,
            // 알림 (notifications/initialized 등) 또는 응답: 답하지 않는다
            _ => return None,
        };
        let result = match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let ver = PROTOCOL_VERSIONS.iter().find(|v| **v == asked).unwrap_or(&PROTOCOL_VERSIONS[0]);
                json!({
                    "protocolVersion": ver,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": self.name, "version": self.version },
                    "instructions": self.instructions,
                })
            }
            "ping" => json!({}),
            "tools/list" => {
                let tools: Vec<Value> = self
                    .handler
                    .tools()
                    .into_iter()
                    .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.input_schema }))
                    .collect();
                json!({ "tools": tools })
            }
            "tools/call" => {
                let Some(name) = params.get("name").and_then(Value::as_str) else {
                    return Some(error_resp(id, -32602, "tools/call: missing name"));
                };
                if !self.handler.tools().iter().any(|t| t.name == name) {
                    return Some(error_resp(id, -32602, &format!("unknown tool {name}")));
                }
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let r = self.handler.call(name, &args);
                let content: Vec<Value> = r
                    .content
                    .into_iter()
                    .map(|c| match c {
                        Content::Text(t) => json!({ "type": "text", "text": t }),
                        Content::Png(p) => json!({ "type": "image", "data": base64(&p), "mimeType": "image/png" }),
                    })
                    .collect();
                json!({ "content": content, "isError": r.is_error })
            }
            _ => return Some(error_resp(id, -32601, &format!("method not found: {method}"))),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }).to_string())
    }

    /// stdin 이 닫힐 때까지 줄마다 처리한다.
    pub fn serve(mut self, input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if let Some(resp) = self.handle_line(&line) {
                writeln!(output, "{resp}")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

fn error_resp(id: Value, code: i32, msg: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }).to_string()
}

/// 표준 base64 (패딩 있음).
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

/// 표준 base64 풀기 (패딩 있어도 없어도). 잘못된 글자면 None.
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let s = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for c in s.chunks(4) {
        let mut n = 0u32;
        for (i, b) in c.iter().enumerate() {
            n |= val(*b)? << (18 - 6 * i);
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        match c.len() {
            4 => out.extend_from_slice(&bytes),
            3 => out.extend_from_slice(&bytes[..2]),
            2 => out.push(bytes[0]),
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;
    impl Handler for Echo {
        fn tools(&self) -> Vec<ToolDef> {
            vec![ToolDef {
                name: "echo",
                description: "echo",
                input_schema: json!({ "type": "object", "properties": { "s": { "type": "string" } } }),
            }]
        }
        fn call(&mut self, _: &str, args: &Value) -> ToolResult {
            let mut r = ToolResult::text(args["s"].as_str().unwrap_or("").to_string());
            r.content.push(Content::Png(vec![1, 2, 3, 4]));
            r
        }
    }

    fn server() -> Server<Echo> {
        Server { handler: Echo, name: "t", version: "0", instructions: "hi".into() }
    }

    fn call(s: &mut Server<Echo>, msg: Value) -> Value {
        serde_json::from_str(&s.handle_line(&msg.to_string()).unwrap()).unwrap()
    }

    #[test]
    fn base64_matches_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        for d in [&b""[..], b"f", b"fo", b"foo", b"foob", b"\x00\xff\x10"] {
            assert_eq!(base64_decode(&base64(d)).unwrap(), d);
        }
        assert!(base64_decode("a$==").is_none());
    }

    #[test]
    fn handshake_list_call() {
        let mut s = server();
        let r = call(
            &mut s,
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}),
        );
        assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(r["result"]["serverInfo"]["name"], "t");
        let r = call(&mut s, json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999"}}));
        assert_eq!(r["result"]["protocolVersion"], PROTOCOL_VERSIONS[0]);
        // 알림에는 응답 없음
        assert!(s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        let r = call(&mut s, json!({"jsonrpc":"2.0","id":"a","method":"tools/list"}));
        assert_eq!(r["id"], "a");
        assert_eq!(r["result"]["tools"][0]["name"], "echo");
        assert!(r["result"]["tools"][0]["inputSchema"].is_object());
        let r = call(
            &mut s,
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"s":"안녕"}}}),
        );
        assert_eq!(r["result"]["content"][0]["text"], "안녕");
        assert_eq!(r["result"]["content"][1]["type"], "image");
        assert_eq!(r["result"]["content"][1]["data"], "AQIDBA==");
        assert_eq!(r["result"]["isError"], false);
    }

    #[test]
    fn errors() {
        let mut s = server();
        assert_eq!(call(&mut s, json!({"jsonrpc":"2.0","id":3,"method":"nope"}))["error"]["code"], -32601);
        let r = call(&mut s, json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"x"}}));
        assert_eq!(r["error"]["code"], -32602);
        let r: Value = serde_json::from_str(&s.handle_line("{bad").unwrap()).unwrap();
        assert_eq!(r["error"]["code"], -32700);
        assert_eq!(call(&mut s, json!({"jsonrpc":"2.0","id":5,"method":"ping"}))["result"], json!({}));
    }
}
