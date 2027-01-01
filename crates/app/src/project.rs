//! 게임 프로젝트 = 폴더 하나 (`cart.json` · `design.md` · `CLAUDE.md` · `*.lua`) 와 틀(템플릿).
//!
//! - 틀: 프로젝트를 만들 때 복사하는 파일 묶음. 내장 틀(`assets/templates/`)과 사용자 틀(앱 데이터 폴더 `templates/`).
//!   사용자 틀은 지금 프로젝트를 "틀로 저장" 해서 만든다 — 같은 흐름에 캐릭터 · 스토리만 바꿔 다시 쓰기.
//! - 폴더 없는 프로젝트(처음 열 때의 예시)는 파일을 메모리에 둔다.
//!
//! 자세한 것: `docs/06-projects.md`.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

pub const CART: &str = "cart.json";
pub const CLAUDE_MD: &str = "CLAUDE.md";
pub const DESIGN_MD: &str = "design.md";
/// Claude Code 프로젝트 MCP 설정 (이 폴더에서 Claude Code 를 켜면 MONO42 도구가 붙는다).
pub const MCP_JSON: &str = ".mcp.json";
const TEMPLATE_JSON: &str = "template.json";
/// 폴더를 훑을 때 넘지 않는 깊이 · 파일 수 (실수로 큰 폴더를 열어도 멈추지 않게).
const WALK_DEPTH: usize = 4;
const WALK_MAX: usize = 500;

/// `cart.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cart {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_api")]
    pub api: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_entry")]
    pub entry: String,
    /// 만들 때 쓴 틀 이름 (`collect` · `blank` · 사용자 틀).
    #[serde(default)]
    pub template: String,
    /// 기기 런처 표지 (카트 폴더 안 PBM P4 200×150, `tools/png2cover.py`, docs/13-cover.md). 없으면 기기가 게임 화면을 찍어 만든다.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cover: String,
    /// 기본 펌웨어에 내장할 게임인가 (없으면 false = 원하는 사람만 받아서 올림). 펌웨어 빌드가 `tools/builtin-games.py` 로 읽는다.
    #[serde(default)]
    pub builtin: bool,
}

fn default_version() -> String {
    "0.1.0".into()
}
fn default_api() -> u32 {
    1
}
/// 기기 LCD 갱신 (26.7 Hz) 에 맞춘 값 (docs/04-device.md).
pub fn default_fps() -> u32 {
    27
}
fn default_entry() -> String {
    "main.lua".into()
}

/// 새 프로젝트의 제작자 (`cart.json` 의 `author` 가 비어 있으면). 고치려면 cart.json 을 직접.
pub const DEFAULT_AUTHOR: &str = "BARAM";

/// 표지 크기 (기기 런처, docs/13-cover.md).
pub const COVER_W: usize = 200;
pub const COVER_H: usize = 150;

/// PBM P4 머리를 읽어 (폭, 높이). 데이터가 모자라면 `None`. 머리의 빈칸 · 줄바꿈 · `#` 주석은 PBM 규칙대로 건너뛴다.
pub fn pbm_size(d: &[u8]) -> Option<(usize, usize)> {
    if !d.starts_with(b"P4") {
        return None;
    }
    let mut i = 2;
    let mut num = || -> Option<usize> {
        loop {
            match d.get(i)? {
                b'#' => {
                    while *d.get(i)? != b'\n' {
                        i += 1;
                    }
                }
                c if c.is_ascii_whitespace() => i += 1,
                _ => break,
            }
        }
        let s = i;
        while d.get(i)?.is_ascii_digit() {
            i += 1;
        }
        std::str::from_utf8(&d[s..i]).ok()?.parse().ok()
    };
    let (w, h) = (num()?, num()?);
    // 숫자 뒤 빈칸 한 개 다음이 데이터
    (d.len() >= i + 1 + w.div_ceil(8) * h).then_some((w, h))
}

/// `template.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TemplateInfo {
    pub name: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug)]
