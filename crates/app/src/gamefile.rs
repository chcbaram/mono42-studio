//! 게임 내보내기 · 가져오기: 프로젝트 폴더를 압축 파일 하나 (`.m42game`, 속은 zip) 로 묶고 푼다.
//!
//! 묶는 것: `cart.json` 과 게임 파일 전부. 빼는 것: 자동으로 만드는 `CLAUDE.md` · `.mcp.json`, 숨은 파일,
//! 플레이 기록 `save.m42` (고르면 담음). 안은 `<id>/<경로>` (압축 프로그램으로 풀어도 폴더 하나).
//! 풀 때는 크기 · 개수 · 경로 (`..` · 절대 경로) 를 검사하고, 부모 폴더 아래 id 이름 폴더로 (있으면 `id-2` …).
//! docs/06-projects.md 「내보내기 · 가져오기」.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::project::{safe_rel, slug, Cart, Project, CLAUDE_MD, MCP_JSON};

pub const EXT: &str = "m42game";
const CART: &str = "cart.json";
/// 풀 때 한도 (이상한 파일 · 압축 폭탄 막기)
const MAX_FILES: usize = 2000;
const MAX_TOTAL: u64 = 256 << 20;

/// 내보낼 때 기본 파일 이름: `<id>-<version>.m42game`
pub fn default_name(p: &Project) -> String {
    let id = if p.cart.id.is_empty() { "game".to_string() } else { slug(&p.cart.id) };
    let v: String = p.cart.version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect();
    if v.is_empty() { format!("{id}.{EXT}") } else { format!("{id}-{v}.{EXT}") }
}

fn skip(rel: &str, with_save: bool) -> bool {
    rel == CLAUDE_MD
        || rel == MCP_JSON
        || rel.split('/').any(|c| c.starts_with('.'))
        || (!with_save && rel == mono42_runtime_sys::SAVE_FILE)
}

/// 프로젝트를 `out` 한 파일로. 담은 (파일 수, 원래 바이트) 를 돌려준다.
pub fn export(p: &Project, out: &Path, with_save: bool) -> Result<(usize, u64), String> {
    let top = if p.cart.id.is_empty() { "game".to_string() } else { slug(&p.cart.id) };
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut n = 0;
    let mut bytes = 0u64;
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).unix_permissions(0o644);
        let mut files = p.list();
        files.sort();
        if !files.iter().any(|f| f == CART) {
            return Err("cart.json 이 없다".into());
        }
        for rel in files {
            if skip(&rel, with_save) {
                continue;
            }
            let Some(data) = p.read(&rel) else { continue };
            z.start_file(format!("{top}/{rel}"), opt).map_err(|e| format!("{rel}: {e}"))?;
            z.write_all(&data).map_err(|e| format!("{rel}: {e}"))?;
            n += 1;
            bytes += data.len() as u64;
        }
        z.finish().map_err(|e| e.to_string())?;
    }
    // 다 만든 뒤 한 번에 쓴다 (쓰다 실패해 반쪽 파일이 남지 않게 — 임시 파일 → 이름 바꾸기)
    let tmp = out.with_extension(format!("{EXT}.part"));
    std::fs::write(&tmp, buf.get_ref()).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, out).map_err(|e| format!("{}: {e}", out.display()))?;
    Ok((n, bytes))
}

/// 묶음 안의 파일들 (경로 → 내용). 모두가 한 폴더 `<top>/` 아래면 그 폴더를 벗긴다.
pub fn read_files(file: &Path) -> Result<(Cart, Vec<(String, Vec<u8>)>), String> {
    let f = std::fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut z = zip::ZipArchive::new(f).map_err(|e| format!("{}: 게임 파일 (zip) 이 아님 — {e}", file.display()))?;
    if z.len() > MAX_FILES {
        return Err(format!("파일이 너무 많음 ({} > {MAX_FILES})", z.len()));
    }
    let mut out = Vec::new();
    let mut total = 0u64;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(|e| e.to_string())?;
        if e.is_dir() {
            continue;
        }
        let name = e.name().replace('\\', "/");
        if !safe_rel(&name) {
            return Err(format!("안전하지 않은 경로: {name}"));
        }
        let mut data = Vec::new();
        // 적힌 크기를 믿지 않고 읽으면서 센다
        (&mut e).take(MAX_TOTAL - total + 1).read_to_end(&mut data).map_err(|err| format!("{name}: {err}"))?;
        total += data.len() as u64;
        if total > MAX_TOTAL {
            return Err(format!("풀면 너무 큼 (> {} MB)", MAX_TOTAL >> 20));
        }
        out.push((name, data));
    }
    // 공통 윗 폴더 벗기기
    let first = out.first().and_then(|(n, _)| n.split_once('/').map(|(a, _)| a.to_string()));
    if let Some(top) = first {
        let pre = format!("{top}/");
        if out.iter().all(|(n, _)| n.starts_with(&pre)) {
            for (n, _) in out.iter_mut() {
                *n = n[pre.len()..].to_string();
            }
        }
    }
    out.retain(|(n, _)| !skip(n, true));
    let cart = out.iter().find(|(n, _)| n == CART).ok_or("cart.json 이 없다 — MONO42 게임 파일이 아님")?;
    let cart: Cart = serde_json::from_slice(&cart.1).map_err(|e| format!("cart.json: {e}"))?;
    Ok((cart, out))
}

