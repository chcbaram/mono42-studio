//! 편집기 Lua 문법 색 (자세한 것: `docs/03-studio.md` "편집기").
//!
//! 작은 Lua 5.4 토크나이저 → egui `LayoutJob`. 큰 라이브러리(syntect) 없이.
//! MONO42 API 함수 이름은 런타임 C 소스(`m42_lua.c` 의 `api[]` 표)에서 읽는다 → API 가 늘면 저절로 따라온다.

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontId};
use std::ops::Range;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Keyword,
    /// `true` `false` `nil`
    Const,
    Number,
    Str,
    Comment,
    /// MONO42 API (`spr` `btnp` …)
    Api,
    /// Lua 기본 함수 · 표준 라이브러리 (`print` `math` …)
    Std,
}

const KEYWORDS: &[&str] = &[
    "and", "break", "do", "else", "elseif", "end", "for", "function", "goto", "if", "in", "local", "not", "or",
    "repeat", "return", "then", "until", "while",
];
const CONSTS: &[&str] = &["true", "false", "nil"];
/// 기기에 여는 라이브러리 (base · string · table · math · utf8 · coroutine) + `require` · `self`.
const STD: &[&str] = &[
    "assert",
    "collectgarbage",
    "error",
    "getmetatable",
    "ipairs",
    "next",
    "pairs",
    "pcall",
    "print",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "require",
    "select",
    "setmetatable",
    "tonumber",
    "tostring",
    "type",
    "xpcall",
    "string",
    "table",
    "math",
    "utf8",
    "coroutine",
    "self",
    "_G",
    "_ENV",
];

/// 런타임 `api[]` 표의 함수 이름.
fn api_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let src: &'static str = include_str!("../../../runtime/src/m42_lua.c");
        let Some(a) = src.find("static const luaL_Reg api[]") else { return Vec::new() };
        let t = &src[a..];
        let t = &t[..t.find("};").unwrap_or(t.len())];
        let mut v: Vec<&str> = t.split("{ \"").skip(1).filter_map(|s| s.find('"').map(|e| &s[..e])).collect();
        v.extend(["save", "map", "ui", "snd", "net"]); // 표 (save.set · map.new · ui.dialog · snd.play …)
        v
    })
}

/// 색.
pub struct Colors {
    pub normal: Color32,
    keyword: Color32,
    konst: Color32,
    number: Color32,
    string: Color32,
    comment: Color32,
    api: Color32,
    std: Color32,
}

impl Colors {
    /// VS Code 기본 테마와 비슷한 색. `fg` 는 팔레트 본문 글자.
    pub fn new(dark: bool, fg: Color32) -> Self {
        let c = Color32::from_rgb;
        if dark {
            Colors {
                normal: fg,
                keyword: c(197, 134, 192),
                konst: c(86, 156, 214),
                number: c(181, 206, 168),
                string: c(206, 145, 120),
                comment: c(106, 153, 85),
                api: c(220, 220, 170),
                std: c(78, 201, 176),
            }
        } else {
            Colors {
                normal: fg,
                keyword: c(175, 0, 219),
                konst: c(0, 0, 255),
                number: c(9, 134, 88),
                string: c(163, 21, 21),
                comment: c(0, 128, 0),
                api: c(121, 94, 38),
                std: c(38, 127, 153),
            }
        }
    }

    fn of(&self, k: Kind) -> Color32 {
        match k {
            Kind::Normal => self.normal,
            Kind::Keyword => self.keyword,
            Kind::Const => self.konst,
            Kind::Number => self.number,
            Kind::Str => self.string,
            Kind::Comment => self.comment,
            Kind::Api => self.api,
            Kind::Std => self.std,
        }
    }
}

/// `[` `=`* `[` 이면 `=` 개수.
fn long_open(b: &[u8], i: usize) -> Option<usize> {
    if b.get(i) != Some(&b'[') {
        return None;
    }
    let mut j = i + 1;
    while b.get(j) == Some(&b'=') {
        j += 1;
    }
    (b.get(j) == Some(&b'[')).then_some(j - i - 1)
}

/// `]` `=`×level `]` 뒤 위치 (없으면 끝).
fn long_close(b: &[u8], from: usize, level: usize) -> usize {
    let mut i = from;
    while i < b.len() {
        if b[i] == b']' {
            let mut j = i + 1;
            while j < b.len() && b[j] == b'=' {
                j += 1;
            }
            if j - i - 1 == level && b.get(j) == Some(&b']') {
                return j + 1;
            }
        }
        i += 1;
    }
    b.len()
}

