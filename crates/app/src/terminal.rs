//! 바깥 터미널 창에서 Claude Code 를 프로젝트 폴더로 켠다 (AI > Open in terminal window · Ask Claude Code…).
//!
//! - macOS: 실행 스크립트(`.command`)를 임시 폴더에 쓰고 `open -a <Terminal|iTerm>` 으로 연다.
//!   GUI 앱은 PATH 가 짧아서, 스크립트가 사용자 셸(로그인 · 대화형)에게 `claude` 위치를 묻는다.
//! - Windows: Windows Terminal(`wt`)이 있으면 그것, 없으면 새 PowerShell 창.
//!   PowerShell 은 7(`pwsh`)이 있으면 그것, 없으면 Windows PowerShell(`powershell`, 5.1).
//! - Linux: `$TERMINAL` → x-terminal-emulator → 데스크톱 터미널들 → xterm 순으로 있는 것 (`LINUX_TERMS`).
//!
//! 첫 요청(prompt)은 파일로 넘긴다 (따옴표 · 줄바꿈 · 한글이 셸 인용에 걸리지 않게).
//! 자세한 것: `docs/06-projects.md` "터미널에서 Claude Code".

use std::path::{Path, PathBuf};
use std::process::Command;

/// macOS 에서 고를 수 있는 터미널 앱 (`open -a` 이름).
pub const MAC_APPS: &[&str] = &["Terminal", "iTerm"];

/// Linux 터미널: (프로그램, 뒤에 실행할 파일을 붙이기 전 인자). 앞에서부터 PATH 에 있는 것.
/// `$TERMINAL` (사용자가 정한 터미널, `-e`)이 있으면 그것을 가장 먼저 쓴다.
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
pub const LINUX_TERMS: &[(&str, &[&str])] = &[
    ("x-terminal-emulator", &["-e"]), // Debian · Ubuntu 의 기본 터미널
    ("gnome-terminal", &["--"]),
    ("konsole", &["-e"]),
    ("xfce4-terminal", &["-x"]),
    ("mate-terminal", &["-x"]),
    ("tilix", &["-e"]),
    ("terminator", &["-x"]),
    ("lxterminal", &["-e"]),
    ("kitty", &[]),
    ("alacritty", &["-e"]),
    ("wezterm", &["start", "--"]),
    ("foot", &[]),
    ("ghostty", &["-e"]),
    ("xterm", &["-e"]),
];

/// PATH 에서 실행 파일 찾기 (Windows 는 `.exe` 도 본다).
#[cfg(any(test, not(target_os = "macos")))]
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).find_map(|d| {
        let exts: &[&str] = if cfg!(windows) { &[".exe", ""] } else { &[""] };
        exts.iter().map(|e| d.join(format!("{name}{e}"))).find(|f| f.is_file())
    })
}

/// Windows 에서 쓸 PowerShell: 7(`pwsh`)이 있으면 그것, 없으면 기본 Windows PowerShell.
#[cfg(windows)]
fn powershell() -> &'static str {
    if which("pwsh").is_some() {
        "pwsh"
    } else {
        "powershell"
    }
}

/// 실행 파일을 둘 임시 폴더.
fn work_dir() -> PathBuf {
    std::env::temp_dir().join("mono42-studio")
}

/// sh 작은따옴표 인용.
fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// macOS · Linux 용 스크립트. `prompt_file` 이 있으면 그 내용을 첫 요청으로 `claude` 에 준다.
pub fn script(dir: &Path, prompt_file: Option<&Path>) -> String {
    let dir = sq(&dir.display().to_string());
    let run = match prompt_file {
        Some(p) => format!("\"$CLAUDE\" \"$(cat {})\"", sq(&p.display().to_string())),
        None => "\"$CLAUDE\"".to_string(),
    };
    format!(
        r#"#!/bin/bash
# MONO42 Studio 가 만든 파일: 프로젝트 폴더에서 Claude Code 를 켠다. 끝나면 셸이 남는다.
cd {dir} || exit 1
clear
CLAUDE=$(command -v claude)
[ -z "$CLAUDE" ] && CLAUDE=$("${{SHELL:-/bin/zsh}}" -lic 'command -v claude' 2>/dev/null | tail -n 1)
[ -z "$CLAUDE" ] && [ -x "$HOME/.local/bin/claude" ] && CLAUDE="$HOME/.local/bin/claude"
if [ -z "$CLAUDE" ]; then
  echo "Claude Code(claude) 를 찾지 못했습니다. 설치: https://claude.com/claude-code"
else
  echo "MONO42 — $(pwd)"
  echo "처음이면 Claude Code 가 이 폴더의 MCP 서버(mono42)를 쓸지 묻습니다 → 승인."
  echo
  {run}
fi
exec "${{SHELL:-/bin/zsh}}" -l
"#
    )
}

