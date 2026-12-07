# 주크박스 — 설계

MIDI 파일 재생 예제. `snd.midi(file, { loop, tempo })` 로 `songs/` 의 표준 MIDI 파일을 내장 악기 (8 음 동시) 로 연주한다.

## 조작

| 입력 | 하는 일 |
|---|---|
| ↑ ↓ · 곡 톡 | 곡 고르기 (톡은 바로 재생 / 멈춤) |
| A | 고른 곡 재생 / 멈춤 |
| B | 멈춤 |
| ← → · 아래 소리 막대 톡 · 끌기 | 소리 크기 0 ~ 10 (`snd.volume`, 0 = 끔). `save` 에 남아 다음에 열어도 그대로 (처음 8) |
| 아래 「빠르기」 톡 | 0.5 · 0.75 · 1 · 1.25 · 1.5 · 2 배 차례로 (재생 중이면 처음부터 다시) |
| 아래 「반복」 톡 | 한 곡 반복. 끄면 곡이 끝날 때 다음 곡으로 |

- 지난 시간은 `snd.midi_time()`, 곡 길이는 `snd.midi` 가 돌려준 값 (1 배 기준) 을 빠르기로 나눈다.
- 끝남은 `snd.busy("midi")` 로 안다.

## 내 곡 넣기

1. `.mid` 파일 (형식 0 · 1, 트랙 16 개까지) 을 `songs/` 에 둔다.
2. `main.lua` 위쪽 `SONGS` 에 `{ file = "songs/내곡.mid", title = "제목", by = "작곡" }` 한 줄.

동시에 나는 음은 8 개 — 그보다 많은 화음은 오래된 음부터 끊긴다.

## 곡 출처 (모두 Public Domain)

[Mutopia Project](https://www.mutopiaproject.org) 의 악보에서 만든 MIDI. 각 곡 페이지에 License: Public Domain.

| 파일 | 곡 | Mutopia 번호 · 원본 |
|---|---|---|
| `songs/fur_elise.mid` | 베토벤 「엘리제를 위하여」 WoO 59 | 931 · https://www.mutopiaproject.org/ftp/BeethovenLv/WoO59/fur_Elise_WoO59/fur_Elise_WoO59.mid |
| `songs/entertainer.mid` | 조플린 「The Entertainer」 | 263 · https://www.mutopiaproject.org/ftp/JoplinS/entertainer/entertainer.mid |
| `songs/gymnopedie1.mid` | 사티 「짐노페디 1번」 | 37 · https://www.mutopiaproject.org/ftp/SatieE/gymnopedie_1/gymnopedie_1.mid |
| `songs/minuet.mid` | 바흐 「미뉴에트 G장조」 BWV Anh. 114 (안나 막달레나 노트) | 75 · https://www.mutopiaproject.org/ftp/BachJS/BWVAnh114/anna-magdalena-04/anna-magdalena-04.mid |
| `songs/ode.mid` | 베토벤 「환희의 송가」 | 528 · https://www.mutopiaproject.org/ftp/BeethovenLv/ode/ode.mid |
