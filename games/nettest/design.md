# 둘이 별 줍기

2인용 `net` 을 시험하는 아주 작은 게임 (docs/15-net.md). 게임으로 재미있게 만든 것이 아니라 **어긋나기 쉬운 것을 일부러 다 쓴다.**

- 제목에서 A = 2인용 (Studio 에서는 두 번째 창이 뜬다). 화살표로 움직이고 별을 먼저 줍는다. A 를 누르면 튀어 나간다.
- SELECT 를 1 초 누르면 끝낸다. 점수를 `net.stop` 으로 넘겨 1인용 제목에서 보이고 최고 점수를 저장한다.
- 쓰는 것: `rnd` · `math.random` · `pairs` · `table.sort` (같은 값) · `sin` · 표를 만들고 버리기 · 화면마다 다른 카메라와 `draw()` 안의 `rnd()` (먼지).

## 시험

```bash
cargo run -- run games/nettest --link random:2 --press random:1 --frames 100000 --data test
```

`--data` 에 넣는 말: `test` = SELECT 로 끝내지 않음 · `fault=N` = N 프레임에 손님 쪽 자리만 1 px 바꿈 (맞추기 시험) · `every=N` = N 프레임마다 · `nosave` = `net_save` 없음.
