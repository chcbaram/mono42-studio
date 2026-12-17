//! MCP 도구 구현 (`mono42-studio mcp`, stdio). 프로토콜은 `mono42-mcp` 크레이트.
//!
//! Claude Code 가 프로젝트 폴더의 `.mcp.json` 으로 이 서버를 켠다. 도구는 창 없이 런타임을 돌린다 —
//! Studio 창이 꺼져 있어도 된다. 파일을 고치는 일은 Claude Code 의 파일 도구가 하고, Studio 창은 파일 감시로 따라온다.
//! 자세한 것: `docs/07-mcp.md`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use mono42_mcp::{Content, Handler, Server, ToolDef, ToolResult};
use serde_json::{json, Value};

use crate::cli::{self, RunReport};
use crate::project::{self, Project};
use crate::shell::{self, Buttons};

/// 한 번에 돌릴 수 있는 프레임 · 화면 수 상한 (구독 사용량 · 응답 크기를 생각해서).
const MAX_FRAMES: u32 = 30 * 120;
const MAX_SHOTS: usize = 4;
const MAX_RUNS: u32 = 32;
/// 기록은 끝에서 이만큼만 돌려준다.
const MAX_LOG: usize = 80;

const INSTRUCTIONS: &str = "MONO42 휴대용 게임기(400x300 1비트 화면, 버튼 8개)용 Lua 게임 도구. \
프로젝트 폴더의 CLAUDE.md 를 먼저 읽는다. 코드를 고친 뒤 sim_run 으로 돌려 화면과 오류를 확인하고, \
큰 변경 뒤에는 sim_explore 로 무작위 입력 시험을 한다. API 는 api_reference. \
studio_* 도구는 사람이 보고 있는 Studio 창의 시뮬레이터를 보고 조작한다 (Studio 가 켜져 있어야 함).";

pub fn serve() -> std::io::Result<()> {
    let server = Server {
        handler: Tools,
        name: "mono42-studio",
        version: env!("CARGO_PKG_VERSION"),
        instructions: INSTRUCTIONS.into(),
    };
    let stdin = std::io::stdin();
    server.serve(stdin.lock(), std::io::stdout())
}

pub struct Tools;

fn project_prop() -> Value {
    json!({ "type": "string", "description": "프로젝트 폴더 (cart.json 이 있는 곳). 생략하면 지금 폴더." })
}

