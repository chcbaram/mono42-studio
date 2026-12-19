/* 1비트 프레임버퍼 — 점 · 선 · 사각형 · 원. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

static uint8_t fb[M42_FB_BYTES];
static uint8_t saved[M42_FB_BYTES] M42_SCREEN_SAVE_ATTR; /* screen_save · screen_load */
int            m42_pat_ox, m42_pat_oy; /* 회색 무늬 기준점 (pattern_origin) */

void m42_pattern_origin(int ox, int oy) { m42_pat_ox = ox, m42_pat_oy = oy; }
void m42_pattern_origin_get(int *ox, int *oy)
{
  if (ox) *ox = m42_pat_ox;
  if (oy) *oy = m42_pat_oy;
}

/* ── 그리기 일 세기 ── */
#if M42_COUNT_DRAW
m42_draw_stat_t        m42_draw_cur;
static m42_draw_stat_t draw_last;
#else
static const m42_draw_stat_t draw_last;
#endif
void m42_draw_frame_begin(void)
{
#if M42_COUNT_DRAW
  memset(&m42_draw_cur, 0, sizeof(m42_draw_cur));
#endif
}
void m42_draw_frame_end(void)
{
#if M42_COUNT_DRAW
  draw_last = m42_draw_cur;
#endif
}
const m42_draw_stat_t *m42_draw_stat(void) { return &draw_last; }

/* 그리기 사각형 (안쪽 끝 포함). cls · pget 은 따르지 않는다. */
int m42_clx0 = 0, m42_cly0 = 0, m42_clx1 = M42_SCREEN_W - 1, m42_cly1 = M42_SCREEN_H - 1;
#define clx0 m42_clx0
#define cly0 m42_cly0
#define clx1 m42_clx1
#define cly1 m42_cly1

/* Bayer 4x4 (nu40dk-kit canvas.c 와 같은 표). 회색 n 은 표 값이 n 보다 작은 칸을 검정으로: n 개 / 16 칸. */
static const uint8_t bayer4[4][4] = {
  {  0,  8,  2, 10 },
  { 12,  4, 14,  6 },
  {  3, 11,  1,  9 },
  { 15,  7, 13,  5 },
};

/* 색 c 를 (x, y) 에서 0 / 1 로. (ax, ay) = 회색 무늬 원점. */
static inline int ink(int x, int y, int c, int ax, int ay)
{
  if (c < M42_GRAY_BASE) return c ? 1 : 0;
  return bayer4[(y - ay) & 3][(x - ax) & 3] < (c - M42_GRAY_BASE);
}

uint32_t m42_api_version(void)
{
  return M42_API_VERSION;
}

uint8_t *m42_fb(void)
{
  return fb;
}

void m42_cls(int c)
{
  if (c < M42_GRAY_BASE)
  {
    M42_DRAW(cls, 1);
    memset(fb, c ? 0xFF : 0x00, sizeof(fb));
    return;
  }
  M42_DRAW(cls_gray, 1);
  /* 회색: 무늬가 4픽셀마다 되풀이되므로 줄마다 한 바이트 무늬로 채운다 */
  for (int y = 0; y < M42_SCREEN_H; y++)
  {
    uint8_t b = 0;
    for (int x = 0; x < 8; x++)
      if (ink(x, y, c, m42_pat_ox, m42_pat_oy)) b |= (uint8_t)(0x80u >> x);
    memset(&fb[y * M42_FB_STRIDE], b, M42_FB_STRIDE);
  }
}

void m42_clip(int x, int y, int w, int h)
{
  int x1 = x + w - 1, y1 = y + h - 1;
  clx0 = x < 0 ? 0 : x;
  cly0 = y < 0 ? 0 : y;
  clx1 = x1 >= M42_SCREEN_W ? M42_SCREEN_W - 1 : x1;
  cly1 = y1 >= M42_SCREEN_H ? M42_SCREEN_H - 1 : y1;
}

void m42_clip_reset(void)
{
  m42_clip(0, 0, M42_SCREEN_W, M42_SCREEN_H);
}

void m42_screen_save(void) { M42_DRAW(copy, 1); memcpy(saved, fb, sizeof(fb)); }
void m42_screen_load(void) { M42_DRAW(copy, 1); memcpy(fb, saved, sizeof(fb)); }

/* 둔 화면을 (dx, dy) 만큼 밀어서 되살린다 — 화면 (x, y) = 둔 화면 (x − dx, y − dy), 밖에서 들어온 곳은 흰색.
   카메라가 정수 점만큼 움직였을 때 배경을 다시 그리지 않고 드러난 띠만 그린다. */
