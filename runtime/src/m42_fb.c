/* 1비트 프레임버퍼 — 점 · 선 · 사각형 · 원. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

static uint8_t fb[M42_FB_BYTES];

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
    memset(fb, c ? 0xFF : 0x00, sizeof(fb));
    return;
  }
  /* 회색: 무늬가 4픽셀마다 되풀이되므로 줄마다 한 바이트 무늬로 채운다 */
  for (int y = 0; y < M42_SCREEN_H; y++)
  {
    uint8_t b = 0;
    for (int x = 0; x < 8; x++)
      if (ink(x, y, c, 0, 0)) b |= (uint8_t)(0x80u >> x);
    memset(&fb[y * M42_FB_STRIDE], b, M42_FB_STRIDE);
  }
}

void m42_pset_at(int x, int y, int c, int ax, int ay)
{
  if (x < 0 || y < 0 || x >= M42_SCREEN_W || y >= M42_SCREEN_H) return;
  uint8_t *p = &fb[y * M42_FB_STRIDE + (x >> 3)];
  uint8_t  m = (uint8_t)(0x80u >> (x & 7));
  if (ink(x, y, c, ax, ay)) *p |= m;
  else                      *p &= (uint8_t)~m;
}

void m42_pset(int x, int y, int c)
{
  m42_pset_at(x, y, c, 0, 0);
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
  if (y < 0 || y >= M42_SCREEN_H) return;
  if (x0 > x1) { int t = x0; x0 = x1; x1 = t; }
  if (x0 < 0) x0 = 0;
  if (x1 >= M42_SCREEN_W) x1 = M42_SCREEN_W - 1;
  if (x0 > x1) return;
  uint8_t *row = &fb[y * M42_FB_STRIDE];
  int      b0 = x0 >> 3, b1 = x1 >> 3;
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
  if (y < 0 || y >= M42_SCREEN_H || w <= 0) return;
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
      if (bx >= 0 && m) put8(&row[bx], m, pat);
      if (sh)
      {
        uint8_t m2 = (uint8_t)(src << (8 - sh));
        if (bx + 1 >= 0 && bx + 1 < M42_FB_STRIDE && m2) put8(&row[bx + 1], m2, pat);
      }
    }
  }
}

/* 가로줄 (사각형 채우기 · 원 채우기의 바탕). */
static void hline(int x0, int x1, int y, int c)
{
  if (y < 0 || y >= M42_SCREEN_H) return;
  m42_fb_span(x0, x1, y, m42_fb_pat(c, y, 0, 0));
}

void m42_line(int x0, int y0, int x1, int y1, int c)
{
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

void m42_poly(const double *xy, int n, int c, int fill)
{
  if (n < 1) return;
  if (!fill)
  {
    for (int i = 0; i < n; i++)
    {
      int j = (i + 1) % n;
      m42_line((int)xy[2 * i], (int)xy[2 * i + 1], (int)xy[2 * j], (int)xy[2 * j + 1], c);
    }
    return;
  }
  double ymin = xy[1], ymax = xy[1];
  for (int i = 1; i < n; i++)
  {
    double q = xy[2 * i + 1];
    if (q < ymin) ymin = q;
    if (q > ymax) ymax = q;
  }
  int y0 = (int)floor(ymin), y1 = (int)ceil(ymax);
  if (y0 < 0) y0 = 0;
  if (y1 > M42_SCREEN_H - 1) y1 = M42_SCREEN_H - 1;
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
      if (fa <= fb) m42_fb_span((int)fa, (int)fb, y, m42_fb_pat(c, y, 0, 0));
    }
  }
}
