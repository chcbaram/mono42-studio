//! 글꼴에 넣을 글자 고르기: 이름 붙인 범위 묶음, 또는 텍스트 파일에 실제로 쓰인 글자.

use std::collections::BTreeSet;

/// 이름 붙인 범위 묶음. `ascii` · `ko` · `all`.
pub fn preset(name: &str) -> Option<Vec<(u32, u32)>> {
    const ASCII: (u32, u32) = (0x20, 0x7E);
    match name {
        "ascii" => Some(vec![ASCII]),
        // 한국어 게임에 필요한 것: 영문 · 문장 부호 · 화살표 · 상자 그리기 · 도형 · 기호 · 한글 자모 · 한글 음절 · 전각
        "ko" => Some(vec![
            ASCII,
            (0xA0, 0xFF),     // 라틴-1 기호 (© · × 등)
            (0x2010, 0x206F), // 문장 부호 (… “ ” 등)
            (0x2190, 0x21FF), // 화살표
            (0x2460, 0x24FF), // 동그라미 숫자
            (0x2500, 0x257F), // 상자 그리기
            (0x2580, 0x25FF), // 블록 · 도형 (■ ● ▲ 등)
            (0x2600, 0x26FF), // 기호 (★ ♥ 등)
            (0x3000, 0x303F), // CJK 문장 부호 (「」 등)
            (0x3130, 0x318F), // 한글 호환 자모 (ㄱ ㅏ)
            (0xAC00, 0xD7A3), // 한글 음절 11,172자
            (0xFF00, 0xFFEF), // 전각 영숫자 · 기호
        ]),
        "all" => Some(vec![(0, u32::MAX)]),
        _ => None,
    }
}

/// 텍스트에 쓰인 글자 (줄바꿈 등 제어 문자는 뺀다). ASCII 는 늘 넣는다 (숫자 · 점수 출력).
pub fn chars_in(texts: &[String]) -> BTreeSet<u32> {
    let mut set: BTreeSet<u32> = (0x20..=0x7E).collect();
    for t in texts {
        set.extend(t.chars().filter(|c| !c.is_control()).map(|c| c as u32));
    }
    set
}

pub fn in_ranges(cp: u32, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().any(|&(a, b)| cp >= a && cp <= b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ko_has_hangul_not_kana() {
        let r = preset("ko").unwrap();
        assert!(in_ranges('한' as u32, &r) && in_ranges('A' as u32, &r) && in_ranges('★' as u32, &r));
        assert!(!in_ranges('あ' as u32, &r) && !in_ranges('漢' as u32, &r));
    }

    #[test]
    fn chars_in_text_plus_ascii() {
        let s = chars_in(&["안녕\n하세요!".to_string()]);
        assert!(s.contains(&('녕' as u32)) && s.contains(&('A' as u32)) && !s.contains(&10));
        assert_eq!(s.len(), 95 + 5);
    }
}