/// 글을 조각(바이트 범위 · 종류)으로. 이어진 같은 종류는 합친다. 범위는 항상 글자 경계.
pub fn tokens(text: &str) -> Vec<(Range<usize>, Kind)> {
    let b = text.as_bytes();
    let api = api_names();
    let mut out: Vec<(Range<usize>, Kind)> = Vec::new();
    let mut push = |r: Range<usize>, k: Kind| {
        if r.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, lk)) if *lk == k && last.end == r.start => last.end = r.end,
            _ => out.push((r, k)),
        }
    };
    // 바로 앞 · 그 앞의 빈칸 아닌 글자 (`.` `:` 뒤 이름은 필드라 색칠 안 함, 이어 붙이기 `..` 는 빼고)
    let (mut prev, mut prev2) = (0u8, 0u8);
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let start = i;
        let kind;
        if c == b'-' && b.get(i + 1) == Some(&b'-') {
            // 주석: --[[ … ]] 또는 줄 끝까지
            i = match long_open(b, i + 2) {
                Some(lv) => long_close(b, i + 4 + lv, lv),
                None => text[i..].find('\n').map_or(b.len(), |n| i + n),
            };
            kind = Kind::Comment;
        } else if c == b'"' || c == b'\'' {
            i += 1;
            while i < b.len() && b[i] != c && b[i] != b'\n' {
                i += if b[i] == b'\\' { 2 } else { 1 };
            }
            i = (i + 1).min(b.len());
            kind = Kind::Str;
        } else if let Some(lv) = long_open(b, i) {
            i = long_close(b, i + 2 + lv, lv);
            kind = Kind::Str;
        } else if c.is_ascii_digit() || (c == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit)) {
            let hex = c == b'0' && matches!(b.get(i + 1), Some(b'x' | b'X'));
            if hex {
                i += 2;
            }
            while i < b.len() {
                let d = b[i];
                let exp = if hex { matches!(d, b'p' | b'P') } else { matches!(d, b'e' | b'E') };
                if exp && matches!(b.get(i + 1), Some(b'+' | b'-')) {
                    i += 2;
                } else if d.is_ascii_alphanumeric() || d == b'.' {
                    i += 1;
                } else {
                    break;
                }
            }
            kind = Kind::Number;
        } else if c.is_ascii_alphabetic() || c == b'_' {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let w = &text[start..i];
            let field = prev == b':' || (prev == b'.' && prev2 != b'.');
            kind = if KEYWORDS.contains(&w) {
                Kind::Keyword
            } else if CONSTS.contains(&w) {
                Kind::Const
            } else if field {
                Kind::Normal
            } else if api.contains(&w) {
                Kind::Api
            } else if STD.contains(&w) {
                Kind::Std
            } else {
                Kind::Normal
            };
        } else {
            // 그 밖의 한 글자 (UTF-8 이면 글자 하나 통째로)
            i += text[i..].chars().next().map_or(1, char::len_utf8);
            kind = Kind::Normal;
        }
        push(start..i, kind);
        for &x in b[start..i].iter().filter(|x| !x.is_ascii_whitespace()) {
            (prev2, prev) = (prev, x);
        }
    }
    out
}

/// 색칠한 레이아웃.
pub fn lua_job(text: &str, font: FontId, colors: &Colors, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (r, k) in tokens(text) {
        job.append(&text[r], 0.0, TextFormat::simple(font.clone(), colors.of(k)));
    }
    job.wrap.max_width = wrap_width;
    job
}

