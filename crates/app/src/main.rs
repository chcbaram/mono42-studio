//! MONO42 Studio — MONO42 게임을 만들고, 시뮬레이터로 돌려 보고, 기기에 넣고, 관리하는 데스크톱 앱.

// Windows 릴리스: 두 번 눌러 열 때 콘솔 창이 같이 뜨지 않게.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod dev;
mod icon;
mod shell;
mod sim;
mod theme;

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
    // `mono42-studio icon DIR`: 배포용 아이콘 파일(PNG · .icns · .ico)을 쓴다
    let args: Vec<String> = std::env::args().collect();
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