static inline uint8_t saved_byte(const uint8_t *row, int q) { return (q >= 0 && q < M42_FB_STRIDE) ? row[q] : 0; }
/* 둔 화면의 줄 sy 를 dx 만큼 밀어 d 에 (밖은 0) */
static void shifted_row(uint8_t *d, int sy, int dx)
{
  if (sy < 0 || sy >= M42_SCREEN_H)
  {
    memset(d, 0, M42_FB_STRIDE);
    return;
  }
  const uint8_t *src = &saved[sy * M42_FB_STRIDE];
  int            s = -dx, q0 = s >> 3, r = s & 7;
  for (int i = 0; i < M42_FB_STRIDE; i++)
  {
    int q = i + q0;
    d[i] = r ? (uint8_t)((saved_byte(src, q) << r) | (saved_byte(src, q + 1) >> (8 - r))) : saved_byte(src, q);
  }
}
void m42_screen_load_rect(int dx, int dy, int x, int y, int w, int h)
{
  int x0 = x < 0 ? 0 : x, y0 = y < 0 ? 0 : y;
  int x1 = x + w - 1, y1 = y + h - 1;
  if (x1 > M42_SCREEN_W - 1) x1 = M42_SCREEN_W - 1;
  if (y1 > M42_SCREEN_H - 1) y1 = M42_SCREEN_H - 1;
  if (x0 > x1 || y0 > y1) return;
  M42_DRAW(span, y1 - y0 + 1);
  M42_DRAW(span_bytes, (uint32_t)(y1 - y0 + 1) * (uint32_t)((x1 >> 3) - (x0 >> 3) + 1));
  uint8_t row[M42_FB_STRIDE];
  int     b0 = x0 >> 3, b1 = x1 >> 3;
  for (int py = y0; py <= y1; py++)
  {
    shifted_row(row, py - dy, dx);
    uint8_t *d = &fb[py * M42_FB_STRIDE];
    for (int b = b0; b <= b1; b++)
    {
      uint8_t m = 0xFF;
      if (b == b0) m &= (uint8_t)(0xFFu >> (x0 & 7));
      if (b == b1) m &= (uint8_t)(0xFF00u >> ((x1 & 7) + 1));
      d[b] = (uint8_t)((d[b] & ~m) | (row[b] & m));
    }
  }
}
void m42_screen_load_at(int dx, int dy)
{
  if (dx == 0 && dy == 0)
  {
    m42_screen_load();
    return;
  }
  M42_DRAW(copy, 2);
  int s = -dx, q0 = s >> 3, r = s & 7; /* 점 x 의 원본 = x + s, 바이트 q0 · 비트 r 부터 (내림 나눗셈) */
  for (int y = 0; y < M42_SCREEN_H; y++)
  {
    uint8_t *d = &fb[y * M42_FB_STRIDE];
    int      sy = y - dy;
    if (sy < 0 || sy >= M42_SCREEN_H)
    {
      memset(d, 0, M42_FB_STRIDE);
      continue;
    }
    const uint8_t *src = &saved[sy * M42_FB_STRIDE];
    for (int i = 0; i < M42_FB_STRIDE; i++)
    {
      int q = i + q0;
      d[i] = r ? (uint8_t)((saved_byte(src, q) << r) | (saved_byte(src, q + 1) >> (8 - r))) : saved_byte(src, q);
    }
  }
}

/* 화면 바이트 bx 안에서 그리기 사각형에 드는 비트 */
static inline uint8_t clip_mask(int bx)
{
  int x0 = bx * 8;
  if (x0 >= clx0 && x0 + 7 <= clx1) return 0xFF;
  int lo = clx0 - x0, hi = clx1 - x0;
  if (lo < 0) lo = 0;
  if (hi > 7) hi = 7;
  if (lo > hi) return 0;
  return (uint8_t)((0xFFu >> lo) & (0xFF00u >> (hi + 1)));
}

void m42_pset_at(int x, int y, int c, int ax, int ay)
{
  M42_DRAW(pset, 1);
  if (x < clx0 || y < cly0 || x > clx1 || y > cly1) return;
  uint8_t *p = &fb[y * M42_FB_STRIDE + (x >> 3)];
  uint8_t  m = (uint8_t)(0x80u >> (x & 7));
  if (ink(x, y, c, ax, ay)) *p |= m;
  else                      *p &= (uint8_t)~m;
}

void m42_pset(int x, int y, int c)
{
  m42_pset_at(x, y, c, m42_pat_ox, m42_pat_oy);
}

