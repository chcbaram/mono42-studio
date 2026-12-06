/* 1비트 프레임버퍼 — 점 · 선 · 사각형 · 원. */
#include <stdlib.h>
#include <string.h>

#include "m42.h"

static uint8_t fb[M42_FB_BYTES];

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
  memset(fb, c ? 0xFF : 0x00, sizeof(fb));
}

void m42_pset(int x, int y, int c)
{
  if (x < 0 || y < 0 || x >= M42_SCREEN_W || y >= M42_SCREEN_H) return;
  uint8_t *p = &fb[y * M42_FB_STRIDE + (x >> 3)];
  uint8_t  m = (uint8_t)(0x80u >> (x & 7));
  if (c) *p |= m;
  else   *p &= (uint8_t)~m;
}

int m42_pget(int x, int y)
{
  if (x < 0 || y < 0 || x >= M42_SCREEN_W || y >= M42_SCREEN_H) return 0;
  return (fb[y * M42_FB_STRIDE + (x >> 3)] >> (7 - (x & 7))) & 1;
}

/* 가로줄 (사각형 채우기 · 원 채우기의 바탕). */
static void hline(int x0, int x1, int y, int c)
{
  if (y < 0 || y >= M42_SCREEN_H) return;
  if (x0 > x1) { int t = x0; x0 = x1; x1 = t; }
  if (x0 < 0) x0 = 0;
  if (x1 >= M42_SCREEN_W) x1 = M42_SCREEN_W - 1;
  for (int x = x0; x <= x1; x++) m42_pset(x, y, c);
}

void m42_line(int x0, int y0, int x1, int y1, int c)
{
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
