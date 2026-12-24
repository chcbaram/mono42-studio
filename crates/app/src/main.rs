//! MONO42 Studio — MONO42 게임을 만들고, 시뮬레이터로 돌려 보고, 기기에 넣고, 관리하는 데스크톱 앱.

// Windows 릴리스: 두 번 눌러 열 때 콘솔 창이 같이 뜨지 않게.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod audio;
mod ble;
mod cli;
mod dev;
mod conn;
mod devfiles;
mod device;
mod gamefile;
mod games_ui;
mod devspeed;
mod find;
mod gamepad;
mod highlight;
mod icon;
mod info_ui;
mod link;
mod perf;
mod mcp_tools;
mod net;
mod project;
mod release;
mod setup;
mod setup_ui;
mod shell;
mod sim;
mod term;
mod terminal;
mod theme;
mod update_ui;

/// Windows GUI 프로그램은 콘솔이 없다: 터미널에서 실행했으면 그 콘솔에 붙인다 (`icon` 의 출력이 보이게).
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    // `mono42-studio font IN.bdf OUT.m42f [--set ko|ascii|all] [--chars FILE...]`: 글꼴 변환 (docs/05-fonts.md)
    if args.get(1).is_some_and(|a| a == "font") {
        attach_console();
        match font_cmd(&args[2..]) {
            Ok(msg) => println!("{msg}"),
            Err(e) => {
                eprintln!("font: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    // `mono42-studio new DIR` · `run DIR`: 프로젝트 만들기 · 창 없이 돌리기 (docs/06-projects.md)
    match args.get(1).map(String::as_str) {
        Some("new") => {
            attach_console();
            match cli::new_cmd(&args[2..]) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("new: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        // stdio MCP 서버 (Claude Code 가 .mcp.json 으로 켠다). stdout 은 JSON-RPC 만.
        Some("mcp") => {
            attach_console();
            if let Err(e) = mcp_tools::serve() {
                eprintln!("mcp: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        // `mono42-studio device info | check | update [--fw FILE] [--fonts FILE] [--full]`: USB 로 기기에 보내기 (docs/14-device-update.md)
        Some("device") => {
            attach_console();
            match device::cli(&args[2..]) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("device: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        // `mono42-studio asset OUT.bin [FONT.m42f ...] [--ver N] [--tag T]`: 글꼴 자산 M42A 만들기 (파일이 없으면 내장 글꼴)
        Some("asset") => {
            attach_console();
            match device::asset_cli(&args[2..]) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("asset: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        // `mono42-studio export DIR [OUT.m42game] [--with-save]` · `import FILE [PARENT]`: 게임 한 파일로 묶기 · 풀기 (docs/06-projects.md)
        Some(cmd @ ("export" | "import")) => {
            attach_console();
            match gamefile::cli(cmd, &args[2..]) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("{cmd}: {e}");
                    std::process::exit(1);
                }
            }
            return Ok(());
        }
        // `mono42-studio peer PORT`: 2인용의 두 번째 시뮬레이터 (net.rs 가 띄운다)
        Some("peer") => {
            if let Err(e) = net::peer_cmd(&args[2..]) {
                eprintln!("peer: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        Some("run") => {
            attach_console();
            match cli::run_cmd(&args[2..]) {
                Ok((out, ok)) => {
                    print!("{out}");
                    std::process::exit(if ok { 0 } else { 1 });
                }
                Err(e) => {
                    eprintln!("run: {e}");
                    std::process::exit(2);
                }
            }
        }
        _ => {}
    }
    // `mono42-studio icon DIR`: 배포용 아이콘 파일(PNG · .icns · .ico)을 쓴다
    if args.get(1).is_some_and(|a| a == "icon") {
        attach_console();
        let dir = args.get(2).map_or_else(|| std::path::PathBuf::from("."), std::path::PathBuf::from);
        match icon::write_files(&dir) {
            Ok(()) => println!("wrote {}", dir.display()),
            Err(e) => {
                eprintln!("icon: {e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(concat!("MONO42 Studio v", env!("CARGO_PKG_VERSION")))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([900.0, 560.0])
            // 창 · Dock · 작업 표시줄 아이콘 (코드로 그린다: icon.rs)
            .with_icon(eframe::egui::IconData { rgba: icon::rgba(256), width: 256, height: 256 }),
        // 개발용 캡처 때는 창 크기를 저장하지 않는다
        persist_window: std::env::var_os("MONO42_SCREENSHOT").is_none(),
        ..Default::default()
    };
    eframe::run_native("mono42-studio", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

/// `font IN.bdf OUT.m42f [--set NAME] [--chars FILE...]`. `--chars` 가 있으면 그 파일들에 쓰인 글자 + ASCII 만.
fn font_cmd(args: &[String]) -> Result<String, String> {
    use mono42_assets::{bdf, m42f, ranges};
    const USAGE: &str = "usage: font IN.bdf OUT.m42f [--set ko|ascii|all] [--chars FILE...]";
    let (input, output) = match args {
        [i, o, ..] if !i.starts_with("--") && !o.starts_with("--") => (i, o),
        _ => return Err(USAGE.into()),
    };
    let mut set = "ko".to_string();
    let mut char_files = Vec::new();
    let mut it = args[2..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--set" => set = it.next().ok_or(USAGE)?.clone(),
            "--chars" => char_files.extend(it.by_ref().cloned()),
            _ => return Err(format!("unknown option {a}\n{USAGE}")),
        }
    }
    let text = std::fs::read_to_string(input).map_err(|e| format!("{input}: {e}"))?;
    let font = bdf::parse(&text)?;
    let bytes = if char_files.is_empty() {
        let r = ranges::preset(&set).ok_or_else(|| format!("unknown set {set} (ko, ascii, all)"))?;
        m42f::write(&font, |c| ranges::in_ranges(c, &r))?
    } else {
        let texts: Result<Vec<String>, String> =
            char_files.iter().map(|f| std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))).collect();
        let used = ranges::chars_in(&texts?);
        m42f::write(&font, |c| used.contains(&c))?
    };
    std::fs::write(output, &bytes).map_err(|e| format!("{output}: {e}"))?;
    let n = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    Ok(format!("wrote {output}: {n} glyphs, {} bytes", bytes.len()))
}