impl Handler for Tools {
    fn tools(&self) -> Vec<ToolDef> {
        vec![
            ToolDef {
                name: "sim_run",
                description: "게임을 창 없이 돌린다. 버튼 입력을 주고, 게임 기록(log/print) · 오류(파일:줄) · 메모리 · 프레임당 명령 수와 \
                    화면 그림(PNG)을 돌려준다. 같은 입력이면 늘 같은 결과. 코드를 고친 뒤 확인할 때 쓴다.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "project": project_prop(),
                        "frames": { "type": "integer", "description": "돌릴 프레임 수 (27 fps, 기본 120, 최대 3600)" },
                        "press": { "type": "string", "description": "버튼 입력. '프레임:버튼' 또는 '시작-끝:버튼'(끝 포함), 쉼표로 여럿, '+' 로 동시에. 프레임은 0부터. 예: '0-40:right,60:a,90-100:left+b'. 버튼: up down left right a b start select. 터치는 '@XxY' (화면 픽셀): '30-32:@120x80'. 기울기는 '^XxY' (g, -1 ~ 1, x + 오른쪽 · y + 아래가 내려감): '40-90:^0.5x0'. 진동이 났으면 '-- vibrate: N frames'" },
                        "shots": { "type": "array", "items": { "type": "integer" }, "description": "화면을 찍을 프레임 번호들 (최대 4). 생략하면 마지막 프레임만" },
                        "scale": { "type": "integer", "description": "그림 배율 1~3 (기본 2)" },
                        "profile": { "type": "string", "description": "느린 곳 찾기: 이 프레임 구간 ('all', 'N', '시작-끝') 의 Lua 명령 수를 함수 · 줄마다 세어 무거운 순으로 (명령마다 세서 몇 배 느리다). 예: '90-130'" }
                    }
                }),
            },
            ToolDef {
                name: "sim_explore",
                description: "무작위 버튼 입력으로 여러 번 오래 돌려 런타임 오류 · 메모리 · 성능 문제를 찾는다. 오류가 나면 그대로 재현하는 \
                    press 문자열과 그때 화면을 준다 (sim_run 에 넣어 다시 확인). 게임에 나온 기록 줄 종류도 보여 준다 (어디까지 갔는지).",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "project": project_prop(),
                        "runs": { "type": "integer", "description": "몇 번 (기본 8, 최대 32)" },
                        "frames": { "type": "integer", "description": "한 번에 몇 프레임 (기본 900 = 약 33초, 최대 3600)" },
                        "seed": { "type": "integer", "description": "난수 씨앗 (기본 1). 같은 씨앗이면 같은 입력" }
                    }
                }),
            },
            ToolDef {
                name: "studio_status",
                description: "켜져 있는 Studio 창의 상태: 연 프로젝트 · 편집기 파일(저장 안 함 여부) · 시뮬레이터(돌고 있음/멈춤/오류, 프레임, 메모리).",
                input_schema: json!({ "type": "object", "properties": {} }),
            },
            ToolDef {
                name: "studio_screen",
                description: "사람이 지금 Studio 창에서 보고 있는 시뮬레이터 화면 그림. 사람이 '이 화면 이상해' 라고 할 때 같은 화면을 본다.",
                input_schema: json!({ "type": "object", "properties": { "scale": { "type": "integer", "description": "그림 배율 1~3 (기본 2)" } } }),
            },
            ToolDef {
                name: "studio_press",
                description: "Studio 창의 게임을 지금 상태에서 이어서 버튼을 누르며 frames 프레임 바로 돌린다 (실시간 아님). 새 기록 줄 · 오류 · 그 뒤 화면을 준다. \
                    사람이 하던 곳에서 이어서 확인할 때. press 형식은 sim_run 과 같고 프레임 번호는 지금부터 0.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "press": { "type": "string", "description": "예: '0-20:right,30:a,40:@120x80' (@ = 터치)" },
                        "frames": { "type": "integer", "description": "몇 프레임 (기본 30, 최대 900)" },
                        "scale": { "type": "integer", "description": "그림 배율 1~3 (기본 2)" }
                    }
                }),
            },
            ToolDef {
                name: "studio_console",
                description: "Studio 창 콘솔의 마지막 기록 줄 (게임 log/print, 오류, 파일 바뀜 알림).",
                input_schema: json!({ "type": "object", "properties": { "lines": { "type": "integer", "description": "몇 줄 (기본 50, 최대 500)" } } }),
            },
            ToolDef {
                name: "studio_open",
                description: "Studio 창에서 프로젝트를 연다 (사람이 같은 프로젝트를 보게). 생략하면 지금 폴더.",
                input_schema: json!({ "type": "object", "properties": { "project": project_prop() } }),
            },
            ToolDef {
                name: "studio_reload",
                description: "Studio 창의 게임을 처음부터 다시 실행한다 (파일은 저장하면 자동으로 다시 실행되므로 보통은 필요 없음).",
                input_schema: json!({ "type": "object", "properties": {} }),
            },
            ToolDef {
                name: "api_reference",
                description: "MONO42 Lua API 전체 (그리기 · 글자 · 글꼴 · 스프라이트 · 버튼 · require), 색 · 한도 · 글 요령.",
                input_schema: json!({ "type": "object", "properties": {} }),
            },
            ToolDef {
                name: "template_list",
                description: "새 프로젝트에 쓸 수 있는 틀(템플릿) 목록: 내장(collect 모으기 · rpg RPG 킷 · blank 빈 틀)과 사용자가 저장한 틀.",
                input_schema: json!({ "type": "object", "properties": {} }),
            },
            ToolDef {
                name: "project_new",
                description: "틀에서 새 프로젝트 폴더를 만든다 (cart.json · design.md · CLAUDE.md · .mcp.json · Lua 파일). 폴더는 없거나 비어 있어야 한다.",
                input_schema: json!({
                    "type": "object",
                    "properties": {
                        "dir": { "type": "string", "description": "만들 폴더 경로" },
                        "template": { "type": "string", "description": "틀 이름 (template_list, 기본 collect)" },
                        "title": { "type": "string", "description": "게임 제목 (한글 가능)" }
                    },
                    "required": ["dir", "title"]
                }),
            },
        ]
    }

    fn call(&mut self, name: &str, args: &Value) -> ToolResult {
        let r = match name {
            "sim_run" => sim_run(args),
            "sim_explore" => sim_explore(args),
            "api_reference" => Ok(ToolResult::text(project::api_reference())),
            "studio_status" => studio("status", json!({})).map(|v| ToolResult::text(pretty(&v))),
            "studio_screen" => studio("screen", args.clone()).and_then(|v| {
                let mut r = ToolResult::text(format!("Studio 화면 @ frame {}", v["frame"]));
                r.content.push(png_of(&v)?);
                Ok(r)
            }),
            "studio_press" => studio("press", args.clone()).and_then(|v| studio_press_result(&v)),
            "studio_console" => studio("console", args.clone()).map(|v| {
                let lines: Vec<&str> =
                    v["lines"].as_array().map_or(Vec::new(), |a| a.iter().filter_map(Value::as_str).collect());
                ToolResult::text(if lines.is_empty() { "(빈 콘솔)".to_string() } else { lines.join("\n") })
            }),
            "studio_open" => {
                let dir = absolute(Path::new(args.get("project").and_then(Value::as_str).unwrap_or(".")));
                studio("open", json!({ "dir": dir })).map(|v| ToolResult::text(pretty(&v)))
            }
            "studio_reload" => studio("reload", json!({})).map(|v| ToolResult::text(pretty(&v))),
            "template_list" => Ok(template_list()),
            "project_new" => project_new(args),
            _ => Err(format!("unknown tool {name}")),
        };
        r.unwrap_or_else(ToolResult::error)
    }
}