/// 임시 폴더 · 시각 표 · 첫 요청 파일 (있으면).
fn prepare(prompt: Option<&str>) -> Result<(PathBuf, u128, Option<PathBuf>), String> {
    let work = work_dir();
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let prompt_file = match prompt.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => {
            let f = work.join(format!("prompt-{stamp}.txt"));
            std::fs::write(&f, p).map_err(|e| format!("{}: {e}", f.display()))?;
            Some(f)
        }
        None => None,
    };
    Ok((work, stamp, prompt_file))
}

/// 터미널 창을 띄운다. `mac_app` 은 macOS 에서만 쓴다 (MAC_APPS).
pub fn open_claude(dir: &Path, prompt: Option<&str>, mac_app: &str) -> Result<(), String> {
    let (work, stamp, prompt_file) = prepare(prompt)?;
    launch(dir, prompt_file.as_deref(), &work, stamp, mac_app)
}

/// Studio 안 터미널(PTY)에서 돌릴 명령: 창을 띄우는 것과 같은 스크립트.
#[cfg(unix)]
pub fn pty_command(_dir: &Path, prompt: Option<&str>) -> Result<portable_pty::CommandBuilder, String> {
    let (work, stamp, prompt_file) = prepare(prompt)?;
    let f = work.join(format!("claude-{stamp}.sh"));
    write_exec(&f, &script(_dir, prompt_file.as_deref()))?;
    let mut c = portable_pty::CommandBuilder::new("/bin/bash");
    c.arg(f);
    Ok(c)
}

#[cfg(windows)]
pub fn pty_command(_dir: &Path, prompt: Option<&str>) -> Result<portable_pty::CommandBuilder, String> {
    let (_, _, prompt_file) = prepare(prompt)?;
    let mut c = portable_pty::CommandBuilder::new(powershell());
    c.args(["-NoLogo", "-NoExit", "-Command"]);
    c.arg(match prompt_file {
        Some(p) => {
            format!("claude (Get-Content -Raw -Encoding UTF8 '{}')", p.display().to_string().replace('\'', "''"))
        }
        None => "claude".to_string(),
    });
    Ok(c)
}

#[cfg(target_os = "macos")]
fn launch(dir: &Path, prompt: Option<&Path>, work: &Path, stamp: u128, app: &str) -> Result<(), String> {
    let f = work.join(format!("claude-{stamp}.command"));
    write_exec(&f, &script(dir, prompt))?;
    let app = if MAC_APPS.contains(&app) { app } else { MAC_APPS[0] };
    let st = Command::new("open").arg("-a").arg(app).arg(&f).status().map_err(|e| format!("open: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("open -a {app} 실패 ({st}) — 그 터미널 앱이 설치돼 있는지 확인"))
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch(dir: &Path, prompt: Option<&Path>, work: &Path, stamp: u128, _app: &str) -> Result<(), String> {
    let f = work.join(format!("claude-{stamp}.sh"));
    write_exec(&f, &script(dir, prompt))?;
    open_linux_term(&f, std::env::var("TERMINAL").ok().as_deref(), |term, args, f| {
        Command::new(term).args(args).arg(f).spawn().is_ok()
    })
}

/// `$TERMINAL` → LINUX_TERMS 순으로 PATH 에 있는 첫 터미널에 `f` 를 넘겨 띄운다.
/// `run` 은 실제로 띄우는 부분 (시험에서 바꿔 끼운다).
#[cfg(any(test, all(unix, not(target_os = "macos"))))]
fn open_linux_term(
    f: &Path,
    user: Option<&str>,
    mut run: impl FnMut(&str, &[&str], &Path) -> bool,
) -> Result<(), String> {
    let mut cands: Vec<(&str, &[&str])> = Vec::new();
    if let Some(t) = user.map(str::trim).filter(|t| !t.is_empty()) {
        cands.push((t, &["-e"]));
    }
    cands.extend(LINUX_TERMS.iter().copied());
    for (term, args) in cands {
        if which(term).is_some() && run(term, args, f) {
            return Ok(());
        }
    }
    let names: Vec<&str> = LINUX_TERMS.iter().map(|(n, _)| *n).collect();
    Err(format!("터미널 프로그램을 찾지 못함 ($TERMINAL · {})", names.join(" · ")))
}

#[cfg(windows)]
fn launch(dir: &Path, prompt: Option<&Path>, _work: &Path, _stamp: u128, _app: &str) -> Result<(), String> {
    // PowerShell: 작은따옴표 안의 ' 는 '' 로
    let q = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "''"));
    let cmd = match prompt {
        Some(p) => format!("claude (Get-Content -Raw -Encoding UTF8 {})", q(p)),
        None => "claude".to_string(),
    };
    let ps_exe = powershell();
    let wt = Command::new("wt").arg("-d").arg(dir).args([ps_exe, "-NoExit", "-Command", cmd.as_str()]).spawn();
    if wt.is_ok() {
        return Ok(());
    }
    let ps = format!("Set-Location {}; {cmd}", q(dir));
    Command::new("cmd")
        .args(["/c", "start", "", ps_exe, "-NoExit", "-Command", ps.as_str()])
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("터미널을 열지 못함: {e}"))
}