int m42_pget(int x, int y)
{
  if (x < 0 || y < 0 || x >= M42_SCREEN_W || y >= M42_SCREEN_H) return 0;
  return (fb[y * M42_FB_STRIDE + (x >> 3)] >> (7 - (x & 7))) & 1;
}

#define R2(n) n, n + 2 * 64, n + 1 * 64, n + 3 * 64
#define R4(n) R2(n), R2(n + 2 * 16), R2(n + 1 * 16), R2(n + 3 * 16)
#define R6(n) R4(n), R4(n + 2 * 4), R4(n + 1 * 4), R4(n + 3 * 4)
const uint8_t m42_rev8[256] = { R6(0), R6(2), R6(1), R6(3) };

/* ── 바이트 단위 (점마다 pset 보다 수십 배 빠르다) ── */

uint8_t m42_fb_pat(int c, int y, int ax, int ay)
{
  if (c < M42_GRAY_BASE) return c ? 0xFF : 0x00;
  /* 무늬가 4 픽셀마다 되풀이되고 한 바이트는 8 픽셀이라, 화면 바이트마다 같은 무늬다 */
  const uint8_t *row = bayer4[(y - ay) & 3];
  int            n   = c - M42_GRAY_BASE;
  uint8_t        b   = 0;
  for (int i = 0; i < 8; i++)
    if (row[(i - ax) & 3] < n) b |= (uint8_t)(0x80u >> i);
  return b;
}

static inline void put8(uint8_t *p, uint8_t m, uint8_t pat)
{
  *p = (uint8_t)((*p & ~m) | (pat & m));
}

void m42_fb_span(int x0, int x1, int y, uint8_t pat)
{
  if (y < cly0 || y > cly1) return;
  if (x0 > x1) { int t = x0; x0 = x1; x1 = t; }
  if (x0 < clx0) x0 = clx0;
  if (x1 > clx1) x1 = clx1;
  if (x0 > x1) return;
  uint8_t *row = &fb[y * M42_FB_STRIDE];
  int      b0 = x0 >> 3, b1 = x1 >> 3;
  M42_DRAW(span, 1);
  M42_DRAW(span_bytes, b1 - b0 + 1);
  uint8_t  m0 = (uint8_t)(0xFFu >> (x0 & 7)), m1 = (uint8_t)(0xFF00u >> ((x1 & 7) + 1));
  if (b0 == b1)
  {
    put8(&row[b0], m0 & m1, pat);
    return;
  }
  put8(&row[b0], m0, pat);
  if (b1 - b0 > 1) memset(&row[b0 + 1], pat, (size_t)(b1 - b0 - 1));
  put8(&row[b1], m1, pat);
}

void m42_fb_bits(int x, int y, const uint8_t *bits, int w, uint8_t pat)
{
  if (y < cly0 || y > cly1 || w <= 0) return;
  M42_DRAW(bits, 1);
  uint8_t *row = &fb[y * M42_FB_STRIDE];
  int      sh  = x & 7;
  int      nb  = (w + 7) >> 3;
  for (int k = 0; k < nb; k++)
  {
    uint8_t src = bits[k];
    if (k == nb - 1 && (w & 7)) src &= (uint8_t)(0xFF00u >> (w & 7));
    if (!src) continue;
    int bx = (x >> 3) + k; /* x 가 음수여도 >> 는 내림 (산술 이동) */
    if (bx >= -1 && bx < M42_FB_STRIDE)
    {
      uint8_t m = (uint8_t)(src >> sh);
      if (bx >= 0 && m) put8(&row[bx], m & clip_mask(bx), pat);
      if (sh)
      {
        uint8_t m2 = (uint8_t)(src << (8 - sh));
        if (bx + 1 >= 0 && bx + 1 < M42_FB_STRIDE && m2) put8(&row[bx + 1], m2 & clip_mask(bx + 1), pat);
      }
    }
  }
}

/* 가로줄 (사각형 채우기 · 원 채우기의 바탕). */
static void hline(int x0, int x1, int y, int c)
{
  if (y < cly0 || y > cly1) return;
  m42_fb_span(x0, x1, y, m42_fb_pat(c, y, m42_pat_ox, m42_pat_oy));
}

/* 끝점이 그리기 사각형에서 이만큼 넘게 나가면 점을 따라가기 전에 선을 자른다.
   그 안쪽 선은 예전 그대로 (Bresenham 을 끝점부터 — 화면 안 점이 한 점도 바뀌지 않는다). */
#define LINE_FAR 4096
/* 잘라 낸 선의 새 끝점은 사각형보다 이만큼 바깥 (들어오는 기울기가 화면 안에서 어긋나지 않게) */
#define LINE_MARGIN 64