pub struct Template {
    pub info: TemplateInfo,
    /// 사용자 틀이면 그 폴더.
    pub dir: Option<PathBuf>,
    /// (상대 경로, 내용). `template.json` 은 빼고.
    pub files: Vec<(String, Vec<u8>)>,
}

macro_rules! builtin {
    ($name:literal, [$($file:literal),*]) => {
        (
            include_str!(concat!("../assets/templates/", $name, "/template.json")),
            &[$(($file, include_bytes!(concat!("../assets/templates/", $name, "/", $file)) as &[u8])),*]
                as &[(&str, &[u8])],
        )
    };
}

/// (template.json, [(파일, 내용)]).
type Builtin = (&'static str, &'static [(&'static str, &'static [u8])]);

const BUILTIN: &[Builtin] = &[
    builtin!("collect", ["cart.json", "main.lua", "story.lua", "design.md"]),
    builtin!("rpg", ["cart.json", "main.lua", "rpg.lua", "story.lua", "art.lua", "design.md"]),
    builtin!("blank", ["cart.json", "main.lua", "design.md"]),
];

const CLAUDE_TEMPLATE: &str = include_str!("../assets/project/CLAUDE.md");

/// 예제 (File > Examples): 저장소 `games/` 의 게임을 파일 그대로 넣어 둔 것. 메모리 프로젝트로 바로 연다.
macro_rules! example {
    ($name:literal, $desc:literal, [$($file:literal),*]) => {
        (
            $name,
            $desc,
            &[$(($file, include_bytes!(concat!("../../../games/", $name, "/", $file)) as &[u8])),*]
                as &[(&str, &[u8])],
        )
    };
}