/// 켜진 Studio 창에 요청 (link.rs).
fn studio(cmd: &str, args: Value) -> Result<Value, String> {
    let file = crate::link::link_file().ok_or("no app data folder")?;
    crate::link::call(&file, cmd, args)
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

fn png_of(v: &Value) -> Result<Content, String> {
    let b = v["png"].as_str().and_then(mono42_mcp::base64_decode).ok_or("Studio 가 화면을 주지 않음")?;
    Ok(Content::Png(b))
}

fn studio_press_result(v: &Value) -> Result<ToolResult, String> {
    let mut s = String::new();
    if let Some(a) = v["log"].as_array() {
        for l in a.iter().filter_map(Value::as_str) {
            s.push_str(l);
            s.push('\n');
        }
    }
    s.push_str(&format!("-- {} 프레임 돌림, 지금 frame {}\n", v["ran"], v["frame"]));
    let err = v["error"].as_str();
    if let Some(e) = err {
        s.push_str(&format!("-- ERROR\n{e}\n"));
    }
    let mut r = ToolResult::text(s);
    r.content.push(png_of(v)?);
    r.is_error = err.is_some();
    Ok(r)
}

fn open(args: &Value) -> Result<Project, String> {
    let dir = args.get("project").and_then(Value::as_str).unwrap_or(".");
    let dir = absolute(Path::new(dir));
    Project::open(&dir).map_err(|e| format!("프로젝트를 열 수 없음 (cart.json 이 있는 폴더를 project 로): {e}"))
}

fn absolute(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf())
    }
}