static int line_far(double x, double y)
{
  return x < clx0 - LINE_FAR || x > clx1 + LINE_FAR || y < cly0 - LINE_FAR || y > cly1 + LINE_FAR;
}

/* Liang–Barsky: 선을 [xa, xb] × [ya, yb] 로 자른다. 남는 것이 없으면 0. */
static int clip_line(double *x0, double *y0, double *x1, double *y1, double xa, double ya, double xb, double yb)
{
  double dx = *x1 - *x0, dy = *y1 - *y0, t0 = 0.0, t1 = 1.0;
  double p[4] = { -dx, dx, -dy, dy };
  double q[4] = { *x0 - xa, xb - *x0, *y0 - ya, yb - *y0 };
  for (int i = 0; i < 4; i++)
  {
    if (p[i] == 0.0)
    {
      if (q[i] < 0.0) return 0;
      continue;
    }
    double r = q[i] / p[i];
    if (p[i] < 0.0)
    {
      if (r > t1) return 0;
      if (r > t0) t0 = r;
    }
    else
    {
      if (r < t0) return 0;
      if (r < t1) t1 = r;
    }
  }
  double ox = *x0, oy = *y0;
  *x0 = ox + t0 * dx;
  *y0 = oy + t0 * dy;
  *x1 = ox + t1 * dx;
  *y1 = oy + t1 * dy;
  return 1;
}

static void line_core(int x0, int y0, int x1, int y1, int c);

/* 실수 끝점 선 (poly 외곽선): 가까우면 예전처럼 (int) 로 자르고, 멀면 사각형 둘레로 먼저 자른다.
   투영 꼭짓점이 카메라 면 가까이에서 수백만 px 가 되면 점마다 따라가다 한 프레임을 넘기고,
   int 로 바꿀 수 없는 값은 정의되지 않은 동작이라서. */
static void line_d(double x0, double y0, double x1, double y1, int c)
{
  if (x0 != x0 || y0 != y0 || x1 != x1 || y1 != y1) return; /* NaN */
  if (!line_far(x0, y0) && !line_far(x1, y1))
  {
    line_core((int)x0, (int)y0, (int)x1, (int)y1, c);
    return;
  }
  if (!clip_line(&x0, &y0, &x1, &y1, clx0 - LINE_MARGIN, cly0 - LINE_MARGIN, clx1 + LINE_MARGIN, cly1 + LINE_MARGIN)) return;
  line_core((int)floor(x0 + 0.5), (int)floor(y0 + 0.5), (int)floor(x1 + 0.5), (int)floor(y1 + 0.5), c);
}

void m42_line(int x0, int y0, int x1, int y1, int c)
{
  if (line_far(x0, y0) || line_far(x1, y1))
  {
    line_d(x0, y0, x1, y1, c);
    return;
  }
  line_core(x0, y0, x1, y1, c);
}

static void line_core(int x0, int y0, int x1, int y1, int c)
{
  /* 그리기 사각형 밖이면 점을 하나씩 따라가지 않는다 (찍힐 점이 없다) */
  if ((x0 < x1 ? x1 : x0) < clx0 || (x0 < x1 ? x0 : x1) > clx1 || (y0 < y1 ? y1 : y0) < cly0 || (y0 < y1 ? y0 : y1) > cly1)
    return;
  if (y0 == y1)
  {
    hline(x0, x1, y0, c);
    return;
  }
  int dx = abs(x1 - x0), sx = x0 < x1 ? 1 : -1;
  int dy = -abs(y1 - y0), sy = y0 < y1 ? 1 : -1;
  int err = dx + dy;
  for (;;)
  {
    m42_pset(x0, y0, c);
    if (x0 == x1 && y0 == y1) break;
    int e2 = 2 * err;
    if (e2 >= dy) { err += dy; x0 += sx; }
    if (e2 <= dx) { err += dx; y0 += sy; }
  }
}

void m42_rect(int x, int y, int w, int h, int c, int fill)
{
  if (w <= 0 || h <= 0) return;
  if (fill)
  {
    for (int j = 0; j < h; j++) hline(x, x + w - 1, y + j, c);
    return;
  }
  hline(x, x + w - 1, y, c);
  hline(x, x + w - 1, y + h - 1, c);
  for (int j = 1; j < h - 1; j++)
  {
    m42_pset(x, y + j, c);
    m42_pset(x + w - 1, y + j, c);
  }
}

