//! Studio 창 ↔ MCP 프로세스 연결 (`studio_*` 도구).
//!
//! MCP 서버는 Claude Code 가 켜는 별도 프로세스라 Studio 창의 상태를 모른다. 그래서 Studio 가 켜질 때
//! 127.0.0.1 의 빈 포트를 열고, 포트 · 비밀 값(token) · pid 를 앱 데이터 폴더의 `studio-link.json` 에 남긴다 (0600).
//! MCP 프로세스는 그 파일을 읽어 접속하고, 한 줄 JSON 요청 `{"token", "cmd", "args"}` 에 한 줄 JSON 응답을 받는다.
//!
//! 요청은 UI 스레드로 넘겨 처리한다 (시뮬레이터 · 프로젝트가 거기 있으므로): 받는 스레드가 채널에 넣고 화면을 깨운다.
//! 자세한 것: `docs/07-mcp.md`.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// 요청 하나에 기다리는 시간 (UI 가 멈춰 있거나 큰 작업일 때).
const REPLY_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Serialize, Deserialize)]
pub struct LinkInfo {
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub version: String,
}

/// 기본 연결 파일 (macOS: ~/Library/Application Support/mono42-studio/studio-link.json).
pub fn link_file() -> Option<PathBuf> {
    eframe::storage_dir("mono42-studio").map(|d| d.join("studio-link.json"))
}

/// UI 스레드가 처리할 요청.
pub struct Req {
    pub cmd: String,
    pub args: Value,
    pub reply: Sender<Value>,
}

/// 열려 있는 동안 연결 파일이 살아 있다. 버리면(drop) 파일을 지운다.
pub struct Link {
    file: PathBuf,
    pub port: u16,
}

/// 맞히기 어려운 값 (표준 라이브러리 RandomState 의 해시 씨앗 + 시각 + pid).
fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut s = String::new();
    for i in 0..4u64 {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u64(i);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        h.write_u32(std::process::id());
        s.push_str(&format!("{:016x}", h.finish()));
    }
    s
}

impl Link {
    /// 연결을 열고 `file` 에 정보를 쓴다. `wake` 는 요청이 왔을 때 부른다 (UI 를 깨움).
    /// 요청은 돌려준 Receiver 로 온다 (UI 스레드가 꺼내 처리하고 `reply` 로 답한다).
    pub fn start(
        file: &Path,
        wake: impl Fn() + Send + Sync + Clone + 'static,
    ) -> std::io::Result<(Self, Receiver<Req>)> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let info =
            LinkInfo { port, token: token(), pid: std::process::id(), version: env!("CARGO_PKG_VERSION").into() };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        write_private(file, &serde_json::to_vec_pretty(&info).map_err(std::io::Error::other)?)?;

        let (tx, rx) = mpsc::channel::<Req>();
        let token = info.token.clone();
        std::thread::Builder::new().name("studio-link".into()).spawn(move || {
            for conn in listener.incoming().flatten() {
                let (tx, token, wake) = (tx.clone(), token.clone(), wake.clone());
                let _ = std::thread::Builder::new().name("studio-link-conn".into()).spawn(move || {
                    let _ = serve_conn(conn, &tx, &token, &wake);
                });
            }
        })?;
        Ok((Self { file: file.to_path_buf(), port }, rx))
    }
}

impl Drop for Link {
    /// 내가 쓴 파일이면 지운다 (다른 Studio 가 덮어썼으면 두고).
    fn drop(&mut self) {
        let mine = std::fs::read(&self.file)
            .ok()
            .and_then(|d| serde_json::from_slice::<LinkInfo>(&d).ok())
            .is_some_and(|i| i.pid == std::process::id() && i.port == self.port);
        if mine {
            let _ = std::fs::remove_file(&self.file);
        }
    }
}

fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
        f.write_all(data)
    }
    #[cfg(not(unix))]
    std::fs::write(path, data)
}

fn serve_conn(conn: TcpStream, tx: &Sender<Req>, token: &str, wake: &impl Fn()) -> std::io::Result<()> {
    let mut out = conn.try_clone()?;
    for line in BufReader::new(conn).lines() {
        let line = line?;
        let resp = match serde_json::from_str::<Value>(&line) {
            Err(e) => json!({ "error": format!("bad request: {e}") }),
            Ok(v) if v.get("token").and_then(Value::as_str) != Some(token) => json!({ "error": "bad token" }),
            Ok(v) => {
                let (reply, wait) = mpsc::channel();
                let req = Req {
                    cmd: v.get("cmd").and_then(Value::as_str).unwrap_or("").to_string(),
                    args: v.get("args").cloned().unwrap_or(Value::Null),
                    reply,
                };
                if tx.send(req).is_err() {
                    return Ok(());
                }
                wake();
                wait.recv_timeout(REPLY_TIMEOUT).unwrap_or_else(|_| json!({ "error": "Studio did not answer" }))
            }
        };
        writeln!(out, "{resp}")?;
        out.flush()?;
    }
    Ok(())
}

/// MCP 프로세스 쪽: 켜진 Studio 에 요청 하나. 응답에 `error` 가 있으면 Err.
pub fn call(file: &Path, cmd: &str, args: Value) -> Result<Value, String> {
    const NOT_RUNNING: &str = "Studio 가 켜져 있지 않다 (mono42-studio 창을 먼저 띄운다)";
    let info: LinkInfo = std::fs::read(file)
        .ok()
        .and_then(|d| serde_json::from_slice(&d).ok())
        .ok_or_else(|| NOT_RUNNING.to_string())?;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], info.port));
    let mut s =
        TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|_| format!("{NOT_RUNNING} (연결 안 됨)"))?;
    s.set_read_timeout(Some(REPLY_TIMEOUT + Duration::from_secs(5))).map_err(|e| e.to_string())?;
    writeln!(s, "{}", json!({ "token": info.token, "cmd": cmd, "args": args })).map_err(|e| e.to_string())?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|e| format!("Studio 응답 없음: {e}"))?;
    let v: Value = serde_json::from_str(&line).map_err(|e| format!("Studio 응답 오류: {e}"))?;
    match v.get("error").and_then(Value::as_str) {
        Some(e) => Err(e.to_string()),
        None => Ok(v),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_token_and_cleanup() {
        let dir = std::env::temp_dir().join(format!("mono42-link-{}", std::process::id()));
        let file = dir.join("studio-link.json");
        let (link, rx) = Link::start(&file, || {}).unwrap();
        // UI 스레드 흉내: 받은 cmd 를 그대로 돌려준다
        let t = std::thread::spawn(move || {
            for _ in 0..2 {
                let r = rx.recv().unwrap();
                let _ = r.reply.send(json!({ "echo": r.cmd, "args": r.args }));
            }
        });
        let v = call(&file, "status", json!({ "x": 1 })).unwrap();
        assert_eq!(v["echo"], "status");
        assert_eq!(v["args"]["x"], 1);
        assert_eq!(call(&file, "screen", Value::Null).unwrap()["echo"], "screen");
        t.join().unwrap();

        // 토큰이 틀리면 거부
        let mut info: LinkInfo = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        info.token = "nope".into();
        let bad = dir.join("bad.json");
        std::fs::write(&bad, serde_json::to_vec(&info).unwrap()).unwrap();
        assert_eq!(call(&bad, "status", Value::Null).unwrap_err(), "bad token");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
        drop(link);
        assert!(!file.exists(), "내 파일은 닫을 때 지운다");
        assert!(call(&file, "status", Value::Null).unwrap_err().contains("켜져 있지 않다"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