/// (이름, 설명, [(파일, 내용)]). 제목은 cart.json 에서.
type Example = (&'static str, &'static str, &'static [(&'static str, &'static [u8])]);

const EXAMPLES: &[Example] = &[
    example!(
        "baram",
        "RPG 킷으로 옮긴 「바람의 펌웨어 수련기」 전체 (방 13 · 스승 7 · 버그 14). 대사 음성은 빠져 있다",
        ["cart.json", "main.lua", "rpg.lua", "story.lua", "art.lua", "design.md"]
    ),
    example!("bugtap", "터치 API 예제 — 구멍에서 나오는 버그를 톡 눌러 잡는다", ["cart.json", "main.lua", "design.md"]),
    example!(
        "tiltball",
        "기울기 · 진동 API 예제 — 기울여 공을 굴려 별을 모은다 (STATS 의 TILT 패드)",
        ["cart.json", "main.lua", "design.md"]
    ),
    example!(
        "blocks",
        "떨어지는 블록 퍼즐 — 옮기고 돌려 가로줄을 채우면 지워진다",
        ["cart.json", "main.lua", "design.md"]
    ),
    example!(
        "bricks",
        "벽돌 깨기 — 판을 움직여 공을 튕겨 벽돌을 깬다 (방향키 · 끌기 · 기울이기)",
        ["cart.json", "main.lua", "design.md"]
    ),
    example!(
        "timer",
        "앱 예제 — 시계 (date) · 포모도로 · 타이머 · 스톱워치, 진동 알림",
        ["cart.json", "main.lua", "design.md"]
    ),
    example!(
        "jukebox",
        "MIDI 예제 — 곡을 골라 .mid 파일을 내장 악기로 재생 (Public Domain 곡 5)",
        [
            "cart.json",
            "main.lua",
            "design.md",
            "songs/fur_elise.mid",
            "songs/entertainer.mid",
            "songs/gymnopedie1.mid",
            "songs/minuet.mid",
            "songs/ode.mid"
        ]
    ),
    example!(
        "piano",
        "악기 API 예제 — 건반 연주 · 악기 12 가지 · 데모 곡 (멜로디 · 베이스 · 드럼)",
        ["cart.json", "main.lua", "design.md"]
    ),
    example!(
        "cube",
        "CUBE — 아이소 뷰 방을 돌려 가며 출구로 가는 1비트 블록 액션 (7 스테이지, 점프 · 활공 · 상자 · 스위치)",
        ["cart.json", "main.lua", "stages.lua", "art.lua", "art_battery.lua", "battery3d.py", "design.md", "cover.pbm"]
    ),
    example!(
        "bball",
        "농구 — 3D 모션 캡처 선수, 1대1 · 2대2 (누르고 떼는 슛 · 덩크 · 필살기 · 꺾기 · 패스 · 블록), 상대 여덟, 미니 게임 셋. 3D 카메라 · 몸 (cam) API 예제",
        ["cart.json", "main.lua", "ai.lua", "body.lua", "view.lua", "words.lua", "hud.lua", "mini.lua", "screens.lua", "clips.lua", "glyphs.lua", "design.md", "cover.pbm"]
    ),
];

pub fn examples() -> Vec<Template> {
    EXAMPLES
        .iter()
        .map(|(name, desc, files)| {
            let cart = files.iter().find(|(p, _)| *p == CART).expect("example cart.json");
            let cart: Cart = serde_json::from_slice(cart.1).expect("example cart.json");
            Template {
                info: TemplateInfo { name: name.to_string(), title: cart.title, description: desc.to_string() },
                dir: None,
                files: files.iter().map(|(p, d)| (p.to_string(), d.to_vec())).collect(),
            }
        })
        .collect()
}

pub fn builtin_templates() -> Vec<Template> {
    BUILTIN
        .iter()
        .map(|(info, files)| Template {
            info: serde_json::from_str(info).expect("built-in template.json"),
            dir: None,
            files: files.iter().map(|(p, d)| (p.to_string(), d.to_vec())).collect(),
        })
        .collect()
}

/// 사용자 틀 폴더: 앱 데이터 폴더 아래 `templates/` (macOS: ~/Library/Application Support/mono42-studio/templates).
pub fn user_template_dir() -> Option<PathBuf> {
    eframe::storage_dir("mono42-studio").map(|d| d.join("templates"))
}

pub fn user_templates() -> Vec<Template> {
    let Some(root) = user_template_dir() else { return Vec::new() };
    let Ok(rd) = std::fs::read_dir(&root) else { return Vec::new() };
    let mut out: Vec<Template> = rd
        .flatten()
        .filter_map(|e| {
            let dir = e.path();
            let info: TemplateInfo = serde_json::from_slice(&std::fs::read(dir.join(TEMPLATE_JSON)).ok()?).ok()?;
            let files = walk(&dir)
                .into_iter()
                .filter(|p| p != TEMPLATE_JSON)
                .filter_map(|p| Some((p.clone(), std::fs::read(dir.join(&p)).ok()?)))
                .collect();
            Some(Template { info, dir: Some(dir), files })
        })
        .collect();
    out.sort_by(|a, b| a.info.title.cmp(&b.info.title));
    out
}

/// 내장 틀 다음에 사용자 틀.
pub fn all_templates() -> Vec<Template> {
    let mut v = builtin_templates();
    v.extend(user_templates());
    v
}

/// 제목 → 폴더 이름 · id (영문 소문자 · 숫자 · '-'). 남는 게 없으면 "game".
pub fn slug(title: &str) -> String {
    let mut s = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() {
        "game".into()
    } else {
        s
    }
}

/// 틀의 파일을 새 프로젝트용으로: `{{TITLE}}` · `{{ID}}` 를 바꾸고, `cart.json` 의 id · title · template 을 새로.
/// `CLAUDE.md` 는 늘 새로 쓴다 (틀에 들어 있던 것은 버림).
fn instantiate(t: &Template, id: &str, title: &str) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut out = BTreeMap::new();
    for (path, data) in &t.files {
        if path == CLAUDE_MD {
            continue;
        }
        let data = match std::str::from_utf8(data) {
            Ok(s) => s.replace("{{TITLE}}", title).replace("{{ID}}", id).into_bytes(),
            Err(_) => data.clone(),
        };
        out.insert(path.clone(), data);
    }
    let mut cart: Cart = match out.get(CART) {
        Some(d) => serde_json::from_slice(d).map_err(|e| format!("{}: {CART}: {e}", t.info.name))?,
        None => return Err(format!("{}: no {CART}", t.info.name)),
    };
    cart.id = id.into();
    cart.title = title.into();
    cart.template = t.info.name.clone();
    if cart.author.is_empty() {
        cart.author = DEFAULT_AUTHOR.into();
    }
    out.insert(CART.into(), cart_json(&cart));
    out.insert(CLAUDE_MD.into(), claude_md(&cart).into_bytes());
    out.insert(MCP_JSON.into(), mcp_json());
    Ok(out)
}