void m42_circ(int cx, int cy, int r, int c, int fill)
{
  if (r < 0) return;
  int x = r, y = 0, err = 1 - r;
  while (x >= y)
  {
    if (fill)
    {
      hline(cx - x, cx + x, cy + y, c);
      hline(cx - x, cx + x, cy - y, c);
      hline(cx - y, cx + y, cy + x, c);
      hline(cx - y, cx + y, cy - x, c);
    }
    else
    {
      m42_pset(cx + x, cy + y, c); m42_pset(cx - x, cy + y, c);
      m42_pset(cx + x, cy - y, c); m42_pset(cx - x, cy - y, c);
      m42_pset(cx + y, cy + x, c); m42_pset(cx - y, cy + x, c);
      m42_pset(cx + y, cy - x, c); m42_pset(cx - y, cy - x, c);
    }
    y++;
    if (err < 0) err += 2 * y + 1;
    else { x--; err += 2 * (y - x) + 1; }
  }
}

/* poly 채우기 (double, 옛 길) — 좌표가 아주 클 때 (|x| 8000 px 넘음) · 64 점 넘을 때만 (테스트가 정수 길과 맞대어 본다). 아래 정수 길과 같은 규칙. */
void m42_poly_dbl(const double *xy, int n, int c)
{
  double ymin = xy[1], ymax = xy[1], xmin = xy[0], xmax = xy[0];
  for (int i = 1; i < n; i++)
  {
    double q = xy[2 * i + 1], p = xy[2 * i];
    if (q < ymin) ymin = q;
    if (q > ymax) ymax = q;
    if (p < xmin) xmin = p;
    if (p > xmax) xmax = p;
  }
  if (xmax < clx0 || xmin > clx1 + 1) return;
  int y0 = (int)floor(ymin), y1 = (int)ceil(ymax);
  if (y0 < cly0) y0 = cly0;
  if (y1 > cly1) y1 = cly1;
  if (y0 > y1) return;
  M42_DRAW(polys, 1);
  M42_DRAW(poly_rows, y1 - y0 + 1);
  M42_DRAW(poly_edges, (y1 - y0 + 1) * n);
  for (int y = y0; y <= y1; y++)
  {
    double py = y + 0.5, xl = 1e9, xr = -1e9;
    for (int i = 0; i < n; i++)
    {
      int    j = (i + 1) % n;
      double ax = xy[2 * i], ay = xy[2 * i + 1], bx = xy[2 * j], by = xy[2 * j + 1];
      if ((ay <= py && by > py) || (by <= py && ay > py))
      {
        double x = ax + (py - ay) * (bx - ax) / (by - ay);
        if (x < xl) xl = x;
        if (x > xr) xr = x;
      }
    }
    if (xl <= xr)
    {
      double fa = ceil(xl - 0.5), fb = floor(xr - 0.5);
      if (fa < 0) fa = 0;
      if (fb > M42_SCREEN_W - 1) fb = M42_SCREEN_W - 1;
      if (fa <= fb) m42_fb_span((int)fa, (int)fb, y, m42_fb_pat(c, y, m42_pat_ox, m42_pat_oy));
    }
  }
}

/* poly 채우기 (정수): 좌표는 1/256 점 (Q8). 기기 M33 에는 double 장치가 없어 (소프트 double 은 줄마다 변마다 수백 사이클)
 * 변마다 교점을 몫 · 나머지로 한 줄씩 정확히 따라간다 — 규칙은 double 길과 같다: 줄 y 의 가운데 (y + 0.5) 를 지나는 변
 * (위 끝 포함 · 아래 끝 뺌) 의 교점 중 가장 왼쪽 xl · 오른쪽 xr, 점 ceil(xl − 0.5) ~ floor(xr − 0.5).
 * 교점을 유리수 그대로 비교 · 반올림해서 정수 · 1/256 꼭짓점이면 double 길과 점 하나까지 같다. */
typedef struct
{
  int     ylo, yhi; /* 이 변이 지나는 줄 (안쪽 끝 포함) */
  int32_t q, r, d;  /* 지금 줄 교점 (Q8) = q + r / d, 0 ≤ r < d */
  int32_t dq, dr;   /* 한 줄마다 */
} pedge_t;

#define FLOOR256(v) ((v) >> 8) /* 산술 밀기 = 내림 */

static int rat_lt(int32_t qa, int32_t ra, int32_t da, int32_t qb, int32_t rb, int32_t db)
{
  if (qa != qb) return qa < qb;
  return (int64_t)ra * db < (int64_t)rb * da;
}

