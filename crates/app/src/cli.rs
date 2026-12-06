//! 창 없이 쓰는 하위 명령: `new` (틀에서 프로젝트 만들기) · `run` (게임을 돌려 기록 · 오류 · 화면을 받기).
//! `run` 은 Claude Code 가 프로젝트 폴더에서 스스로 시험하는 데 쓴다 (MCP `sim.run` 전 단계, `CLAUDE.md` 의 시험 명령).

use std::path::{Path, PathBuf};

use mono42_runtime_sys as rt;

use crate::project::{self, Project};
use crate::shell::{self, Buttons};
use crate::sim::Sim;

pub const NEW_USAGE: &str = "usage: new DIR [--template NAME] [--title TITLE]";
pub const RUN_USAGE: &str = "usage: run DIR [--frames N] [--press SPEC] [--png FILE] [--scale N]";

/// 옵션 이름 → 값. `--flag VALUE` 꼴만.
fn opts(args: &[String], usage: &str, allowed: &[&str]) -> Result<(String, Vec<(String, String)>), String> {
    let (dir, rest) = match args {
        [d, rest @ ..] if !d.starts_with("--") => (d.clone(), rest),
        _ => return Err(usage.into()),
    };
    let mut out = Vec::new();
    let mut it = rest.iter();
    while let Some(k) = it.next() {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("unknown option {k}\n{usage}"));
        }
        let v = it.next().ok_or_else(|| format!("{k} needs a value\n{usage}"))?;
        out.push((k.clone(), v.clone()));
    }
    Ok((dir, out))
}

fn get<'a>(o: &'a [(String, String)], k: &str) -> Option<&'a str> {
    o.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
}

pub fn new_cmd(args: &[String]) -> Result<String, String> {
    let (dir, o) = opts(args, NEW_USAGE, &["--template", "--title"])?;
    let name = get(&o, "--template").unwrap_or("collect");
    let templates = project::all_templates();
    let t = templates.iter().find(|t| t.info.name == name).ok_or_else(|| {
        let names: Vec<_> = templates.iter().map(|t| t.info.name.as_str()).collect();
        format!("no template {name} ({})", names.join(", "))
    })?;
    let dir = PathBuf::from(dir);
    let title = get(&o, "--title")
        .map(str::to_string)
        .unwrap_or_else(|| dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let p = Project::create(&dir, t, &title)?;
    Ok(format!("created {} from '{}': {}", dir.display(), t.info.name, p.list().join(" ")))
}

/// `0-30:right+a,45:start` → (시작, 끝, 버튼). 끝 포함.
pub fn parse_press(spec: &str) -> Result<Vec<(u32, u32, Buttons)>, String> {
    let mut out = Vec::new();
    for part in spec.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (range, btns) = part.split_once(':').ok_or_else(|| format!("bad press '{part}' (FRAME:BUTTON)"))?;
        let num = |s: &str| s.trim().parse::<u32>().map_err(|_| format!("bad frame '{s}' in '{part}'"));
        let (a, b) = match range.split_once('-') {
            Some((a, b)) => (num(a)?, num(b)?),
            None => (num(range)?, num(range)?),
        };
        let mut mask = Buttons::default();
        for n in btns.split('+').map(str::trim) {
            let i = shell::BTN_NAMES
                .iter()
                .position(|x| x.eq_ignore_ascii_case(n))
                .ok_or_else(|| format!("bad button '{n}' in '{part}' ({})", shell::BTN_NAMES.join(" ")))?;
            mask.set(shell::BTN_ALL[i], true);
        }
        out.push((a, b, mask));
    }
    Ok(out)
}

fn held(press: &[(u32, u32, Buttons)], f: u32) -> Buttons {
    press.iter().filter(|(a, b, _)| (*a..=*b).contains(&f)).fold(Buttons::default(), |m, (_, _, b)| m | *b)
}

/// 프로젝트를 Sim 에 불러온다 (require 용 파일 묶음 + 첫 파일). 앱과 `run` 이 같이 쓴다.
pub fn load_project(sim: &mut Sim, p: &Project, override_file: Option<(&str, &str)>) {
    let mut files = p.lua_files();
    if let Some((path, text)) = override_file {
        if path.ends_with(".lua") {
            files.insert(path.to_string(), text.as_bytes().to_vec());
        }
    }
    let entry = p.cart.entry.clone();
    let src = files.get(&entry).map(|d| String::from_utf8_lossy(d).into_owned());
    sim.fps = p.cart.fps.clamp(1, 60);
    match src {
        Some(src) => sim.load_files(files, &src, &entry),
        None => sim.fail(format!("entry {entry} not found")),
    }
}