fn uint(args: &Value, key: &str, default: u32, max: u32) -> Result<u32, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_u64().map(|n| (n as u32).min(max)).ok_or_else(|| format!("{key}: 0 이상 정수")),
    }
}

/// 기록 (끝 MAX_LOG 줄) + 통계 + 예산 경고 + 오류.
fn report_text(r: &RunReport) -> String {
    let mut s = String::new();
    let skip = r.log.len().saturating_sub(MAX_LOG);
    if skip > 0 {
        s.push_str(&format!("(기록 앞 {skip} 줄 생략)\n"));
    }
    for l in &r.log[skip..] {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str(&r.stats_line());
    s.push('\n');
    for l in r.extra_lines() {
        s.push_str(&l);
        s.push('\n');
    }
    for n in r.budget_notes() {
        s.push_str(&format!("-- {n}\n"));
    }
    if let Some(e) = &r.error {
        s.push_str(&format!("-- ERROR (frame {})\n{e}\n", r.frames));
    }
    s
}

fn sim_run(args: &Value) -> Result<ToolResult, String> {
    let p = open(args)?;
    let frames = uint(args, "frames", 120, MAX_FRAMES)?.max(1);
    let scale = uint(args, "scale", 2, 3)?.max(1) as usize;
    let press = cli::parse_press(args.get("press").and_then(Value::as_str).unwrap_or(""))?;
    let shots: Vec<u32> = match args.get("shots").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_u64).map(|n| n as u32).take(MAX_SHOTS).collect(),
        None => Vec::new(),
    };
    let profile = args.get("profile").and_then(Value::as_str).map(|s| cli::parse_profile(s, frames)).transpose()?;
    let r = cli::run_project(&p, frames, &press, &shots, shots.is_empty(), profile);
    let mut text = report_text(&r);
    for l in r.profile_lines(20, 12) {
        text.push_str(&l);
        text.push('\n');
    }
    let mut out = ToolResult::text(text);
    for (f, fb) in &r.shots {
        out.content.push(Content::Text(format!("screen @ frame {f}")));
        out.content.push(Content::Png(cli::encode_png(fb, scale)));
    }
    out.is_error = r.error.is_some();
    Ok(out)
}

fn run_project(p: &Project, frames: u32, press: &cli::Press, shots: &[u32]) -> RunReport {
    cli::run_project(p, frames, press, shots, shots.is_empty(), None)
}

/// 결정적 난수 (xorshift32).
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
}

/// 사람이 할 법한 무작위 입력: 방향 하나를 잠깐 누르기가 가장 많고, A · B · START, 방향 + A, 가만히.
fn random_press(rng: &mut Rng, frames: u32) -> Vec<(u32, u32, Buttons)> {
    use shell::Btn::*;
    const DIRS: [shell::Btn; 4] = [Up, Down, Left, Right];
    let mut out = Vec::new();
    let mut f = 0;
    while f < frames {
        let len = 3 + rng.next() % 30;
        let mut m = Buttons::default();
        match rng.next() % 12 {
            0..=5 => m.set(DIRS[(rng.next() % 4) as usize], true),
            6 => {
                m.set(DIRS[(rng.next() % 4) as usize], true);
                m.set(A, true);
            }
            7 | 8 => m.set(A, true),
            9 => m.set(B, true),
            10 => m.set(Start, true),
            _ => {}
        }
        // 누르기만 하는 버튼(A · B · START)은 짧게 — 한 번 누르기가 btnp 로 잡히게
        let len = if m.get(Up) || m.get(Down) || m.get(Left) || m.get(Right) { len } else { len.min(4) };
        if m != Buttons::default() {
            out.push((f, (f + len - 1).min(frames - 1), m));
        }
        // 버튼 사이에 뗀 프레임 (같은 버튼을 다시 눌러도 btnp 가 되게)
        f += len + 1 + rng.next() % 4;
    }
    out
}