void m42_poly_fx(const int32_t *xy, int n, int c)
{
  if (n < 1) return;
  int32_t ymin = xy[1], ymax = xy[1], xmin = xy[0], xmax = xy[0];
  for (int i = 1; i < n; i++)
  {
    int32_t q = xy[2 * i + 1], p = xy[2 * i];
    if (q < ymin) ymin = q;
    if (q > ymax) ymax = q;
    if (p < xmin) xmin = p;
    if (p > xmax) xmax = p;
  }
  /* 그리기 사각형 밖 줄 · 밖 다각형은 계산하지 않는다 (가로줄이 어차피 잘린다) */
  if (xmax < clx0 * 256 || xmin > (clx1 + 1) * 256) return;
  int y0 = FLOOR256(ymin), y1 = -FLOOR256(-ymax);
  if (y0 < cly0) y0 = cly0;
  if (y1 > cly1) y1 = cly1;
  if (y0 > y1) return; /* 화면 위 · 아래 밖 */
  M42_DRAW(polys, 1);
  M42_DRAW(poly_rows, y1 - y0 + 1);
  M42_DRAW(poly_edges, (y1 - y0 + 1) * n);
  pedge_t e[64];
  int     ne = 0;
  for (int i = 0; i < n && ne < 64; i++)
  {
    int     j  = (i + 1) % n;
    int32_t ax = xy[2 * i], ay = xy[2 * i + 1], bx = xy[2 * j], by = xy[2 * j + 1];
    if (ay == by) continue;
    int32_t lo = ay < by ? ay : by, hi = ay < by ? by : ay;
    /* lo ≤ y·256 + 128 < hi */
    int ylo = -FLOOR256(-(lo - 128)), yhi = -FLOOR256(-(hi - 128)) - 1;
    if (ylo < y0) ylo = y0;
    if (yhi > y1) yhi = y1;
    if (ylo > yhi) continue;
    pedge_t *g = &e[ne++];
    /* 줄 ylo 의 교점 x = ax + (py − ay)·(bx − ax) / (by − ay) — 분모를 양수로 맞춰 몫 (내림) · 나머지 */
    int64_t num = ((int64_t)ylo * 256 + 128 - ay) * (int64_t)(bx - ax);
    int32_t st  = 256 * (bx - ax); /* 한 줄 (py + 256) 마다 분자 증가 (|bx − ax| < 2^22 라 int32) */
    int32_t den = by - ay;
    if (den < 0) { den = -den; num = -num; st = -st; }
    if (num > -(1 << 30) && num < (1 << 30)) /* 보통: 32 비트 나누기 (M33 장치 나누기, 64 비트는 소프트웨어) */
    {
      int32_t n32 = (int32_t)num, fq = n32 >= 0 ? n32 / den : -((-n32 + den - 1) / den);
      g->q = ax + fq;
      g->r = n32 - fq * den;
    }
    else
    {
      int64_t fq = num >= 0 ? num / den : -((-num + den - 1) / den);
      g->q       = ax + (int32_t)fq;
      g->r       = (int32_t)(num - fq * den);
    }
    int32_t sq = st >= 0 ? st / den : -((-st + den - 1) / den);
    g->d       = den;
    g->dq      = sq;
    g->dr      = st - sq * den;
    if (ylo == yhi) g->dq = g->dr = 0; /* 한 줄뿐 (거의 가로인 변은 한 줄 증가가 int32 를 넘을 수 있다) */
    g->ylo = ylo;
    g->yhi = yhi;
  }
  /* 회색 무늬는 4 줄마다 되풀이 → 줄마다 만들지 않고 네 줄 몫을 먼저 (줄 y 는 pats[y & 3]) */
  uint8_t pats[4];
  for (int i = 0; i < 4; i++) pats[(y0 + i) & 3] = m42_fb_pat(c, y0 + i, m42_pat_ox, m42_pat_oy);
  for (int y = y0; y <= y1; y++)
  {
    int     found = 0;
    int32_t lq = 0, lr = 0, ld = 1, rq = 0, rr = 0, rd = 1;
    for (int k = 0; k < ne; k++)
    {
      pedge_t *g = &e[k];
      if (y < g->ylo || y > g->yhi) continue;
      if (!found || rat_lt(g->q, g->r, g->d, lq, lr, ld)) { lq = g->q; lr = g->r; ld = g->d; }
      if (!found || rat_lt(rq, rr, rd, g->q, g->r, g->d)) { rq = g->q; rr = g->r; rd = g->d; }
      found = 1;
      g->q += g->dq;
      g->r += g->dr;
      if (g->r >= g->d) { g->r -= g->d; g->q++; }
    }
    if (!found) continue;
    /* fa = ceil((xl − 128) / 256), fb = floor((xr − 128) / 256) — xl = lq + lr/ld */
    int32_t t  = lq - 128;
    int     fa = lr == 0 ? -FLOOR256(-t) : FLOOR256(t) + 1;
    int     xb = FLOOR256(rq - 128);
    /* 가로줄 (m42_fb_span 과 같은 결과 — 줄 y 는 이미 그리기 사각형 안) */
    if (fa < clx0) fa = clx0;
    if (xb > clx1) xb = clx1;
    if (fa > xb) continue;
    uint8_t *row = &fb[y * M42_FB_STRIDE];
    int      b0 = fa >> 3, b1 = xb >> 3;
    uint8_t  pat = pats[y & 3];
    M42_DRAW(span_bytes, b1 - b0 + 1); /* 줄 몫은 poly_rows 에 (가로줄 span 으로 세지 않는다) */
    uint8_t m0 = (uint8_t)(0xFFu >> (fa & 7)), m1 = (uint8_t)(0xFF00u >> ((xb & 7) + 1));
    if (b0 == b1) { put8(&row[b0], m0 & m1, pat); continue; }
    put8(&row[b0], m0, pat);
    for (int b = b0 + 1; b < b1; b++) row[b] = pat; /* 컴파일러가 memset 으로 */
    put8(&row[b1], m1, pat);
  }
}

