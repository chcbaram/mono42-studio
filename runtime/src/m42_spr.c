/* 스프라이트: 글자 격자로 정의하고, 이름으로 그린다. 비트맵은 정적 공간 하나에 쌓는다. */
#include <string.h>

#include "m42.h"

typedef struct
{
  char     name[M42_SPR_NAME_MAX + 1];
  uint16_t w, h;
  uint32_t off;   /* pool 안 위치: 색 비트맵 다음에 마스크 비트맵 (각 stride*h 바이트) */
} spr_t;

static spr_t   sprs[M42_SPR_MAX];
static int     spr_count;
static uint8_t pool[M42_SPR_POOL_BYTES];
static uint32_t pool_used;

void m42_spr_clear(void)
{
  spr_count = 0;
  pool_used = 0;
}

static spr_t *find(const char *name)
{
  for (int i = 0; i < spr_count; i++)
    if (strcmp(sprs[i].name, name) == 0) return &sprs[i];
  return NULL;
}

int m42_spr_def(const char *name, int w, int h, const char *rows)
{
  if (w <= 0 || h <= 0 || w > M42_SPR_SIZE_MAX || h > M42_SPR_SIZE_MAX) return -2;
  uint32_t stride = (uint32_t)(w + 7) / 8;
  uint32_t need   = stride * (uint32_t)h * 2;

  spr_t *s = find(name);
  if (s && (uint32_t)((s->w + 7) / 8) * s->h * 2 >= need)
  {
    /* 같은 이름 · 같은 크기 이하면 자리를 다시 쓴다 */
  }
  else
  {
    if (!s && spr_count >= M42_SPR_MAX) return -1;
    if (pool_used + need > M42_SPR_POOL_BYTES) return -1;
    if (!s)
    {
      s = &sprs[spr_count++];
      strncpy(s->name, name, M42_SPR_NAME_MAX);
      s->name[M42_SPR_NAME_MAX] = '\0';
    }
    s->off = pool_used;
    pool_used += need;
  }
  s->w = (uint16_t)w;
  s->h = (uint16_t)h;

  uint8_t *col  = &pool[s->off];
  uint8_t *mask = col + stride * (uint32_t)h;
  memset(col, 0, stride * (uint32_t)h * 2);
  for (int y = 0; y < h; y++)
    for (int x = 0; x < w; x++)
    {
      char    ch = rows[y * w + x];
      uint8_t m  = (uint8_t)(0x80u >> (x & 7));
      if (ch == '#') { col[y * stride + (x >> 3)] |= m; mask[y * stride + (x >> 3)] |= m; }
      else if (ch == 'o') { mask[y * stride + (x >> 3)] |= m; }
    }
  return 0;
}

int m42_spr(const char *name, int x, int y, int flip, int scale)
{
  spr_t *s = find(name);
  if (!s) return -1;
  if (scale < 1) scale = 1;
  uint32_t       stride = (uint32_t)(s->w + 7) / 8;
  const uint8_t *col    = &pool[s->off];
  const uint8_t *mask   = col + stride * s->h;

  for (int sy = 0; sy < s->h; sy++)
    for (int sx = 0; sx < s->w; sx++)
    {
      int     ix = (flip & 1) ? s->w - 1 - sx : sx;
      int     iy = (flip & 2) ? s->h - 1 - sy : sy;
      uint8_t m  = (uint8_t)(0x80u >> (ix & 7));
      if (!(mask[iy * stride + (ix >> 3)] & m)) continue;
      int c = (col[iy * stride + (ix >> 3)] & m) ? 1 : 0;
      if (scale == 1) m42_pset(x + sx, y + sy, c);
      else m42_rect(x + sx * scale, y + sy * scale, scale, scale, c, 1);
    }
  return 0;
}