pub fn run_cmd(args: &[String]) -> Result<(String, bool), String> {
    let (dir, o) = opts(args, RUN_USAGE, &["--frames", "--press", "--png", "--scale"])?;
    let frames: u32 = get(&o, "--frames").map_or(Ok(120), |s| s.parse()).map_err(|_| "bad --frames")?;
    let scale: usize = get(&o, "--scale").map_or(Ok(2), |s| s.parse()).map_err(|_| "bad --scale")?;
    let press = parse_press(get(&o, "--press").unwrap_or(""))?;
    let p = Project::open(Path::new(&dir))?;

    let mut sim = Sim::new();
    load_project(&mut sim, &p, None);
    let mut ran = 0;
    while ran < frames && sim.error.is_none() {
        sim.frame(held(&press, ran));
        ran += 1;
    }

    let mut out = String::new();
    for l in &sim.log {
        out.push_str(&l.text);
        out.push('\n');
    }
    let vm = sim.vm();
    let (avg, max) = sim.ops_stats().unwrap_or((0, 0));
    out.push_str(&format!(
        "-- {} frames, lua heap peak {:.1} KB / {} KB, ops/frame avg {} max {}\n",
        vm.frames(),
        vm.heap_peak() as f32 / 1024.0,
        vm.heap_limit() / 1024,
        avg,
        max
    ));
    if let Some(png) = get(&o, "--png") {
        write_png(Path::new(png), vm.framebuffer(), scale.clamp(1, 8)).map_err(|e| format!("{png}: {e}"))?;
        out.push_str(&format!("-- screen: {png}\n"));
    }
    let ok = sim.error.is_none();
    if let Some(e) = &sim.error {
        out.push_str(&format!("-- ERROR\n{e}\n"));
    }
    Ok((out, ok))
}

/// 1비트 화면 → 흑백 PNG (정수 배).
pub fn write_png(path: &Path, fb: &[u8], scale: usize) -> std::io::Result<()> {
    let (w, h) = (rt::SCREEN_W * scale, rt::SCREEN_H * scale);
    let mut px = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = (x / scale, y / scale);
            let black = fb[sy * rt::FB_STRIDE + sx / 8] & (0x80 >> (sx % 8)) != 0;
            px[y * w + x] = if black { 0 } else { 255 };
        }
    }
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(f, w as u32, h as u32);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(std::io::Error::other)?;
    wr.write_image_data(&px).map_err(std::io::Error::other)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn press_spec() {
        let p = parse_press("0-2:right+a, 5:start").unwrap();
        assert_eq!(p.len(), 2);
        assert!(held(&p, 1).get(shell::Btn::Right) && held(&p, 1).get(shell::Btn::A));
        assert!(!held(&p, 3).get(shell::Btn::Right));
        assert!(held(&p, 5).get(shell::Btn::Start));
        assert!(parse_press("x:right").is_err() && parse_press("1:jump").is_err());
    }

    /// 틀마다: 만들고 → 창 없이 돌려서 오류가 없다 (모으기는 대화를 넘기고 움직여 본다).
    #[test]
    fn every_builtin_template_runs() {
        for t in project::builtin_templates() {
            let d = std::env::temp_dir().join(format!("mono42-run-{}-{}", std::process::id(), t.info.name));
            let _ = std::fs::remove_dir_all(&d);
            Project::create(&d, &t, "시험").unwrap();
            let png = d.join("shot.png");
            let args: Vec<String> = [
                d.to_str().unwrap(),
                "--frames",
                "200",
                "--press",
                "10:a,20:a,30-120:right,130:a,140-190:down+left",
                "--png",
                png.to_str().unwrap(),
            ]
            .iter()
            .map(|s| s.to_string())
            .collect();
            let (out, ok) = run_cmd(&args).unwrap();
            assert!(ok, "{}: {out}", t.info.name);
            assert!(out.contains("-- 200 frames"), "{out}");
            assert!(std::fs::metadata(&png).unwrap().len() > 100);
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}