void m42_poly(const double *xy, int n, int c, int fill)
{
  if (n < 1) return;
  if (!fill)
  {
    for (int i = 0; i < n; i++)
    {
      int j = (i + 1) % n;
      line_d(xy[2 * i], xy[2 * i + 1], xy[2 * j], xy[2 * j + 1], c);
    }
    return;
  }
  int32_t fx[128];
  if (n > 64)
  {
    m42_poly_dbl(xy, n, c);
    return;
  }
  for (int i = 0; i < 2 * n; i++)
  {
    double v = xy[i];
    if (!(v > -8000.0 && v < 8000.0)) /* 아주 큰 좌표 (Q8 이 넘친다) · NaN */
    {
      m42_poly_dbl(xy, n, c);
      return;
    }
    fx[i] = (int32_t)floor(v * 256.0 + 0.5);
  }
  m42_poly_fx(fx, n, c);
}

/* ── fog ──────────────────────────────────────────────────── */
static const uint8_t bayer8[8][8] = {
  {  0, 32,  8, 40,  2, 34, 10, 42 }, { 48, 16, 56, 24, 50, 18, 58, 26 },
  { 12, 44,  4, 36, 14, 46,  6, 38 }, { 60, 28, 52, 20, 62, 30, 54, 22 },
  {  3, 35, 11, 43,  1, 33,  9, 41 }, { 51, 19, 59, 27, 49, 17, 57, 25 },
  { 15, 47,  7, 39, 13, 45,  5, 37 }, { 63, 31, 55, 23, 61, 29, 53, 21 },
};
static int8_t fog_noise[64 * 64] M42_FOG_ATTR; /* 결 잡음 × 32 */
static float  fog_pow[257] M42_FOG_ATTR;       /* t^1.2, t = i / 256 */
static int    fog_ready;

/* 결 잡음: LCG 64×64 를 5×5 상자 평균. 줄 순서로 만들며 처음 네 줄 (아래쪽이 감싸 쓴다) 과 최근 다섯 줄만 둔다
 * (64×64 float 버퍼 16 KB 를 쓰지 않게 — 2026-12-18, 값 · 더하는 순서는 그대로라 결과가 같다). */
static float fog_rows[9][64]; /* 0 ~ 3 = 줄 0 ~ 3, 4 ~ 8 = 줄 r (r % 5) */

static const float *fog_row(int r)
{
  r &= 63;
  return r < 4 ? fog_rows[r] : fog_rows[4 + r % 5];
}

static void fog_blur_row(int y)
{
  for (int x = 0; x < 64; x++)
  {
    float a = 0;
    for (int j = -2; j <= 2; j++)
    {
      const float *row = fog_row(y + j);
      for (int i = -2; i <= 2; i++) a += row[(x + i) & 63];
    }
    float v = (a / 25.0f - 0.5f) * 17.3f * 32.0f;
    fog_noise[y * 64 + x] = (int8_t)(v > 127 ? 127 : v < -127 ? -127 : lrintf(v));
  }
}