fn cart_json(c: &Cart) -> Vec<u8> {
    let mut v = serde_json::to_vec_pretty(c).unwrap_or_default();
    v.push(b'\n');
    v
}

/// Claude Code 가 읽는 안내. 시험 명령에 이 실행 파일의 경로를 넣는다.
pub fn claude_md(cart: &Cart) -> String {
    CLAUDE_TEMPLATE.replace("{{TITLE}}", &cart.title).replace("{{STUDIO}}", &exe_path())
}

fn exe_path() -> String {
    std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "mono42-studio".into())
}

/// `.mcp.json`: 이 실행 파일을 stdio MCP 서버로 (`mono42-studio mcp`).
pub fn mcp_json() -> Vec<u8> {
    let v = serde_json::json!({
        "mcpServers": { "mono42": { "type": "stdio", "command": exe_path(), "args": ["mcp"] } }
    });
    let mut out = serde_json::to_vec_pretty(&v).unwrap_or_default();
    out.push(b'\n');
    out
}

/// MCP `api_reference`: CLAUDE.md 에서 화면 · API · 한도 · 글 요령 부분.
pub fn api_reference() -> String {
    let s = CLAUDE_TEMPLATE;
    let a = s.find("## 화면 · 색").unwrap_or(0);
    let b = s.find("## 파일").unwrap_or(s.len());
    s[a..b].trim().to_string()
}

/// 폴더 안 파일들 (상대 경로, '/' 구분, 정렬). 숨은 것('.' 으로 시작)은 뺀다.
fn walk(root: &Path) -> Vec<String> {
    fn go(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut ents: Vec<_> = rd.flatten().collect();
        ents.sort_by_key(|e| e.file_name());
        for e in ents {
            if out.len() >= WALK_MAX {
                return;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                if depth < WALK_DEPTH {
                    go(root, &p, depth + 1, out);
                }
            } else if let Ok(rel) = p.strip_prefix(root) {
                let rel: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
                out.push(rel.join("/"));
            }
        }
    }
    let mut out = Vec::new();
    go(root, root, 0, &mut out);
    out
}

/// 상대 경로가 프로젝트 안인지 (`..` · 절대 경로 거부).
pub fn safe_rel(rel: &str) -> bool {
    !rel.is_empty()
        && !rel.starts_with('/')
        && !rel.contains('\\')
        && rel.split('/').all(|c| !c.is_empty() && c != ".." && c != ".")
}

/// 파일 변경 감시용: 경로 → (바뀐 시각, 크기).
pub type Snapshot = BTreeMap<String, (Option<SystemTime>, u64)>;

pub struct Project {
    /// None 이면 메모리 프로젝트 (저장할 폴더 없음).
    pub dir: Option<PathBuf>,
    pub cart: Cart,
    mem: BTreeMap<String, Vec<u8>>,
}

impl Project {
    /// 폴더 없이 틀에서 (처음 열 때의 예시).
    pub fn scratch(t: &Template) -> Self {
        let mem = instantiate(t, "example", "예시").expect("built-in template");
        let cart = serde_json::from_slice(&mem[CART]).expect("cart");
        Self { dir: None, cart, mem }
    }

    /// 예제를 그대로 (cart.json 의 제목 · 틀 유지) 메모리 프로젝트로.
    pub fn example(t: &Template) -> Self {
        let mut mem: BTreeMap<String, Vec<u8>> = t.files.iter().cloned().collect();
        let cart: Cart = serde_json::from_slice(&mem[CART]).expect("example cart.json");
        mem.insert(CLAUDE_MD.into(), claude_md(&cart).into_bytes());
        mem.insert(MCP_JSON.into(), mcp_json());
        Self { dir: None, cart, mem }
    }