/// `file` 을 `parent` 아래 새 폴더 (id 이름, 있으면 `-2` …) 로 풀고 그 폴더를 돌려준다.
pub fn import(file: &Path, parent: &Path) -> Result<PathBuf, String> {
    let (cart, files) = read_files(file)?;
    let base = {
        let s = slug(&cart.id);
        if s.is_empty() { "game".to_string() } else { s }
    };
    let mut dir = parent.join(&base);
    let mut k = 2;
    while dir.exists() {
        dir = parent.join(format!("{base}-{k}"));
        k += 1;
    }
    for (rel, data) in &files {
        let p = dir.join(rel);
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        std::fs::write(&p, data).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    // CLAUDE.md · .mcp.json 은 이 Studio 판으로 새로
    let mut p = Project::open(&dir)?;
    p.write_claude_files().map_err(|e| e.to_string())?;
    Ok(dir)
}

pub const USAGE: &str = "usage: export DIR [OUT.m42game] [--with-save] | import FILE.m42game [PARENT_DIR]";

/// 명령줄: `export DIR [OUT] [--with-save]` (OUT 이 없으면 지금 폴더에 `<id>-<version>.m42game`) · `import FILE [PARENT]` (없으면 지금 폴더).
pub fn cli(cmd: &str, args: &[String]) -> Result<String, String> {
    let with_save = args.iter().any(|a| a == "--with-save");
    let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    if let Some(bad) = args.iter().find(|a| a.starts_with("--") && *a != "--with-save") {
        return Err(format!("unknown option {bad}\n{USAGE}"));
    }
    match cmd {
        "export" => {
            let dir = pos.first().ok_or(USAGE)?;
            let p = Project::open(Path::new(dir.as_str()))?;
            let out = pos.get(1).map_or_else(|| PathBuf::from(default_name(&p)), |o| PathBuf::from(o.as_str()));
            let (n, bytes) = export(&p, &out, with_save)?;
            let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
            Ok(format!("{}: {n} files, {bytes} B → {size} B", out.display()))
        }
        _ => {
            let file = pos.first().ok_or(USAGE)?;
            let parent = pos.get(1).map_or_else(|| PathBuf::from("."), |o| PathBuf::from(o.as_str()));
            let dir = import(Path::new(file.as_str()), &parent)?;
            Ok(format!("imported → {}", dir.display()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("m42-gamefile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn export_import_round_trip() {
        let ex = crate::project::examples();
        let t = ex.iter().find(|t| t.info.name == "cube").unwrap();
        let p = Project::example(t);
        let d = tmp("rt");
        let out = d.join(default_name(&p));
        assert_eq!(out.file_name().unwrap(), "cube-0.1.0.m42game");
        let (n, _) = export(&p, &out, false).unwrap();
        assert_eq!(n, 8, "cart.json · lua 4 · battery3d.py · design.md · cover.pbm (CLAUDE.md · .mcp.json 은 뺌)");
        let a = import(&out, &d).unwrap();
        assert_eq!(a, d.join("cube"));
        let b = import(&out, &d).unwrap();
        assert_eq!(b, d.join("cube-2"), "같은 이름이 있으면 새 이름");
        let q = Project::open(&a).unwrap();
        assert_eq!(q.read("main.lua"), p.read("main.lua"));
        assert!(q.list().contains(&CLAUDE_MD.to_string()), "CLAUDE.md 는 새로 씀");
    }

    #[test]
    fn rejects_bad_files() {
        let d = tmp("bad");
        // zip 이 아님
        let f = d.join("x.m42game");
        std::fs::write(&f, b"hello").unwrap();
        assert!(import(&f, &d).is_err());
        // 폴더 밖 경로
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("cart.json", o).unwrap();
            z.write_all(br#"{"id":"x","title":"x"}"#).unwrap();
            z.start_file("../evil.lua", o).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        std::fs::write(&f, buf.get_ref()).unwrap();
        assert!(import(&f, &d).unwrap_err().contains("안전하지 않은"));
        assert!(!d.parent().unwrap().join("evil.lua").exists());
        // cart.json 없음
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            z.start_file("main.lua", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        std::fs::write(&f, buf.get_ref()).unwrap();
        assert!(import(&f, &d).unwrap_err().contains("cart.json"));
    }
}