static void fog_init(void)
{
  uint32_t s = 12345;
  for (int r = 0; r < 64; r++)
  {
    float *row = r < 4 ? fog_rows[r] : fog_rows[4 + r % 5];
    for (int x = 0; x < 64; x++)
    {
      s      = (s * 1103515245u + 12345u) & 0x7fffffffu;
      row[x] = (float)s / (float)0x7fffffff;
    }
    if (r >= 4) fog_blur_row(r - 2); /* 줄 r − 4 ~ r 가 있다 */
  }
  /* 감싸는 줄: 62 · 63 (줄 60 ~ 63 · 0 ~ 1), 0 · 1 (줄 62 ~ 63 · 0 ~ 3) */
  for (int y = 62; y < 66; y++) fog_blur_row(y & 63);
  for (int i = 0; i <= 256; i++) fog_pow[i] = powf((float)i / 256.0f, 1.2f);
  fog_ready = 1;
}

void m42_fog(const float *b, int n, int c, float jitter, float vmax)
{
  if (n <= 0) return;
  if (!fog_ready) fog_init();
  /* 전체 범위 (clip 안) */
  float fx0 = 1e9f, fy0 = 1e9f, fx1 = -1e9f, fy1 = -1e9f;
  for (int k = 0; k < n; k++)
  {
    const float *e = &b[k * 5];
    if (e[2] <= 0 || e[3] <= 0 || e[4] == 0) continue;
    if (e[0] - e[2] < fx0) fx0 = e[0] - e[2];
    if (e[0] + e[2] > fx1) fx1 = e[0] + e[2];
    if (e[1] - e[3] < fy0) fy0 = e[1] - e[3];
    if (e[1] + e[3] > fy1) fy1 = e[1] + e[3];
  }
  if (fx0 > fx1) return;
  int x0 = (int)floorf(fx0), x1 = (int)ceilf(fx1), y0 = (int)floorf(fy0), y1 = (int)ceilf(fy1);
  if (x0 < clx0) x0 = clx0;
  if (x1 > clx1) x1 = clx1;
  if (y0 < cly0) y0 = cly0;
  if (y1 > cly1) y1 = cly1;
  if (x0 > x1 || y0 > y1) return;

  float row[M42_SCREEN_W];
  float jit = jitter / 32.0f;
  for (int y = y0; y <= y1; y++)
  {
    int lo = x1 + 1, hi = x0 - 1;
    for (int k = 0; k < n; k++)
    {
      const float *e = &b[k * 5];
      if (e[2] <= 0 || e[3] <= 0 || e[4] == 0) continue;
      float dy = ((float)y - e[1]) / e[3];
      float ty = dy * dy;
      if (ty >= 1.0f) continue;
      float w  = e[2] * sqrtf(1.0f - ty);
      int   a  = (int)ceilf(e[0] - w), z = (int)floorf(e[0] + w);
      if (a < x0) a = x0;
      if (z > x1) z = x1;
      M42_DRAW(fog_rows, 1);
      if (a > z) continue;
      M42_DRAW(fog_px, z - a + 1);
      /* 새로 넓어진 칸은 0 으로 */
      if (lo > hi) { for (int x = a; x <= z; x++) row[x] = 0; lo = a; hi = z; }
      else
      {
        for (int x = a; x < lo; x++) row[x] = 0;
        for (int x = hi + 1; x <= z; x++) row[x] = 0;
        if (a < lo) lo = a;
        if (z > hi) hi = z;
      }
      float irx = 1.0f / e[2], amp = e[4];
      for (int x = a; x <= z; x++)
      {
        float dx = ((float)x - e[0]) * irx;
        float r2 = dx * dx + ty;
        if (r2 < 1.0f)
        {
          float t = (1.0f - r2) * 256.0f;
          int   i = (int)t;
          row[x] += (fog_pow[i] + (fog_pow[i + (i < 256)] - fog_pow[i]) * (t - (float)i)) * amp;
        }
      }
    }
    if (lo > hi) continue;
    M42_DRAW(fog_px, hi - lo + 1);
    const uint8_t *bz = bayer8[(y - m42_pat_oy) & 7];
    const int8_t  *nz = &fog_noise[((y - m42_pat_oy) & 63) * 64];
    uint8_t       *line = &fb[y * M42_FB_STRIDE];
    for (int x = lo; x <= hi; x++)
    {
      float d = row[x];
      if (d <= 0) continue;
      float v = d * (1.0f + jit * (float)nz[(x - m42_pat_ox) & 63]);
      if (v > vmax) v = vmax;
      if (v * 64.0f > (float)bz[(x - m42_pat_ox) & 7] + 0.5f)
      {
        uint8_t m = (uint8_t)(0x80u >> (x & 7));
        if (c) line[x >> 3] |= m;
        else   line[x >> 3] &= (uint8_t)~m;
      }
    }
  }
}