    /// 지금 파일을 새 폴더 `dir` 로 복사하고 그 폴더를 연다 (메모리 예제를 고쳐 남길 때).
    /// 폴더가 있고 비어 있지 않으면 실패. 플레이 기록 (save.m42) 은 빼고 새 게임으로.
    pub fn copy_to(&self, dir: &Path) -> Result<Self, String> {
        if dir.exists() && std::fs::read_dir(dir).map_err(|e| e.to_string())?.next().is_some() {
            return Err(format!("{} 이 비어 있지 않습니다", dir.display()));
        }
        for rel in self.list() {
            if rel == mono42_runtime_sys::SAVE_FILE {
                continue;
            }
            let Some(data) = self.read(&rel) else { continue };
            let p = dir.join(&rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(&p, data).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        Self::open(dir)
    }

    /// 틀에서 새 폴더를 만든다. 폴더가 있고 비어 있지 않으면 실패.
    pub fn create(dir: &Path, t: &Template, title: &str) -> Result<Self, String> {
        if dir.exists() && std::fs::read_dir(dir).map_err(|e| e.to_string())?.next().is_some() {
            return Err(format!("{} 이 비어 있지 않습니다", dir.display()));
        }
        let id = dir.file_name().map(|n| slug(&n.to_string_lossy())).unwrap_or_else(|| slug(title));
        let files = instantiate(t, &id, title)?;
        for (rel, data) in &files {
            let p = dir.join(rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(&p, data).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        Self::open(dir)
    }

    pub fn open(dir: &Path) -> Result<Self, String> {
        let p = dir.join(CART);
        let data = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let cart: Cart = serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", p.display()))?;
        Ok(Self { dir: Some(dir.to_path_buf()), cart, mem: BTreeMap::new() })
    }

    /// `cart.json` 의 `cover` 가 있으면 검사한다: 기기가 쓰는 PBM P4 200×150 이 아니면 그 까닭 (기기는 그때 화면을 찍어 만든다).
    pub fn cover_problem(&self) -> Option<String> {
        let c = &self.cart.cover;
        if c.is_empty() {
            return None;
        }
        let Some(data) = self.read(c) else { return Some(format!("cover {c}: 파일이 없음")) };
        match pbm_size(&data) {
            Some((COVER_W, COVER_H)) => None,
            Some((w, h)) => Some(format!("cover {c}: {w}×{h} — {COVER_W}×{COVER_H} 이어야 함 (tools/png2cover.py)")),
            None => Some(format!("cover {c}: PBM P4 (바이너리) 가 아님 (tools/png2cover.py)")),
        }
    }

    /// 게임 정보 (Project > Game info) 를 cart.json 에 쓴다. 그 칸만 바꾸고 나머지 (모르는 칸 포함) 는 그대로.
    pub fn update_cart(&mut self, title: &str, author: &str, version: &str, fps: u32, builtin: bool) -> Result<(), String> {
        let (title, author, version) = (title.trim(), author.trim(), version.trim());
        if title.is_empty() {
            return Err("title 이 비어 있음".into());
        }
        if version.is_empty() {
            return Err("version 이 비어 있음".into());
        }
        if !(1..=60).contains(&fps) {
            return Err("fps 는 1 ~ 60".into());
        }
        let data = self.read(CART).ok_or("no cart.json")?;
        let mut v: serde_json::Value = serde_json::from_slice(&data).map_err(|e| format!("{CART}: {e}"))?;
        let o = v.as_object_mut().ok_or_else(|| format!("{CART}: 객체가 아님"))?;
        o.insert("title".into(), title.into());
        o.insert("author".into(), author.into());
        o.insert("version".into(), version.into());
        o.insert("fps".into(), fps.into());
        o.insert("builtin".into(), builtin.into());
        let mut out = serde_json::to_vec_pretty(&v).map_err(|e| e.to_string())?;
        out.push(b'\n');
        self.write(CART, &out).map_err(|e| format!("{CART}: {e}"))?;
        self.reload_cart()
    }

    /// cart.json 을 다시 읽는다 (바깥에서 고쳤을 때). 실패하면 그대로 두고 오류.
    pub fn reload_cart(&mut self) -> Result<(), String> {
        let data = self.read(CART).ok_or("no cart.json")?;
        self.cart = serde_json::from_slice(&data).map_err(|e| format!("{CART}: {e}"))?;
        Ok(())
    }

    pub fn list(&self) -> Vec<String> {
        match &self.dir {
            Some(d) => walk(d),
            None => self.mem.keys().cloned().collect(),
        }
    }

    pub fn read(&self, rel: &str) -> Option<Vec<u8>> {
        if !safe_rel(rel) {
            return None;
        }
        match &self.dir {
            Some(d) => std::fs::read(d.join(rel)).ok(),
            None => self.mem.get(rel).cloned(),
        }
    }

    pub fn read_string(&self, rel: &str) -> Option<String> {
        self.read(rel).map(|d| String::from_utf8_lossy(&d).into_owned())
    }

    pub fn write(&mut self, rel: &str, data: &[u8]) -> io::Result<()> {
        if !safe_rel(rel) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("bad path {rel}")));
        }
        match &self.dir {
            Some(d) => {
                let p = d.join(rel);
                if let Some(parent) = p.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(p, data)
            }
            None => {
                self.mem.insert(rel.to_string(), data.to_vec());
                Ok(())
            }
        }
    }

    /// 파일 지우기 (없으면 그대로 Ok).
    pub fn remove(&mut self, rel: &str) -> io::Result<()> {
        if !safe_rel(rel) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("bad path {rel}")));
        }
        match &self.dir {
            Some(d) => match std::fs::remove_file(d.join(rel)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            None => {
                self.mem.remove(rel);
                Ok(())
            }
        }
    }

    /// 런타임 require 용: 모든 `*.lua`.
    pub fn lua_files(&self) -> BTreeMap<String, Vec<u8>> {
        self.list()
            .into_iter()
            .filter(|p| p.ends_with(".lua"))
            .filter_map(|p| Some((p.clone(), self.read(&p)?)))
            .collect()
    }

    /// 메모리 프로젝트의 소리 파일 (`*.wav` 음성 · `*.mid` 음악). 폴더 프로젝트는 런타임이 폴더에서 바로 읽는다.
    pub fn sound_files(&self) -> BTreeMap<String, Vec<u8>> {
        self.list()
            .into_iter()
            .filter(|p| {
                let p = p.to_ascii_lowercase();
                p.ends_with(".wav") || p.ends_with(".mid")
            })
            .filter_map(|p| Some((p.clone(), self.read(&p)?)))
            .collect()
    }

    /// 변경 감시용 상태. 메모리 프로젝트는 빈 것.
    pub fn snapshot(&self) -> Snapshot {
        let Some(d) = &self.dir else { return Snapshot::new() };
        walk(d)
            .into_iter()
            .filter_map(|rel| {
                let m = std::fs::metadata(d.join(&rel)).ok()?;
                Some((rel, (m.modified().ok(), m.len())))
            })
            .collect()
    }

    /// `CLAUDE.md` · `.mcp.json` 을 지금 Studio 판으로 다시 쓴다 (API 가 늘었거나 실행 파일 위치가 바뀌었을 때).
    pub fn write_claude_files(&mut self) -> io::Result<()> {
        let s = claude_md(&self.cart);
        self.write(CLAUDE_MD, s.as_bytes())?;
        self.write(MCP_JSON, &mcp_json())
    }

    pub fn has_mcp_json(&self) -> bool {
        self.dir.as_ref().is_some_and(|d| d.join(MCP_JSON).is_file())
    }

    /// 지금 프로젝트를 사용자 틀로 저장한다 (`CLAUDE.md` 는 빼고 — 새로 만들 때 다시 씀). 같은 이름이면 바꾼다.
    pub fn save_as_template(&self, info: &TemplateInfo) -> Result<PathBuf, String> {
        let root = user_template_dir().ok_or("no app data folder")?;
        if slug(&info.name) != info.name {
            return Err(format!("틀 이름은 영문 소문자 · 숫자 · '-' 만: {}", info.name));
        }
        let dir = root.join(&info.name);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        for rel in self.list() {
            // 플레이 기록(save.m42)은 틀에 넣지 않는다
            if rel == CLAUDE_MD || rel == mono42_runtime_sys::SAVE_FILE {
                continue;
            }
            let Some(data) = self.read(&rel) else { continue };
            let p = dir.join(&rel);
            if let Some(parent) = p.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            std::fs::write(&p, data).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        let mut j = serde_json::to_vec_pretty(info).map_err(|e| e.to_string())?;
        j.push(b'\n');
        std::fs::write(dir.join(TEMPLATE_JSON), j).map_err(|e| e.to_string())?;
        Ok(dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbm_header() {
        let mut d = b"P4\n200 150\n".to_vec();
        d.resize(d.len() + 25 * 150, 0);
        assert_eq!(pbm_size(&d), Some((200, 150)));
        let mut c = b"P4 # made by hand\n 200\n150 ".to_vec();
        c.resize(c.len() + 25 * 150, 0);
        assert_eq!(pbm_size(&c), Some((200, 150)));
        assert_eq!(pbm_size(&d[..d.len() - 1]), None); // 데이터 모자람
        assert_eq!(pbm_size(b"P1\n200 150\n"), None); // 글자 PBM
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mono42-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn slug_keeps_ascii() {
        assert_eq!(slug("Robo Star!"), "robo-star");
        assert_eq!(slug("별 줍는 로봇"), "game");
        assert_eq!(slug("로봇 2"), "2");
    }

    #[test]
    fn create_open_and_files() {
        let d = tmp("create");
        let t = builtin_templates().into_iter().find(|t| t.info.name == "collect").unwrap();
        let p = Project::create(&d, &t, "별 줍는 로봇").unwrap();
        assert_eq!(p.cart.title, "별 줍는 로봇");
        assert_eq!(p.cart.template, "collect");
        assert_eq!(p.cart.author, DEFAULT_AUTHOR);
        let mut p = p;
        assert!(!p.cart.builtin, "새 프로젝트는 내장 아님");
        p.update_cart(" 별 로봇 ", "누군가", "0.2.0", 30, true).unwrap();
        assert_eq!((p.cart.title.as_str(), p.cart.author.as_str(), p.cart.version.as_str(), p.cart.fps), ("별 로봇", "누군가", "0.2.0", 30));
        assert!(p.cart.builtin);
        let back = Project::open(&d).unwrap().cart;
        assert_eq!((back.author.as_str(), back.builtin), ("누군가", true), "파일에 썼다");
        assert!(p.update_cart("", "a", "1", 27, false).is_err());
        assert!(p.update_cart("t", "a", "1", 0, false).is_err());
        assert_eq!(p.cart.id, d.file_name().map(|n| slug(&n.to_string_lossy())).unwrap());
        assert_eq!(p.list(), vec!["CLAUDE.md", "cart.json", "design.md", "main.lua", "story.lua"]);
        assert!(p.read_string("story.lua").unwrap().contains("title = \"별 줍는 로봇\""));
        assert!(p.read_string(CLAUDE_MD).unwrap().contains(" run . --frames"));
        let mcp: serde_json::Value = serde_json::from_slice(&p.read(MCP_JSON).unwrap()).unwrap();
        assert_eq!(mcp["mcpServers"]["mono42"]["args"][0], "mcp");
        assert!(p.has_mcp_json());
        assert!(!p.read_string(CLAUDE_MD).unwrap().contains("{{"));
        assert_eq!(p.lua_files().len(), 2);
        assert!(p.read("../x").is_none());
        // 비어 있지 않은 폴더에는 못 만든다
        assert!(Project::create(&d, &t, "x").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn snapshot_sees_changes() {
        let d = tmp("snap");
        let t = builtin_templates().into_iter().find(|t| t.info.name == "blank").unwrap();
        let mut p = Project::create(&d, &t, "t").unwrap();
        let a = p.snapshot();
        p.write("data/extra.lua", b"return 1").unwrap();
        let b = p.snapshot();
        assert_ne!(a, b);
        assert!(b.contains_key("data/extra.lua"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// CLAUDE.md 의 API 표가 런타임 API 와 같은지 (런타임에 함수를 더하면 여기서 걸린다).
    #[test]
    fn claude_md_lists_every_api_function() {
        let src = include_str!("../../../runtime/src/m42_lua.c");
        let table = &src[src.find("static const luaL_Reg api[]").unwrap()..];
        let table = &table[..table.find("};").unwrap()];
        let names: Vec<&str> = table.split("{ \"").skip(1).map(|s| &s[..s.find('"').unwrap()]).collect();
        assert!(names.len() >= 20, "{names:?}");
        for n in names {
            assert!(CLAUDE_TEMPLATE.contains(&format!("`{n}(")), "CLAUDE.md 에 `{n}(` 가 없다");
        }
        // 표 모듈: save.* · map.new · m:메서드 · ui.* (각 파일의 luaL_Reg 표)
        fn reg(src: &str, table: &str) -> Vec<String> {
            let t = &src[src.find(table).unwrap()..];
            let t = &t[..t.find("};").unwrap()];
            t.split("{ \"").skip(1).map(|s| s[..s.find('"').unwrap()].to_string()).collect()
        }
        let save = include_str!("../../../runtime/src/m42_save.c");
        let map = include_str!("../../../runtime/src/m42_map.c");
        let ui = include_str!("../../../runtime/src/m42_ui.c");
        let iso = include_str!("../../../runtime/src/m42_iso.c");
        let cam = include_str!("../../../runtime/src/m42_cam.c");
        for (src, table, prefix, min) in [
            (save, "static const luaL_Reg fns[]", "save.", 4),
            (map, "static const luaL_Reg fns[]", "map.", 1),
            (map, "static const luaL_Reg methods[]", "m:", 8),
            (ui, "static const luaL_Reg fns[]", "ui.", 7),
            (iso, "static const luaL_Reg fns[]", "iso.", 1),
            (iso, "static const luaL_Reg methods[]", "w:", 5),
            (cam, "static const luaL_Reg fns[]", "cam.", 1),
            (cam, "static const luaL_Reg methods[]", "v:", 6),
        ] {
            let names = reg(src, table);
            assert!(names.len() >= min, "{prefix} {names:?}");
            for n in names {
                assert!(CLAUDE_TEMPLATE.contains(&format!("`{prefix}{n}(")), "CLAUDE.md 에 `{prefix}{n}(` 가 없다");
            }
        }
    }

    #[test]
    fn examples_open_run_and_copy() {
        let ex = examples();
        for n in ["baram", "bugtap", "tiltball", "blocks", "bricks", "timer", "piano", "jukebox", "cube", "bball"] {
            assert!(ex.iter().any(|t| t.info.name == n), "{n}");
        }
        for t in &ex {
            let p = Project::example(t);
            assert_eq!(p.cart.id, t.info.name, "cart.json 그대로 (제목 · 틀 유지)");
            assert!(p.list().contains(&CLAUDE_MD.to_string()));
            assert_eq!(p.cover_problem(), None, "{}: 표지 파일이 예제 목록에 있어야 한다", t.info.name);
            // 제목에서 A 로 시작해 조금 돌려도 오류가 없다
            let press = crate::cli::parse_press("5:a,20:a,30-60:down,70:@200x150,75-89:^0.5x0.5").unwrap();
            let r = crate::cli::run_project(&p, 90, &press, &[], false, None);
            assert!(r.error.is_none(), "{}: {:?}", t.info.name, r.error);
        }
        let d = tmp("copy");
        let p = Project::example(&ex[1]).copy_to(&d).unwrap();
        assert_eq!(p.dir.as_deref(), Some(d.as_path()));
        assert_eq!(p.read_string("main.lua"), Project::example(&ex[1]).read_string("main.lua"));
        assert!(Project::example(&ex[1]).copy_to(&d).is_err(), "not empty");
        let _ = std::fs::remove_dir_all(&d);
    }
}