/// 오류 · 기록 줄에서 첫 소스 위치 `이름.lua:줄` → (파일, 줄 번호 1부터).
/// 런타임 오류(`main.lua:199: attempt …`), 스택 추적(`\tmain.lua:61: in function …`), 다른 파일 문법 오류(`bad.lua:3: …`).
pub fn lua_location(s: &str) -> Option<(String, usize)> {
    let b = s.as_bytes();
    let name_ch = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'/' | b'-');
    let mut from = 0;
    while let Some(k) = s[from..].find(".lua:") {
        let dot = from + k;
        let mut a = dot;
        while a > 0 && name_ch(b[a - 1]) {
            a -= 1;
        }
        let digits_at = dot + 5;
        let mut e = digits_at;
        while e < b.len() && b[e].is_ascii_digit() {
            e += 1;
        }
        if a < dot && e > digits_at {
            if let Ok(line) = s[digits_at..e].parse::<usize>() {
                let name = s[a..digits_at - 1].trim_start_matches("./");
                if line > 0 && !name.starts_with(".lua") {
                    return Some((name.to_string(), line));
                }
            }
        }
        from = dot + 5;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations() {
        let l = |s| lua_location(s);
        assert_eq!(l("update(): main.lua:199: attempt to index a nil value"), Some(("main.lua".into(), 199)));
        assert_eq!(l("\tmain.lua:61: in function 'update'"), Some(("main.lua".into(), 61)));
        assert_eq!(l("ERROR bad.lua:3: unexpected symbol near '='"), Some(("bad.lua".into(), 3)));
        assert_eq!(l("lib/util.lua:12: x"), Some(("lib/util.lua".into(), 12)));
        assert_eq!(l("[string \"./story.lua\"]:7: x"), None); // 그런 꼴은 런타임이 안 만든다
        assert_eq!(l("./story.lua:7: x"), Some(("story.lua".into(), 7)));
        assert_eq!(l("[C]: in function 'require'"), None);
        assert_eq!(l("── load main.lua ──"), None);
        assert_eq!(l("main.lua: no line"), None);
        assert_eq!(l(".lua:3"), None);
        assert_eq!(l("main.lua:0: x"), None);
        // 앞의 것이 위치가 아니면 다음 것
        assert_eq!(l("see a.lua:x then b.lua:5:"), Some(("b.lua".into(), 5)));
    }

    /// 색이 있는 조각만 (Normal 은 뺀다).
    fn colored(s: &str) -> Vec<(&str, Kind)> {
        tokens(s).into_iter().filter(|(_, k)| *k != Kind::Normal).map(|(r, k)| (&s[r], k)).collect()
    }

    #[test]
    fn api_names_from_runtime() {
        let n = api_names();
        assert!(n.len() >= 20, "{n:?}");
        for f in ["spr", "btnp", "cls"] {
            assert!(n.contains(&f), "{f} 가 api 표에 없다: {n:?}");
        }
    }

    #[test]
    fn basic() {
        use Kind::*;
        let k = colored("local x = 0x1F + 3.5e-2 -- 메모\nif btnp(\"a\") then print(nil) end");
        assert_eq!(
            k,
            [
                ("local", Keyword),
                ("0x1F", Number),
                ("3.5e-2", Number),
                ("-- 메모", Comment),
                ("if", Keyword),
                ("btnp", Api),
                ("\"a\"", Str),
                ("then", Keyword),
                ("print", Api), // 런타임이 print 를 바꿔 끼운다 (api 표에 있음)
                ("nil", Const),
                ("end", Keyword),
            ]
        );
    }

    #[test]
    fn long_strings_and_comments() {
        use Kind::*;
        let s = "--[==[ a ]] b ]==] x = [[줄\n둘]] y = 'it\\'s'";
        let k = colored(s);
        assert_eq!(k[0], ("--[==[ a ]] b ]==]", Comment));
        assert!(k.contains(&("[[줄\n둘]]", Str)), "{k:?}");
        assert!(k.contains(&("'it\\'s'", Str)), "{k:?}");
    }

    #[test]
    fn fields_are_not_api() {
        use Kind::*;
        let k = colored("p.spr = math.floor(1) obj:cls()");
        assert!(k.contains(&("math", Std)), "{k:?}");
        assert!(!k.iter().any(|(t, kk)| t.contains("spr") && *kk == Api), "{k:?}");
        assert!(!k.iter().any(|(t, kk)| t.contains("cls") && *kk == Api), "{k:?}");
        // 문자열 이어 붙이기 `..` 뒤 이름은 필드가 아니다
        let k = colored("s = \"a\" .. spr");
        assert!(k.contains(&("spr", Api)), "{k:?}");
    }

    /// 아무 글이나 넣어도 범위가 글자 경계 · 빈틈 없이 이어진다.
    #[test]
    fn covers_everything() {
        for s in ["", "한글만", "\"끝 안 남", "--[[ 끝 안 남", "[==[", "a.b:c..d", "1..2", "x=--\n'\\", "é🙂 = 3"]
        {
            let t = tokens(s);
            let mut at = 0;
            for (r, _) in &t {
                assert_eq!(r.start, at, "{s:?} {t:?}");
                assert!(s.is_char_boundary(r.end), "{s:?} {t:?}");
                at = r.end;
            }
            assert_eq!(at, s.len(), "{s:?}");
        }
    }
}
