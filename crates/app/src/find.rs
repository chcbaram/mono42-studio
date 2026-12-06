//! 편집기 찾기 · 바꾸기 (⌘F · ⌘⌥F). 글자 찾기만 (정규식 없음). 03 문서.

use std::ops::Range;

/// 찾기 조건.
#[derive(Clone, Default)]
pub struct Query {
    pub text: String,
    /// 대 · 소문자를 가린다 (`Aa`).
    pub case: bool,
    /// 낱말 전체만 (`ab` 가 `abc` 안에서는 안 걸림).
    pub word: bool,
}

/// `text` 에서 겹치지 않게 찾은 곳들 (바이트 범위, 앞에서부터).
pub fn find_all(text: &str, q: &Query) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    if q.text.is_empty() {
        return out;
    }
    let mut i = 0;
    while i < text.len() {
        if let Some(len) = match_at(&text[i..], &q.text, q.case) {
            let r = i..i + len;
            if !q.word || word_bounded(text, &r) {
                i = r.end;
                out.push(r);
                continue;
            }
        }
        i += text[i..].chars().next().map_or(1, char::len_utf8);
    }
    out
}

/// `s` 가 `q` 로 시작하면 `s` 에서 그만큼의 바이트 길이.
fn match_at(s: &str, q: &str, case: bool) -> Option<usize> {
    if case {
        return s.starts_with(q).then_some(q.len());
    }
    let mut it = s.char_indices();
    for qc in q.chars() {
        let (_, c) = it.next()?;
        if c != qc && !c.to_lowercase().eq(qc.to_lowercase()) {
            return None;
        }
    }
    Some(it.next().map_or(s.len(), |(j, _)| j))
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn word_bounded(text: &str, r: &Range<usize>) -> bool {
    let before = text[..r.start].chars().next_back().is_none_or(|c| !is_word(c));
    let after = text[r.end..].chars().next().is_none_or(|c| !is_word(c));
    before && after
}

/// 바이트 범위들(앞에서부터) → 글자 번호 범위들 (egui 커서는 글자 번호). 한 번 훑는다.
pub fn to_chars(text: &str, ranges: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut out = Vec::with_capacity(ranges.len());
    let (mut byte, mut ch) = (0, 0);
    let mut at = |b: usize| {
        ch += text[byte..b].chars().count();
        byte = b;
        ch
    };
    for r in ranges {
        let s = at(r.start);
        let e = at(r.end);
        out.push(s..e);
    }
    out
}

/// 모두 바꾸기: 새 글과 바꾼 수.
pub fn replace_all(text: &str, q: &Query, with: &str) -> (String, usize) {
    let found = find_all(text, q);
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for r in &found {
        out.push_str(&text[last..r.start]);
        out.push_str(with);
        last = r.end;
    }
    out.push_str(&text[last..]);
    (out, found.len())
}

/// 글자 번호 `at` 에서 시작하거나 그 뒤의 첫 찾은 곳 (없으면 처음으로 돌아가 0). 비었으면 None.
pub fn first_from(chars: &[Range<usize>], at: usize) -> Option<usize> {
    if chars.is_empty() {
        return None;
    }
    Some(chars.iter().position(|r| r.start >= at).unwrap_or(0))
}

/// 한 줄 글로 바꿔 찾기 칸에 넣을 만한 고른 글 (여러 줄 · 빈 글이면 None).
pub fn seed(sel: &str) -> Option<String> {
    (!sel.is_empty() && !sel.contains('\n')).then(|| sel.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(t: &str, case: bool, word: bool) -> Query {
        Query { text: t.into(), case, word }
    }

    #[test]
    fn finds() {
        let s = "spr(1) Spr(2) spr_x sprite";
        assert_eq!(find_all(s, &q("spr", true, false)).len(), 3);
        assert_eq!(find_all(s, &q("spr", false, false)).len(), 4);
        assert_eq!(find_all(s, &q("spr", false, true)), vec![0..3, 7..10]);
        assert!(find_all(s, &q("", false, false)).is_empty());
        // 겹치지 않게
        assert_eq!(find_all("aaaa", &q("aa", true, false)), vec![0..2, 2..4]);
    }

    #[test]
    fn hangul_and_chars() {
        let s = "-- 점수 올리기\nscore = 점수 + 1 -- 점수";
        let b = find_all(s, &q("점수", true, true));
        assert_eq!(b.len(), 3);
        let c = to_chars(s, &b);
        assert_eq!(c[0], 3..5);
        let chars: Vec<char> = s.chars().collect();
        for r in &c {
            assert_eq!(chars[r.clone()].iter().collect::<String>(), "점수");
        }
        // 한글 앞뒤도 낱말 경계로 본다
        assert!(find_all("점수판", &q("점수", true, true)).is_empty());
    }

    #[test]
    fn replaces() {
        let (t, n) = replace_all("a.x = a.y + A", &q("a", false, true), "self");
        assert_eq!((t.as_str(), n), ("self.x = self.y + self", 3));
        let (t, n) = replace_all("aaa", &q("a", true, false), "aa");
        assert_eq!((t.as_str(), n), ("aaaaaa", 3));
        let (t, n) = replace_all("abc", &q("z", true, false), "y");
        assert_eq!((t.as_str(), n), ("abc", 0));
    }

    #[test]
    fn next_from_and_seed() {
        let c = vec![2..4, 10..12];
        assert_eq!(first_from(&c, 0), Some(0));
        assert_eq!(first_from(&c, 3), Some(1));
        assert_eq!(first_from(&c, 11), Some(0));
        assert_eq!(first_from(&[], 0), None);
        assert_eq!(seed("spr"), Some("spr".into()));
        assert_eq!(seed("a\nb"), None);
        assert_eq!(seed(""), None);
    }
}
