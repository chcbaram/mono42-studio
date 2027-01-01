/*
 * MONO42 게임 런타임 — 공개 헤더.
 *
 * 이 폴더(runtime/)는 펌웨어(arm)와 PC 시뮬레이터(Rust 정적 링크)가 같이 쓰는 C 소스 한 벌이다.
 * 하드웨어에 닿는 부분은 여기 두지 않는다: 호스트(펌웨어 / 시뮬레이터)가
 *   - 매 프레임 버튼 상태를 넣고 (m42_btn_set)
 *   - m42_vm_frame() 을 부르고
 *   - 프레임버퍼(m42_fb)를 화면에 내보낸다.
 *
 * 인스턴스는 하나뿐이다 (전역 상태). 한 스레드에서만 부른다.
 */
#ifndef M42_H_
#define M42_H_

#include <stddef.h>
#include <stdint.h>

/* 호스트별 설정 (있으면). 펌웨어는 이 파일로 할당기(M42_REALLOC · M42_FREE)와 버퍼 크기
 * (M42_SPR_POOL_BYTES · M42_LOG_LINES · M42_HEAP_LIMIT_DEFAULT 등, 아래 #ifndef 붙은 것)를 바꾼다.
 * 시뮬레이터에는 없다 — 기본값을 쓴다. */
#if defined(__has_include)
#if __has_include("m42_config.h")
#include "m42_config.h"
#endif
#endif