/// press 목록 → `sim_run` 의 press 문자열 (프레임 `upto` 까지).
fn press_spec(press: &[(u32, u32, Buttons)], upto: u32) -> String {
    press
        .iter()
        .filter(|(a, _, _)| *a <= upto)
        .map(|(a, b, m)| {
            let names: Vec<&str> =
                shell::BTN_ALL.iter().zip(shell::BTN_NAMES).filter(|(k, _)| m.get(**k)).map(|(_, n)| n).collect();
            let b = (*b).min(upto);
            if a == &b {
                format!("{a}:{}", names.join("+"))
            } else {
                format!("{a}-{b}:{}", names.join("+"))
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn sim_explore(args: &Value) -> Result<ToolResult, String> {
    let p = open(args)?;
    let runs = uint(args, "runs", 8, MAX_RUNS)?.max(1);
    let frames = uint(args, "frames", 900, MAX_FRAMES)?.max(1);
    let seed = uint(args, "seed", 1, u32::MAX)?;
    let mut rng = Rng(seed.wrapping_mul(2_654_435_761) | 1);
    let mut lines: BTreeSet<String> = BTreeSet::new();
    let (mut heap, mut ops, mut play) = (0usize, 0u32, 0usize);
    let mut limit = 0;
    for run in 0..runs {
        let press = random_press(&mut rng, frames);
        let r = run_project(&p, frames, &cli::Press { keys: press.clone(), ..Default::default() }, &[]);
        heap = heap.max(r.heap_peak);
        play = play.max(r.heap_play_max);
        ops = ops.max(r.ops_max);
        limit = r.heap_limit;
        lines.extend(r.log.iter().filter(|l| !l.starts_with("ERROR ") && !l.starts_with("── ")).cloned());
        if let Some(e) = &r.error {
            let at = r.frames.saturating_sub(1);
            let mut out = ToolResult::error(format!(
                "run {}/{runs} 에서 오류 (frame {at})\n{e}\n\n재현: sim_run {{ \"frames\": {}, \"press\": \"{}\" }}\n",
                run + 1,
                at + 1,
                press_spec(&press, at)
            ));
            if let Some((_, fb)) = r.shots.last() {
                out.content.push(Content::Text(format!("screen @ frame {at}")));
                out.content.push(Content::Png(cli::encode_png(fb, 2)));
            }
            return Ok(out);
        }
    }
    let mut s = format!(
        "{runs} 번 × {frames} 프레임 (씨앗 {seed}): 오류 없음\nlua heap peak {:.1} KB / {} KB, ops/frame max {ops}\n",
        heap as f32 / 1024.0,
        limit / 1024
    );
    let fake = RunReport {
        log: Vec::new(),
        error: None,
        fps: crate::project::default_fps(),
        frames: 0,
        heap_peak: heap,
        heap_limit: limit,
        heap_play_max: play,
        ops_avg: 0,
        ops_max: ops,
        shots: Vec::new(),
        audio: Vec::new(),
        vibe_frames: 0,
        dev: None,
        trace: Vec::new(),
        profile: None,
    };
    for n in fake.budget_notes() {
        s.push_str(&format!("-- {n}\n"));
    }
    s.push_str(&format!("\n나온 기록 줄 {} 가지 (어디까지 갔는지 보기):\n", lines.len()));
    for l in lines.iter().take(MAX_LOG) {
        s.push_str(l);
        s.push('\n');
    }
    Ok(ToolResult::text(s))
}

fn template_list() -> ToolResult {
    let mut s = String::new();
    for t in project::all_templates() {
        let kind = if t.dir.is_some() { "내 틀" } else { "내장" };
        let files: Vec<&str> = t.files.iter().map(|(p, _)| p.as_str()).collect();
        s.push_str(&format!(
            "- {} ({}, {kind}): {}\n  파일: {}\n",
            t.info.name,
            t.info.title,
            t.info.description,
            files.join(" ")
        ));
    }
    ToolResult::text(s)
}

fn project_new(args: &Value) -> Result<ToolResult, String> {
    let dir = args.get("dir").and_then(Value::as_str).ok_or("dir 이 필요")?;
    let title = args.get("title").and_then(Value::as_str).ok_or("title 이 필요")?;
    let name = args.get("template").and_then(Value::as_str).unwrap_or("collect");
    let templates = project::all_templates();
    let t = templates.iter().find(|t| t.info.name == name).ok_or_else(|| format!("틀 {name} 없음 (template_list)"))?;
    let dir = absolute(Path::new(dir));
    let p = Project::create(&dir, t, title)?;
    Ok(ToolResult::text(format!(
        "만듦: {} (틀 {})\n파일: {}\n다음: 그 폴더의 CLAUDE.md · design.md 를 읽는다. Studio 에서 File > Open project 로 열면 파일 감시로 바로 반영된다.",
        dir.display(),
        t.info.name,
        p.list().join(" ")
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_project(name: &str, main: Option<&str>) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mono42-mcp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let t = project::builtin_templates().into_iter().find(|t| t.info.name == "collect").unwrap();
        let mut p = Project::create(&d, &t, "시험").unwrap();
        if let Some(m) = main {
            p.write("main.lua", m.as_bytes()).unwrap();
        }
        d
    }

    #[test]
    fn run_returns_text_and_images() {
        let d = tmp_project("run", None);
        let r = Tools.call(
            "sim_run",
            &json!({ "project": d, "frames": 60, "press": "5:a,15:a,20-50:right", "shots": [10, 59] }),
        );
        assert!(!r.is_error);
        let pngs = r.content.iter().filter(|c| matches!(c, Content::Png(p) if p.starts_with(b"\x89PNG"))).count();
        assert_eq!(pngs, 2);
        let Content::Text(t) = &r.content[0] else { panic!() };
        assert!(t.contains("-- 60 frames"), "{t}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn explore_finds_error_and_repro_works() {
        // A 를 세 번 누르면 터지는 게임
        let d = tmp_project(
            "explore",
            Some("n = 0 function update() if btnp('a') then n = n + 1 log('a %d', n) end if n >= 3 then error('boom') end end"),
        );
        let r = Tools.call("sim_explore", &json!({ "project": d, "runs": 4, "frames": 600 }));
        assert!(r.is_error);
        let Content::Text(t) = &r.content[0] else { panic!() };
        assert!(t.contains("boom"), "{t}");
        // 재현 문자열을 sim_run 에 넣으면 같은 오류
        let spec = t.split("\"press\": \"").nth(1).unwrap().split('"').next().unwrap();
        let frames: u32 = t.split("\"frames\": ").nth(1).unwrap().split(',').next().unwrap().parse().unwrap();
        let again = Tools.call("sim_run", &json!({ "project": d, "frames": frames, "press": spec }));
        assert!(again.is_error);
        let Content::Text(t2) = &again.content[0] else { panic!() };
        assert!(t2.contains("boom"), "{t2}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn explore_clean_game_lists_log_lines() {
        let d = tmp_project("clean", None);
        let r = Tools.call("sim_explore", &json!({ "project": d, "runs": 2, "frames": 300 }));
        let Content::Text(t) = &r.content[0] else { panic!() };
        assert!(!r.is_error, "{t}");
        assert!(t.contains("오류 없음"), "{t}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_args_are_tool_errors() {
        assert!(Tools.call("sim_run", &json!({ "project": "/no/such/dir" })).is_error);
        let d = tmp_project("bad", None);
        assert!(Tools.call("sim_run", &json!({ "project": d, "press": "1:jump" })).is_error);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn api_reference_and_templates() {
        let Content::Text(t) = &Tools.call("api_reference", &json!({})).content[0] else { panic!() };
        assert!(t.contains("`spr(") && t.contains("`require("));
        let Content::Text(t) = &Tools.call("template_list", &json!({})).content[0] else { panic!() };
        assert!(t.contains("collect") && t.contains("blank"));
    }
}