#[cfg(unix)]
fn write_exec(f: &Path, s: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(f, s).map_err(|e| format!("{}: {e}", f.display()))?;
    std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o700)).map_err(|e| format!("{}: {e}", f.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_finds_programs() {
        let sh = if cfg!(windows) { "cmd" } else { "sh" };
        assert!(which(sh).is_some());
        assert!(which("mono42-no-such-program").is_none());
    }

    /// $TERMINAL 이 먼저, 없는 프로그램은 건너뛴다, 다 없으면 오류.
    #[test]
    fn linux_term_order() {
        let f = Path::new("/tmp/x.sh");
        let mut tried = Vec::new();
        // sh 는 어디나 있다 → $TERMINAL=sh 를 먼저 -e 로
        let r = open_linux_term(f, Some(" sh "), |t, a, _| {
            tried.push(format!("{t} {}", a.join(" ")));
            true
        });
        assert!(r.is_ok());
        assert_eq!(tried, ["sh -e"]);
        // 없는 $TERMINAL 은 건너뛰고, 띄우기가 다 실패하면 오류
        let mut tried = Vec::new();
        let r = open_linux_term(f, Some("mono42-no-such-term"), |t, _, _| {
            tried.push(t.to_string());
            false
        });
        assert!(r.is_err());
        assert!(!tried.contains(&"mono42-no-such-term".to_string()));
    }

    #[test]
    fn linux_terms_unique() {
        let mut names: Vec<&str> = LINUX_TERMS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names.first(), Some(&"x-terminal-emulator"));
        assert_eq!(names.last(), Some(&"xterm"));
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LINUX_TERMS.len());
    }

    /// 스크립트를 bash 로 실제 돌려 본다: 가짜 claude 가 받은 폴더 · 인자를 적는다.
    /// 폴더 이름의 따옴표 · 띄어쓰기, 요청의 따옴표 · 줄바꿈 · 한글이 그대로 가는지.
    #[cfg(unix)]
    #[test]
    fn script_runs_claude_in_dir_with_prompt() {
        let base = std::env::temp_dir().join(format!("mono42-term-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("it's my game");
        let bin = base.join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let out = base.join("out.txt");
        write_exec(
            &bin.join("claude"),
            &format!(
                "#!/bin/bash\n{{ pwd; printf '%s' \"$1\"; echo; echo \"argc=$#\"; }} > {}\n",
                sq(&out.display().to_string())
            ),
        )
        .unwrap();
        let prompt = base.join("p.txt");
        std::fs::write(&prompt, "우주 고양이 \"냥\" 게임\n엔딩은 'happy'").unwrap();
        // 마지막 exec 셸 대신 바로 끝나게: SHELL=/usr/bin/true
        let st = Command::new("bash")
            .arg("-c")
            .arg(script(&dir, Some(&prompt)))
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("SHELL", "/usr/bin/true")
            .env("TERM", "dumb")
            .output()
            .unwrap();
        assert!(st.status.success(), "{st:?}");
        let got = std::fs::read_to_string(&out).unwrap();
        // pwd 는 /var/… , 경로 정규화는 /private/var/… (macOS) — 끝 이름으로 본다
        assert!(got.lines().next().unwrap().ends_with("/it's my game"), "{got}");
        assert!(got.contains("우주 고양이 \"냥\" 게임\n엔딩은 'happy'"), "{got}");
        assert!(got.contains("argc=1"), "{got}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
