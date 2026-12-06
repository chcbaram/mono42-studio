//! `/runtime` 의 C 소스(펌웨어와 같은 한 벌)와 Lua 5.4 원본을 정적 라이브러리로 빌드해 링크한다.

use std::path::{Path, PathBuf};


fn c_files(dir: &Path, skip: &[&str]) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .filter(|p| !skip.iter().any(|s| p.file_name().is_some_and(|n| n == *s)))
        .collect();
    files.sort();
    files
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
    let lua = root.join("lua/src");
    let src = root.join("src");

    // Lua: 쓰지 않는 파일은 폴더에서 뺐으니 모두 빌드한다 (펌웨어 GLOB 과 같게). 경고는 끈다 (고치지 않는 남의 코드)
    let lua_files = c_files(&lua, &[]);
    cc::Build::new().files(&lua_files).include(&lua).warnings(false).compile("m42lua");

    // 런타임
    let files = c_files(&src, &[]);
    cc::Build::new()
        .include(root.join("include"))
        .include(&lua)
        .files(&files)
        .warnings(true)
        .std("c11")
        .compile("mono42runtime");

    for p in [root.join("include"), src.clone(), lua.clone()] {
        println!("cargo:rerun-if-changed={}", p.display());
    }
    for f in files.iter().chain(&lua_files) {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    println!("cargo:rerun-if-changed={}", src.join("m42_font_data.h").display());
}
