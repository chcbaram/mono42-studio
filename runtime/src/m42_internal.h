/*
 * m42_lua.c 가 부르는 Lua 확장 모듈들 (save · map · ui · snd) — 런타임 안에서만 쓰는 헤더.
 */
#ifndef M42_INTERNAL_H_
#define M42_INTERNAL_H_

#include "m42.h"

#include "lua.h"

/* ── 빠른 그리기 (m42_fb.c) ── 글자 · 스프라이트가 바이트 단위로 쓴다 */
/* 색 c 의 y 줄 무늬 한 바이트 (화면 바이트 경계 기준, MSB = 왼쪽). (ax, ay) = 회색 무늬 원점. */
uint8_t m42_fb_pat(int c, int y, int ax, int ay);
/* 가로 [x0, x1] 를 무늬 pat 으로 (화면 밖은 자른다). */
void    m42_fb_span(int x0, int x1, int y, uint8_t pat);
/* (x, y) 부터 w 픽셀: bits (MSB 먼저) 가 1 인 자리만 pat 으로 (화면 밖은 자른다). */
void    m42_fb_bits(int x, int y, const uint8_t *bits, int w, uint8_t pat);
/* 그리기 사각형 (m42_clip, 안쪽 끝 포함) — 스프라이트가 밖 줄을 건너뛴다 */
extern int m42_clx0, m42_cly0, m42_clx1, m42_cly1;
/* 회색 무늬 기준점 (pattern_origin) — 화면 그리기 (스프라이트 빼고) 가 m42_fb_pat · ink 에 넘긴다 */
extern int m42_pat_ox, m42_pat_oy;
/* poly 채우기: 좌표 1/256 점 (Q8) 정수 길 · double 옛 길 (m42_poly 가 고른다) */
void m42_poly_fx(const int32_t *xy, int n, int c);
void m42_poly_dbl(const double *xy, int n, int c);
/* 실수 끝점 선 (아주 먼 끝점 · NaN 도 된다) */
void m42_line_d(double x0, double y0, double x1, double y1, int c);
/* 바이트 비트 순서 뒤집기 표 */
extern const uint8_t m42_rev8[256];

/* 그리기 일 세기 (m42_draw_stat). 이번 프레임 것 · 프레임 경계에서 넘기기. */
#if M42_COUNT_DRAW
extern m42_draw_stat_t m42_draw_cur;
#define M42_DRAW(field, n) (m42_draw_cur.field += (uint32_t)(n))
#else
#define M42_DRAW(field, n) ((void)0)
#endif
void m42_draw_frame_begin(void);
void m42_draw_frame_end(void);

/* ── 게임 저장 (m42_save.c) ── */
/* 새 VM 에 `save` 표를 만들고 저장 파일(M42_SAVE_FILE)을 읽는다. 파일이 깨졌으면 기록에 알리고 빈 저장으로. */
/* temp = 1: 파일을 읽지도 쓰지도 않는다 (2인용 — 저장은 기기마다 다르다). */
void m42_save_open(lua_State *l, m42_read_fn reader, void *ctx, int temp);
/* 바뀐 것이 있으면 파일로 쓴다. force = 0 이면 M42_SAVE_EVERY 프레임에 한 번까지만. 오류는 기록에 남긴다. */
void m42_save_flush(lua_State *l, int force, uint32_t frame);

/* ── 타일 맵 (m42_map.c) ── `map` 표 */
void m42_map_open(lua_State *l);

/* ── 아이소 블록 세상 (m42_iso.c) ── `iso` 표 */
void m42_iso_open(lua_State *l);

/* ── 3D 카메라 (m42_cam.c) ── `cam` 표 */
void m42_cam_open(lua_State *l);
/* 색 인자 (m42_lua.c): nil → def, 불 · 0 · 1 · gray(n) */
int  m42_opt_color(lua_State *l, int i, int def);

/* ── 대화창 · 메뉴 (m42_ui.c) ── `ui` 표 */
void m42_ui_open(lua_State *l);
/* 프레임 처음에 (update 앞). 0 = 열린 것 없음 → 게임 update() 를 부른다,
 * 1 = 대화창 · 메뉴 · ui.run 이 이번 프레임을 맡았다 → update() 를 건너뛴다,
 * -1 = 오류 (메시지가 스택 맨 위). */
int  m42_ui_frame(lua_State *l);
/* draw() 뒤에 대화창 · 메뉴를 그 위에 그린다. */
void m42_ui_draw(lua_State *l);
void m42_ui_reset(lua_State *l);

/* ── 소리 (m42_snd.c) ── `snd` 표. 채널 · 음성을 비운다 */
void m42_snd_open(lua_State *l);
/* m42_snd.c: 호스트 stream 함수로 파일 읽기 (음성 · MIDI). 읽은 바이트, 파일이 없으면 -1 */
int  m42_snd_read(const char *path, uint32_t off, void *buf, uint32_t len);
/* m42_midi.c */
void m42_midi_reset(void);
void m42_midi_sample(void);
void m42_midi_register(lua_State *l); /* snd 표가 맨 위에 있을 때 */
void m42_io_open(lua_State *l);

/* ── 기기 둘이 같이 (m42_net.c) ── `net` 표 */
void m42_net_open(lua_State *l);
int  m42_net_lockstep(void); /* 버튼 맞추기 중 (mode "input") */
void m42_net_vm_load(void);  /* 난수 씨앗을 정하는 자리 */
int  m42_net_frame_begin(lua_State *l, int fps); /* update 앞. -1 = 오류 (메시지가 스택 맨 위) */
void m42_net_frame_end(void);                    /* update 뒤, draw 앞 */

/* ── m42_btn.c ── */
void     m42_input_reset(void);
uint32_t m42_rnd_state(void);
void     m42_rnd_swap(void); /* 계산용 ↔ 그리기용 난수 (2인용) */

/* ── 둥근 막대 여러 개를 깊이에 맞춰 (m42_fb.c, v:shapes 가 쓴다) ── */
typedef struct
{
  float   x0, y0, r0, z0, x1, y1, r1, z1;  /* 화면 자리 · 반 굵기 (px) · 깊이 */
  float   dx, dy, ix, l2, il, il2, ik, dz; /* 축, 1/dx (서 있으면 0), 길이² · 1/길이 · 1/길이², px → 세상, 축을 따라 1 px 의 깊이 */
  float   k0, k1;                          /* ik / r0 · ik / r1 */
  float   sx[2], sy[2], sl[2], ey[2];      /* 바깥 접선 둘: 시작 점 · 기울기 · 끝 y */
  float   edge;
  int16_t ya, yb;
  int16_t col;
  uint8_t key, soft, seam, line; /* key = 몸 · 재질, line: 접선이 있다 (한 원이 다른 원을 덮지 않는다) */
} m42_cap_t;
/* cap[1 ~ n] 을 그린다 (n ≤ 250, 화면과 겹치는 것만: ya ≤ yb 는 그리기 사각형 안). 깊이 칸은 바뀐다. ord · act = n 바이트씩 */
void m42_caps(m42_cap_t *cap, int n, uint8_t *ord, uint8_t *act);

#endif /* M42_INTERNAL_H_ */
