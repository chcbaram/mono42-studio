//! GitHub 릴리스에서 펌웨어 받기 (docs/14-device-update.md 「GitHub 릴리스」).
//!
//! 릴리스마다 `manifest.json` 이 있고 (펌웨어 저장소 `tools/mkrelease.py`), 최신 것은 늘 같은 주소로 받는다 —
//! GitHub API 를 쓰지 않아 횟수 제한 · 로그인이 없다. 받은 파일은 크기 · sha256 을 본 뒤 앱 데이터 폴더에 두고 다시 쓴다.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::Duration;

/// 최신 릴리스 파일들의 자리. 시험용으로 `MONO42_RELEASE_URL` 로 바꿀 수 있다 (끝에 `/`).
const LATEST: &str = "https://github.com/chcbaram/mono42/releases/latest/download/";
/// 파일 하나의 최대 (플래시 16 MB 보다 큰 이미지는 없다).
const MAX: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    format: u32,
    /// 앱 판 = 릴리스 이름
    pub version: String,
    #[serde(default)]
    pub date: String,
    pub files: Vec<File>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct File {
    /// firmware · fonts · module · boot. 모르는 것은 건너뛴다
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    pub size: u64,
    pub sha256: String,
}

impl Release {
    pub fn file(&self, kind: &str) -> Option<&File> {
        self.files.iter().find(|f| f.kind == kind)
    }

    fn parse(b: &[u8]) -> Result<Self, String> {
        let r: Release = serde_json::from_slice(b).map_err(|e| format!("릴리스 목록을 읽지 못했다: {e}"))?;
        if r.format != 1 {
            return Err("릴리스 형식이 새것이다 — Studio 를 새로 받는다".into());
        }
        // 이름은 주소와 저장할 자리에 그대로 쓰인다
        if !safe(&r.version) || r.files.iter().any(|f| !safe(&f.name)) {
            return Err("릴리스 목록의 이름이 이상하다".into());
        }
        Ok(r)
    }
}

/// 경로가 될 수 없는 이름만 (영문 · 숫자 · `-` `_` `.`, 점으로 시작하지 않음).
fn safe(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && !s.starts_with('.') && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

fn fetch(name: &str, max: u64) -> Result<Vec<u8>, String> {
    let base = std::env::var("MONO42_RELEASE_URL").unwrap_or_else(|_| LATEST.into());
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(120)))
        .user_agent("mono42-studio")
        .build()
        .into();
    let mut r = agent.get(format!("{base}{name}")).call().map_err(|e| match e {
        ureq::Error::StatusCode(404) => "아직 올라온 릴리스가 없다".to_string(),
        ureq::Error::StatusCode(c) => format!("GitHub 응답 {c} ({name})"),
        e => format!("GitHub 에 붙지 못했다: {e}"),
    })?;
    r.body_mut().with_config().limit(max).read_to_vec().map_err(|e| format!("{name} 받기: {e}"))
}

/// 최신 릴리스 목록.
pub fn latest() -> Result<Release, String> {
    Release::parse(&fetch("manifest.json", 64 * 1024)?)
}

fn check(f: &File, d: &[u8]) -> bool {
    let hex: String = Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect();
    d.len() as u64 == f.size && hex.eq_ignore_ascii_case(&f.sha256)
}

/// 파일 하나 (받아 둔 것이 맞으면 그것을). 돌려줌: 저장한 자리.
pub fn get(r: &Release, f: &File) -> Result<PathBuf, String> {
    let dir = eframe::storage_dir("mono42-studio").ok_or("앱 데이터 폴더를 찾지 못했다")?.join("releases").join(&r.version);
    let path = dir.join(&f.name);
    if std::fs::read(&path).is_ok_and(|d| check(f, &d)) {
        return Ok(path);
    }
    if f.size > MAX {
        return Err(format!("{}: 너무 크다 ({} B)", f.name, f.size));
    }
    let d = fetch(&f.name, MAX)?;
    if !check(f, &d) {
        return Err(format!("{}: 받은 파일이 목록과 다르다 (sha256) — 다시 받아 본다", f.name));
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // 반쯤 쓴 파일이 남지 않게
    let tmp = dir.join(format!("{}.part", f.name));
    std::fs::write(&tmp, &d).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// 판의 앞뒤 (`V261224R17` → 261224, 17). 형식이 다르면 None.
fn key(v: &str) -> Option<(u32, u32)> {
    let (d, r) = v.get(1..)?.split_once('R')?;
    Some((d.parse().ok()?, r.parse().ok()?))
}

/// `a` 가 `b` 보다 옛것인가 (모르면 false).
pub fn older(a: &str, b: &str) -> bool {
    matches!((key(a), key(b)), (Some(x), Some(y)) if x < y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_names_and_hash() {
        let m = r#"{"format":1,"version":"V261224R17","files":[{"kind":"firmware","name":"a.bin","version":"V261224R17","size":3,
            "sha256":"BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"},{"kind":"new","name":"x","size":1,"sha256":""}]}"#;
        let r = Release::parse(m.as_bytes()).unwrap();
        let f = r.file("firmware").unwrap();
        assert!(check(f, b"abc") && !check(f, b"abd") && !check(f, b"abcd"));
        assert!(r.file("module").is_none());
        for bad in ["../a.bin", "a/b", "", ".x", "a\\b", "a?b"] {
            assert!(!safe(bad), "{bad}");
        }
        assert!(Release::parse(m.replace("a.bin", "../../a.bin").as_bytes()).is_err());
        assert!(Release::parse(m.replace("\"format\":1", "\"format\":2").as_bytes()).is_err());
    }

    #[test]
    fn version_order() {
        assert!(older("V261224R9", "V261224R17") && older("V261219R49", "V261224R1"));
        assert!(!older("V261224R17", "V261224R17") && !older("V261225R1", "V261224R17") && !older("?", "V261224R17"));
    }
}