#ifdef __cplusplus
extern "C" {
#endif

#define M42_API_VERSION 1

#define M42_SCREEN_W    400
#define M42_SCREEN_H    300
#define M42_FB_STRIDE   (M42_SCREEN_W / 8)
#define M42_FB_BYTES    (M42_FB_STRIDE * M42_SCREEN_H)

uint32_t m42_api_version(void);

/* ── 그리기 (m42_fb.c) ─────────────────────────────────────
 * 1비트 프레임버퍼: 한 줄 = M42_FB_STRIDE 바이트, MSB 가 왼쪽 픽셀, 비트 1 = 검정.
 * 색 c: 0 = 흰색, 1 = 검정, 또는 M42_GRAY(n) = 회색 (n: 0 흰색 .. 16 검정, Bayer 4x4 디더 17단계).
 * 회색 무늬는 화면 좌표 (무늬 원점 m42_pattern_origin, 기본 0,0) 에 고정된다 (붙은 도형끼리 이어짐). 화면 밖 좌표는 잘라낸다. */
/* 기본 프레임 빠르기: 기기 LCD (ST7305) 갱신 26.7 Hz 에 맞춘 값 (갱신마다 한 프레임) */
#define M42_FPS_DEFAULT 27
#define M42_GRAY_BASE   0x100
#define M42_GRAY_LEVELS 16
#define M42_GRAY(n)     (M42_GRAY_BASE + (n))
uint8_t *m42_fb(void);
void     m42_cls(int c);
void     m42_pset(int x, int y, int c);
/* 회색 무늬의 원점을 (ax, ay) 로 두고 점 하나 (스프라이트가 쓴다: 움직여도 무늬가 따라간다). */
void     m42_pset_at(int x, int y, int c, int ax, int ay);
int      m42_pget(int x, int y);
void     m42_line(int x0, int y0, int x1, int y1, int c);
void     m42_rect(int x, int y, int w, int h, int c, int fill);
void     m42_circ(int cx, int cy, int r, int c, int fill);
/* 다각형. xy = {x0, y0, x1, y1, …} (n 점, 소수 가능). fill 이면 픽셀 중심 (y + 0.5) 마다 변과 만나는 가장 왼쪽 ~ 오른쪽을
 * 채운다 (볼록 다각형용 — 오목하면 그 줄의 양 끝 사이를 다 채운다). 아니면 꼭짓점을 잇는 선 (소수는 버림). */
#define M42_POLY_MAX 64
void     m42_poly(const double *xy, int n, int c, int fill);
/* 굵은 선: p = {x, y, 반 굵기, …} n 점 (마디마다 굵기가 이어서 변한다). edge = 1 px 테두리 색 (-1 없음),
 * cap 비트 0 · 1 = 시작 · 끝을 둥글게 (가운데 이음매는 늘 둥글다). */
void     m42_stroke(const float *p, int n, int c, int edge, int cap);
/* 그리기 사각형: 이 안에만 그린다 (pset · line · rect · circ · poly · 글자 · 스프라이트). cls · pget 은 화면 전체.
 * m42_vm_load 가 화면 전체로 되돌린다. */
void     m42_clip(int x, int y, int w, int h);
void     m42_clip_reset(void);
/* 화면 한 장을 따로 두었다가 (15 KB 복사) 되살린다 — 움직이지 않는 배경을 한 번만 그리기. */
void     m42_screen_save(void);
void     m42_screen_load(void);
void     m42_screen_load_at(int dx, int dy); /* (dx, dy) 만큼 밀어서, 들어온 곳은 흰색 */
/* 화면 사각형 (x, y, w, h) 만 되살린다 (그 안 (px, py) = 둔 화면 (px − dx, py − dy), 밖에서 들어온 곳은 흰색). */
void     m42_screen_load_rect(int dx, int dy, int x, int y, int w, int h);
/* 회색 무늬 기준점: 화면 (x, y) 의 회색 점 = 무늬 (x − ox, y − oy). 기본 (0, 0) = 화면에 붙음. 스프라이트는 늘 자기 원점. */
void     m42_pattern_origin(int ox, int oy);
void     m42_pattern_origin_get(int *ox, int *oy);
/* 연기 · 먼지 · 안개: 부드러운 타원 덩어리 n 개의 밀도를 더해 8×8 Bayer 로 점을 찍는다 (c 색만, 나머지는 투명).
 * b = {cx, cy, rx, ry, a} × n. 점마다 밀도 = Σ a·(1 − r²)^1.2 (r² = 타원 안 거리², < 1),
 * v = min(vmax, 밀도 · (1 + jitter · 결 잡음)) 가 Bayer 문턱보다 크면 찍는다. 결 잡음 = 64×64 반복 타일 (평균 0, 표준편차 약 1). */
#define M42_FOG_MAX 256
void     m42_fog(const float *b, int n, int c, float jitter, float vmax);

/* ── 글자 (m42_font.c) ─────────────────────────────────────
 * UTF-8. 바탕은 그리지 않는다 (투명). '\n' 은 다음 줄. (x, y) 는 줄의 왼쪽 위.
 *
 * 글꼴:
 *   "default"  내장 16px: 영문 8x16, 한글 음절 16x16 조합형 (nu40dk-kit hangul). 늘 있다.
 *   그 밖      호스트가 m42_font_add 로 등록한 .m42f 덩어리 (docs/05-fonts.md). 데이터는 등록한 쪽이 계속 들고 있어야 한다
 *              (플래시 · PSRAM 에 그대로 두고 읽는다, 복사하지 않음).
 * 글꼴에 없는 글자는 '?' 로, '?' 도 없으면 빈 상자. */
#ifndef M42_FONT_MAX
#define M42_FONT_MAX       8
#endif
#define M42_FONT_NAME_MAX  15

typedef struct
{
  int c;        /* 글자 색 (0 · 1 · M42_GRAY(n)) */
  int scale;    /* 1 이상 정수 배 */
  int outline;  /* 테두리 색, -1 이면 없음. 글자 둘레 1픽셀(× scale) */
  int wrap;     /* 0 보다 크면 이 폭(px)에서 줄을 바꾼다 (띄어쓰기 자리 우선, 없으면 글자 단위) */
} m42_text_opt_t;

/* 등록. 같은 이름이면 바꾼다. 0 성공, -1 형식 오류, -2 자리 없음. */
int         m42_font_add(const char *name, const uint8_t *data, size_t len);
/* 이후 글자에 쓸 글꼴. 0 성공, -1 없는 이름 (그대로 둔다). m42_vm_load 가 "default" 로 되돌린다. */
int         m42_font_use(const char *name);
const char *m42_font_current(void);
/* 지금 글꼴의 줄 높이 (px, scale 1). */
int         m42_font_line_height(void);

/* 그리고 가장 긴 줄의 폭(px)을 돌려준다. opt 가 NULL 이면 검정 · 1배 · 테두리 없음 · 줄바꿈 없음. */
int  m42_text_ex(int x, int y, const char *s, const m42_text_opt_t *opt);
int  m42_text(int x, int y, const char *s, int c);
/* 그리지 않고 크기만 (w = 가장 긴 줄, h = 줄 수 × 줄 높이, × scale). 테두리는 바깥으로 1px × scale 더 나가며 크기에 넣지 않는다. */
void m42_text_size(const char *s, const m42_text_opt_t *opt, int *w, int *h);
int  m42_text_width(const char *s);

/* ── 스프라이트 (m42_spr.c) ────────────────────────────────
 * 글자 격자로 정의한다: rows = w*h 글자 (줄을 이어 붙인 것).
 *   '#' 검정, 'o' 흰색(불투명), ':' 회색 25%, '+' 회색 50%, '%' 회색 75%, 그 밖('.' 등) 투명.
 *   회색 무늬는 스프라이트 원점에 고정된다. 한 점 3비트 (줄마다 비트 평면 3 장, 줄은 바이트 단위: 128x128 = 6 KB, 400x300 = 45 KB).
 * 같은 이름으로 다시 정의하면 바꾼다. 돌려주는 값: 0 성공, -1 공간 부족, -2 크기 오류. */
#ifndef M42_SPR_MAX
#define M42_SPR_MAX       256
#endif
/* 스프라이트 비트맵 공간 (바이트). 캐릭터 프레임 · 배경 타일을 넉넉히 (키 44 px 한 프레임 약 0.7 KB). */
#ifndef M42_SPR_POOL_BYTES
#define M42_SPR_POOL_BYTES (128 * 1024)
#endif
/* 공간을 둘 곳 (펌웨어: m42_config.h 에서 PSRAM 구역으로, 예 __attribute__((section(".psram_bss")))).
 * 비우면 보통 RAM. */
#ifndef M42_SPR_POOL_ATTR
#define M42_SPR_POOL_ATTR
#endif
/* 스프라이트 표 (이름 · 크기 · 자리, 256 × 44 B = 11 KB): 그릴 때 번호로 읽고 이름 찾기 (spr(name)) 에 훑는다. */
#ifndef M42_SPR_TABLE_ATTR
#define M42_SPR_TABLE_ATTR
#endif

/* ── 런타임 고정 버퍼를 둘 곳 (2026-12-18) ─────────────────
 * M42_SPR_POOL_ATTR 처럼 펌웨어 m42_config.h 에서 구역 속성으로 (예 PSRAM). 비우면 보통 RAM.
 *   M42_LOG_ATTR          기록 고리 버퍼 (M42_LOG_LINES × M42_LOG_LINE_MAX, 기본 12 KB) — log() 때만, 차갑다
 *   M42_SCREEN_SAVE_ATTR  screen_save · screen_load 화면 한 장 (15 KB) — 둔 배경을 쓰는 게임은 프레임마다 memcpy 한두 번
 *   M42_FOG_ATTR          fog 결 잡음 4 KB + 표 1 KB — fog 점마다 읽는다 (뜨거움)
 * fog 잡음을 만드는 임시 버퍼 (예전 m42_fb.c raw 16 KB) 는 없앴다 (2.3 KB 줄 버퍼). */
#ifndef M42_LOG_ATTR
#define M42_LOG_ATTR
#endif
#ifndef M42_SCREEN_SAVE_ATTR
#define M42_SCREEN_SAVE_ATTR
#endif
#ifndef M42_FOG_ATTR
#define M42_FOG_ATTR
#endif
#define M42_SPR_NAME_MAX  31
/* 최대 크기 = 화면 한 장 (타이틀 · 컷신 · 먼 배경도 스프라이트로, 400×300 = 45 KB). 2026-12-09 에 128×128 에서. */
#define M42_SPR_W_MAX     400
#define M42_SPR_H_MAX     300
int  m42_spr_def(const char *name, int w, int h, const char *rows);
/* 화면 사각형을 스프라이트로 (검정 '#', 흰색 'o', key 색 (0 · 1, -1 = 없음) 과 화면 밖은 투명). m42_spr_def 와 같은 값. */
int  m42_spr_capture(const char *name, int x, int y, int w, int h, int key);
/* flip: 1 = 좌우 뒤집기, 2 = 상하 뒤집기 (같이 쓰려면 3). scale: 1 이상 정수 배. 0 성공, -1 이름 없음. */
int  m42_spr(const char *name, int x, int y, int flip, int scale);
/* 이름 → 번호 (없으면 -1). 번호는 m42_spr_clear 까지 그대로다 (같은 이름으로 다시 정의해도). 자주 그리는 곳(맵)은 번호로. */
int  m42_spr_find(const char *name);
int  m42_spr_draw(int idx, int x, int y, int flip, int scale);
void m42_spr_size(int idx, int *w, int *h);
void m42_spr_clear(void);

/* ── 버튼 (m42_btn.c) ──────────────────────────────────────
 * 비트 순서 = 이름 순서: up down left right a b start select. */
enum { M42_BTN_UP, M42_BTN_DOWN, M42_BTN_LEFT, M42_BTN_RIGHT, M42_BTN_A, M42_BTN_B, M42_BTN_START, M42_BTN_SELECT, M42_BTN_COUNT };
extern const char *const m42_btn_names[M42_BTN_COUNT];
/* 이번 프레임 버튼 상태. 프레임마다 한 번 (m42_vm_frame 앞에). */
void m42_btn_set(uint8_t mask);
int  m42_btn(int k);   /* 누르고 있음 */
int  m42_btnp(int k);  /* 이번 프레임에 막 눌림 */
/* 두 사람 것 (p = 1 · 2). 위의 둘은 1 번. 2인용에서는 m42_net_step 이 넣는다. */
#define M42_PLAYERS 2
void m42_btn_set2(uint8_t p1, uint8_t p2);
int  m42_btn_p(int k, int p);
int  m42_btnp_p(int k, int p);

/* ── 터치 (m42_btn.c) ──────────────────────────────────────
 * LCD 터치 한 점. 자리는 화면 픽셀 (0..M42_SCREEN_W-1, 0..M42_SCREEN_H-1 로 자름).
 * 프레임마다 한 번 (m42_btn_set 과 함께, m42_vm_frame 앞에). 안 닿았으면 down = 0. */
void m42_touch_set(int down, int x, int y);
int  m42_touch(int *x, int *y);   /* 닿아 있으면 1 + 자리 */
int  m42_touchp(int *x, int *y);  /* 이번 프레임에 막 닿음 */
int  m42_touchr(int *x, int *y);  /* 이번 프레임에 막 뗌 (자리 = 마지막으로 닿은 곳) */

/* ── 진동 · 기울기 (m42_io.c) ──────────────────────────────
 * 진동: 프레임마다 m42_vm_frame 뒤에 m42_vibe() 로 세기 (0 = 끔, 255 = 가장 셈) 를 읽어 모터에.
 * 무늬 ms = {켬, 끔, 켬, …} (16 개까지, 한 칸 최대 5000). 시간은 m42_vm_frame 이 처음에 앞 프레임 몫 1000/fps ms 씩
 * 줄인다 — 켠 칸은 한 프레임보다 짧아도 m42_vibe() 에 한 번은 나온다 (ceil(ms / 프레임) 프레임).
 * 기울기: IMU 가속도 (mg). 놓은 판 = (0, 0, 1000). x + = 오른쪽이 내려감, y + = 아래(사람 쪽)가 내려감. */
void    m42_vibrate(const uint16_t *ms, int n, uint8_t strength);
uint8_t m42_vibe(void);
void    m42_vibe_advance(int ms);
void    m42_vibe_reset(void);
void    m42_tilt_set(int x_mg, int y_mg, int z_mg);
void    m42_tilt(int *x_mg, int *y_mg, int *z_mg);

/* ── 시각 (m42_io.c) ───────────────────────────────────────
 * 현지 시각 (1970-01-01 00:00 부터 초, 시간대를 더한 값). 한 번 넣으면 m42_vm_frame 이 1/fps 초씩 센다.
 * 넣기 전에는 Lua date() 가 nil. 게임을 다시 불러와도 그대로 (호스트의 것). */
void m42_clock_set(int64_t sec);
void m42_clock_tick(int fps);
int  m42_clock(int64_t *sec); /* 알면 1 */

/* ── 난수 (m42_btn.c) ──────────────────────────────────────
 * 기기 · 시뮬레이터에서 같은 순서가 나오게 자체 xorshift32. 게임을 불러올 때 같은 씨앗으로 다시 시작한다
 * (입력 기록 재생 · 자동 시험이 같은 결과를 내도록). */
void     m42_rnd_seed(uint32_t seed);
uint32_t m42_rnd_u32(void);

/* ── 기록 (m42_log.c) ──────────────────────────────────────
 * 게임의 log() · print() 와 런타임 오류가 쌓이는 고리 버퍼. 호스트가 m42_log_pop 으로 꺼내 간다. */
#ifndef M42_LOG_LINES
#define M42_LOG_LINES     64
#endif
#ifndef M42_LOG_LINE_MAX
#define M42_LOG_LINE_MAX  192
#endif
void m42_log(const char *fmt, ...);
/* 한 줄 꺼낸다. 돌려주는 값: 글자 수 (없으면 -1). buf 는 늘 '\0' 으로 끝난다. */
int  m42_log_pop(char *buf, int size);
/* 모두 버린다 (m42_vm_load 가 부른다: 새 게임은 빈 기록에서 시작). */
void m42_log_clear(void);

/* ── Lua VM (m42_lua.c) ────────────────────────────────────
 * 게임 스크립트: init() 한 번, 그 뒤 프레임마다 update() → draw(). 셋 다 없어도 된다. */
#ifndef M42_HEAP_LIMIT_DEFAULT
#define M42_HEAP_LIMIT_DEFAULT  (1024u * 1024u)   /* 기기는 PSRAM 8 MB 에 둔다 (2026-12-09 에 256 KB 에서) */
#endif
/* Lua 명령 수 세기 (1000 단위 hook). 1 = 시뮬레이터: m42_vm_instr 로 예산을 보고, M42_FRAME_INSTR_MAX 를 넘으면
 * 오류로 멈춘다 (무한 반복 막기). 0 = 기기: hook 이 Lua 를 2 배 느리게 해서 (docs/12-device-speed.md) 걸지 않는다 —
 * 호스트 타이머가 프레임 시간을 넘기면 m42_vm_interrupt() 를 부른다. m42_vm_instr 는 0. */
#ifndef M42_COUNT_INSTR
#define M42_COUNT_INSTR         1
#endif
#define M42_FRAME_INSTR_MAX     (20u * 1000u * 1000u)

/* require 가 다른 Lua 파일을 읽을 때 부르는 함수. path = 프로젝트 안 상대 경로 ("story.lua", "data/items.lua").
 * 돌려준 버퍼는 그 require 가 끝날 때까지 유효해야 한다. 없으면 NULL. 기기: SD 카트 폴더, 시뮬레이터: 프로젝트 파일. */
typedef const char *(*m42_read_fn)(void *ctx, const char *path, size_t *len);
void m42_vm_set_reader(m42_read_fn fn, void *ctx);

/* 게임 저장 (save.set / save.get, m42_save.c).
 * 불러올 때 reader 로 M42_SAVE_FILE 을 읽고, 바뀌면 writer 로 통째로 쓴다 (Lua 값 글자, 사람이 읽을 수 있음).
 * writer 가 없으면 저장은 VM 안에만 (다시 불러오면 사라짐). 0 성공. */
typedef int (*m42_write_fn)(void *ctx, const char *path, const char *data, size_t len);
void m42_vm_set_writer(m42_write_fn fn, void *ctx);
/* 아직 쓰지 않은 저장을 지금 쓴다 (호스트가 끝나기 전에). m42_vm_close · m42_vm_load 도 부른다. */
void m42_vm_save_flush(void);
#ifndef M42_SAVE_FILE
#define M42_SAVE_FILE   "save.m42"
#endif
/* 저장 파일 최대 크기. 넘으면 save.set 이 오류. */
#ifndef M42_SAVE_MAX
#define M42_SAVE_MAX    (16u * 1024u)
#endif
/* 파일 쓰기 간격 (프레임). 매 프레임 save.set 해도 SD 에 이보다 자주 쓰지 않는다. */
#ifndef M42_SAVE_EVERY
#define M42_SAVE_EVERY  30u
#endif
#define M42_SAVE_KEY_MAX 64

/* ── 소리 (m42_snd.c) ──────────────────────────────────────
 * 합성 채널 M42_SND_CH 개 + 음성(WAV) 채널 하나를 섞는다. 호스트가 게임 프레임마다 m42_snd_mix 로
 * 약 M42_SND_RATE / fps 샘플을 만들어 스피커로 보낸다 (기기: I2S, 시뮬레이터: 오디오 장치). VM 과 같은 스레드에서. */
#ifndef M42_SND_RATE
#define M42_SND_RATE 16000
#endif
#define M42_SND_CH   4
/* 악기 음을 동시에 몇 개 (note_on). 모자라면 끝나 가는 것 · 가장 오래된 것을 끊고 쓴다. */
#ifndef M42_SND_POLY
#define M42_SND_POLY 8
#endif
void m42_snd_mix(int16_t *out, int n);
/* 모두 멈추고 비운다 (m42_vm_load · m42_vm_close 가 부른다). */
void m42_snd_reset(void);
/* 음성 파일 읽기: path 파일의 offset 부터 len 바이트를 buf 에. 읽은 바이트 (끝이면 0), 파일이 없으면 -1.
 * 기기: SD 카트 폴더, 시뮬레이터: 프로젝트 파일. */
typedef int (*m42_stream_fn)(void *ctx, const char *path, uint32_t offset, void *buf, uint32_t len);
void m42_snd_set_stream(m42_stream_fn fn, void *ctx);
/* C 에서 직접 (펌웨어 메뉴 소리 등). chan 0 = 빈 채널, wave 0 네모 · 1 세모 · 2 톱니 · 3 사인 · 4 잡음, vol 0 ~ 256.
 * 쓴 채널 (1 ~) 을 돌려준다. to = 끝 높이 (0 = 그대로). */
int  m42_snd_tone(int chan, uint32_t hz, uint32_t ms, uint32_t to, int wave, int vol);
/* 음성 재생. 1 성공, 0 실패 (why = 까닭). vol 0 ~ 256. */
int  m42_snd_voice(const char *path, int vol, const char **why);
/* chan 0 = 모두, 1 ~ = 채널, -1 = 음성, -2 = 악기 음 (note_on), -3 = MIDI 재생. */
void m42_snd_stop(int chan);
int  m42_snd_busy(int chan);
/* 악기 (MIDI 처럼). part 1 ~ 16 (10 = 드럼), key = MIDI 음 번호 (60 = C4), vel 1 ~ 127 (0 = 뗌).
 * 악기 번호는 m42_snd_inst_find("piano") 또는 m42_snd_gm(General MIDI 악기 번호 0 ~ 127). */
void        m42_snd_note_on(int part, int key, int vel);
void        m42_snd_note_off(int part, int key); /* key -1 = 그 파트 모두 */
void        m42_snd_program(int part, int inst);
int         m42_snd_part_inst(int part);
int         m42_snd_inst_find(const char *name); /* 없으면 -1 */
const char *m42_snd_inst_name(int inst);
int         m42_snd_gm(int program);
/* 서스테인 페달 (켜 있는 동안 뗀 음은 울린 채로, 끄면 R) · 피치 벤드 (-8192 ~ 8191 = ±2 반음). */
void        m42_snd_sustain(int part, int on);
void        m42_snd_bend(int part, int value);
/* MIDI 파일 (표준, 형식 0 · 1) 재생 — m42_midi.c. 파일은 stream 함수로 조금씩 읽는다.
 * vol 0 ~ 256, speed 256 = 1 배. 1 성공 (why = NULL), 0 실패 (why = 까닭). */
int         m42_midi_play(const char *path, int loop, int vol, int speed, const char **why);
void        m42_midi_stop(void);
int         m42_midi_busy(void);
uint32_t    m42_midi_length_ms(void);

/* ── 기기 둘이 같이 (m42_net.c, docs/15-net.md) ─────────────
 * 버튼만 주고받아 두 기기가 똑같이 계산한다. 통신은 호스트가: 메시지를 순서대로 · 빠짐없이 나른다. 모두 VM 과 같은 스레드에서.
 *
 *   1. 프레임마다 m42_net_request() 를 본다. START 면 상대를 찾고 (방 화면),
 *      붙으면 m42_net_begin() → mode INPUT 이면 두 기기 모두 게임을 처음부터 m42_vm_load().
 *   2. 프레임 때마다 m42_net_step(버튼, ms). READY 면 m42_vm_frame(), WAIT 면 조금 뒤에 다시 step (버튼은 이미 갔다).
 *   3. 온 메시지는 m42_net_recv(), 끊기면 m42_net_lost(), 게임을 멈추면 m42_net_pause(1) (그동안 step 을 부르지 않는다).
 *   4. ENDED 면 까닭 (stat.ended) 을 보이고 m42_net_end(). mode INPUT 이었으면 게임을 처음부터 다시 불러온다 (1인용).
 *      보낼 것이 남았을 수 있으니 연결은 조금 뒤에 끊는다 (그동안 m42_net_poll). */
#ifndef M42_NET_ATTR
#define M42_NET_ATTR /* 버퍼 약 4.5 KB 를 둘 곳 (펌웨어: PSRAM) */
#endif
#define M42_NET_MSG_MAX   208  /* 메시지 하나 */
#define M42_NET_DATA_MAX  200  /* net.start 의 data · net.send */
#define M42_NET_STATE_MAX 1024 /* net_save */
#define M42_NET_NAME_MAX  23
#define M42_NET_DELAY_MAX 3
enum { M42_NET_INPUT, M42_NET_MSG };                            /* mode */
enum { M42_NET_OFF, M42_NET_READY, M42_NET_WAIT, M42_NET_ENDED }; /* m42_net_step */
enum { M42_NET_REQ_NONE, M42_NET_REQ_START };                   /* m42_net_request */
enum /* 끝난 까닭 */
{
  M42_NET_END_NONE,
  M42_NET_END_STOP,   /* 게임이 net.stop() */
  M42_NET_END_LEFT,   /* 상대가 나갔다 (호스트가 m42_net_quit(LEFT)) */
  M42_NET_END_LOST,   /* 끊겼다 · 5 초 동안 오지 않는다 */
  M42_NET_END_DESYNC, /* 어긋났는데 맞출 수 없다 */
  M42_NET_END_ERROR,  /* 한쪽 게임이 오류로 멈췄다 */
};
typedef struct
{
  uint8_t     mode, me;    /* me: 1 방 주인 · 2 손님 */
  uint8_t     delay;       /* 버튼을 늦추는 프레임 1 ~ 3, 두 기기가 같게 */
  uint32_t    seed;        /* 난수 씨앗, 방 주인이 정해 같게 */
  const char *data;        /* 방 주인의 net.start 가 넘긴 글 (NULL = 없음) */
  uint16_t    data_len;
  const char *peer;        /* 상대 이름 */
} m42_net_cfg_t;
typedef struct
{
  uint8_t  mode;
  uint16_t data_len;
  char     data[M42_NET_DATA_MAX];
} m42_net_req_t;
typedef struct
{
  uint8_t  on, mode, me, ended;
  uint8_t  peer_paused; /* 상대가 멈췄다 */
  uint8_t  syncing;     /* 어긋나서 다시 맞추는 중 */
  uint32_t wait_ms;     /* 상대 버튼을 기다린 시간 (0.5 초를 넘으면 화면에 알린다) */
  uint32_t frame, late; /* 계산한 프레임 · 그중 기다린 것 */
  uint32_t resyncs;
  uint16_t check;       /* 마지막 프레임의 검사 값 */
} m42_net_stat_t;
/* 메시지 하나 보내기. 0 = 맡았다, 그 밖 = 바쁘다 (런타임이 들고 있다가 다음 step · poll 에 다시). */
typedef int (*m42_net_send_fn)(void *ctx, const uint8_t *msg, int len);
void m42_net_set_sender(m42_net_send_fn fn, void *ctx);
int  m42_net_begin(const m42_net_cfg_t *cfg); /* 0 성공, -1 값이 틀림 */
void m42_net_end(void);
void m42_net_recv(const uint8_t *msg, int len);
void m42_net_lost(void);
void m42_net_pause(int on);
void m42_net_quit(int why); /* 상대에게 알리고 끝낸다 */
void m42_net_poll(void);    /* 남은 것 보내기 (step 을 부르지 않는 동안) */
int  m42_net_step(uint8_t buttons, uint32_t now_ms);
int  m42_net_request(m42_net_req_t *r);
void m42_net_stat(m42_net_stat_t *s);

/* 스크립트를 불러 init() 까지 부른다 (이전 게임 · 스프라이트는 지운다). 0 성공, 실패면 m42_vm_error. */
int         m42_vm_load(const char *src, size_t len, const char *name);
/* update() · draw() 한 번. 0 성공. 오류가 나면 VM 은 멈춘 상태가 되고(다시 load 할 때까지) 1 을 돌려준다. */
int         m42_vm_frame(void);
void        m42_vm_close(void);
/* 지금 돌고 있는 Lua 를 다음 명령에서 오류로 멈춘다 ("frame too long"). 타이머 인터럽트에서 불러도 된다.
 * m42_vm_load · m42_vm_frame 이 너무 오래 걸릴 때 호스트가 (M42_COUNT_INSTR 0). */
void        m42_vm_interrupt(void);
int         m42_vm_running(void);
/* 마지막 오류 (없으면 ""). */
const char *m42_vm_error(void);
void        m42_vm_set_heap_limit(size_t bytes);
size_t      m42_vm_heap_used(void);
size_t      m42_vm_heap_peak(void);
size_t      m42_vm_heap_limit(void);
/* 불러온 Lua 코드에서 지역 변수 · 업밸류 이름 (디버그 정보) 을 버린다 (2026-12-18). 줄 번호는 남아 오류에
 * 파일:줄이 그대로 나오고, 지역 변수 이름만 빠진다 ("(local 'x')" 가 없어짐). CUBE 코드 약 135 → 100 KB.
 * 기본 M42_STRIP_LOCALS (시뮬레이터 0, 펌웨어 m42_config.h 에서 1 로 — 힙 SRAM 몫을 아끼게). m42_vm_load 전에. */
#ifndef M42_STRIP_LOCALS
#define M42_STRIP_LOCALS        0
#endif
void        m42_vm_set_strip_locals(int on);
/* 이름을 버리지 않을 때 (시뮬레이터): 버렸다면 줄었을 바이트 (load 이후 불러온 코드 모두, 조금 많게) — 기기 힙 어림용. */
size_t      m42_vm_strip_bytes(void);
/* 마지막 프레임의 Lua 명령 수 (1000 단위로 셈, 성능 예산 추정용). */
uint32_t    m42_vm_instr(void);
/* load 이후 지난 프레임 수 (time() 의 바탕). */
uint32_t    m42_vm_frames(void);

/* 프로파일러 (M42_COUNT_INSTR 1 일 때만): 명령마다 hook 을 걸어 함수 · 줄마다 Lua 명령 수 (자기 몫) 를 센다.
 * m42_vm_set_profile(1) 을 m42_vm_load 전에 (명령마다 hook 이라 몇 배 느리다 — 시험 명령용), 세는 동안
 * m42_vm_profile_collect(1). 결과는 m42_vm_profile(kind, i) 로 (kind 0 함수 · 1 줄, 없으면 NULL). */
typedef struct
{
  char     src[48];  /* 파일 (short_src) */
  int      line;     /* 함수: 정의한 줄 · 줄: 그 줄 */
  char     name[32]; /* 함수 이름 (부른 쪽에서 본 이름, 모르면 "") */
  uint32_t count;    /* Lua 명령 수 */
} m42_prof_t;
void              m42_vm_set_profile(int on);
void              m42_vm_profile_collect(int on);
const m42_prof_t *m42_vm_profile(int kind, int i);

/* 그리기 일의 양 (시뮬레이터가 기기 프레임 시간을 어림하는 데 쓴다, docs/12-device-speed.md 「기기 속도 흉내」).
 * M42_COUNT_DRAW 1 이면 m42_vm_frame 동안 센다 (기본은 M42_COUNT_INSTR 과 같게: 시뮬레이터 1, 기기 0). */
#ifndef M42_COUNT_DRAW
#define M42_COUNT_DRAW M42_COUNT_INSTR
#endif
typedef struct
{
  uint32_t pset;       /* 점 하나씩 (선 · 테두리 · 원 테두리 · pset) */
  uint32_t span;       /* 가로줄 (사각형 · 원 채우기 · poly 채우기 · 확대 스프라이트) */
  uint32_t span_bytes; /*   그 바이트 수 */
  uint32_t bits;       /* 비트 줄 (글자 · 스프라이트 한 줄) */
  uint32_t glyph;      /* 글자 */
  uint32_t spr_rows;   /* 스프라이트 줄 풀기 (비트 평면 → 마스크) */
  uint32_t cls;        /* 화면 지우기 (흰색 · 검정) */
  uint32_t cls_gray;   /*   회색 */
  uint32_t copy;       /* screen_save · screen_load (15 KB) */
  uint32_t poly_rows;  /* poly 채우기 줄 */
  uint32_t poly_edges; /*   줄마다 검사한 변 */
  uint32_t fog_rows;   /* fog 줄 × 덩어리 */
  uint32_t fog_px;     /*   계산한 점 (덩어리마다) + 찍을지 본 점 */
  uint32_t iso_cells;  /* iso:draw 가 그린 칸 (투영 · 정렬 · 면 고르기) */
  uint32_t polys;      /* poly 채우기 한 번 (변 준비) */
  uint32_t strokes;    /* 굵은 선 한 마디 (테두리 · 속을 따로 센다) */
  uint32_t stroke_rows; /* 굵은 선 줄 (가로줄은 span 으로 따로) */
  uint32_t cam_pts;    /* 3D 카메라가 옮긴 점 */
  uint32_t caps;       /* 몸 (v:shapes) 의 막대 */
  uint32_t cap_rows;   /* 막대 × 줄 */
  uint32_t cap_px;     /* 막대가 깊이를 견준 점 */
  uint32_t cap_out;    /* 줄마다 선을 고른 구간 (점) */
} m42_draw_stat_t;
/* 마지막 프레임의 그리기 일 (M42_COUNT_DRAW 0 이면 늘 0). */
const m42_draw_stat_t *m42_draw_stat(void);
/* 초당 프레임 (time() 계산용, 기본 30). */
void        m42_vm_set_fps(int fps); /* cart.json 의 fps. 게임은 fps() 로 읽는다. 0 이하 = M42_FPS_DEFAULT */

#ifdef __cplusplus
}
#endif

#endif /* M42_H_ */
