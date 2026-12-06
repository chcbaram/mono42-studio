/* 스프라이트: 글자 격자로 정의하고, 이름으로 그린다. 비트맵은 정적 공간 하나에 쌓는다.
 * 한 점 = 4비트 코드: 0 투명, 1 흰색, 2 회색 25%, 3 회색 50%, 4 회색 75%, 5 검정. */
#include <string.h>

#include "m42.h"

typedef struct
{
  char     name[M42_SPR_NAME_MAX + 1];
  uint16_t w, h;
  uint32_t off;   /* pool 안 위치 */
  uint32_t size;  /* 차지한 바이트 */
} spr_t;

static spr_t    sprs[M42_SPR_MAX];
static int      spr_count;
static uint8_t  pool[M42_SPR_POOL_BYTES];
static uint32_t pool_used;

/* 코드 → 그리기 색 */
static const int code_color[6] = { 0, 0, M42_GRAY(4), M42_GRAY(8), M42_GRAY(12), 1 };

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

static uint8_t char_code(char ch)
{
  switch (ch)
  {
    case 'o': return 1;
    case ':': return 2;
    case '+': return 3;
    case '%': return 4;
    case '#': return 5;
    default:  return 0;
  }
}

static uint8_t get_code(const uint8_t *data, uint32_t i)
{
  return (i & 1) ? (data[i >> 1] & 0x0F) : (data[i >> 1] >> 4);
}

int m42_spr_def(const char *name, int w, int h, const char *rows)
{
  if (w <= 0 || h <= 0 || w > M42_SPR_SIZE_MAX || h > M42_SPR_SIZE_MAX) return -2;
  uint32_t need = ((uint32_t)w * (uint32_t)h + 1) / 2;

  spr_t *s = find(name);
  if (!(s && s->size >= need)) /* 같은 이름 · 같은 크기 이하면 자리를 다시 쓴다 */
  {
    if (!s && spr_count >= M42_SPR_MAX) return -1;
    if (pool_used + need > M42_SPR_POOL_BYTES) return -1;
    if (!s)
    {
      s = &sprs[spr_count++];
      strncpy(s->name, name, M42_SPR_NAME_MAX);
      s->name[M42_SPR_NAME_MAX] = '\0';
    }
    s->off  = pool_used;
    s->size = need;
    pool_used += need;
  }
  s->w = (uint16_t)w;
  s->h = (uint16_t)h;

  uint8_t *data = &pool[s->off];
  memset(data, 0, need);
  for (uint32_t i = 0; i < (uint32_t)w * (uint32_t)h; i++)
    data[i >> 1] |= (uint8_t)(char_code(rows[i]) << ((i & 1) ? 0 : 4));
  return 0;
}

int m42_spr(const char *name, int x, int y, int flip, int scale)
{
  spr_t *s = find(name);
  if (!s) return -1;
  if (scale < 1) scale = 1;
  const uint8_t *data = &pool[s->off];

  for (int sy = 0; sy < s->h; sy++)
    for (int sx = 0; sx < s->w; sx++)
    {
      int     ix   = (flip & 1) ? s->w - 1 - sx : sx;
      int     iy   = (flip & 2) ? s->h - 1 - sy : sy;
      uint8_t code = get_code(data, (uint32_t)(iy * s->w + ix));
      if (code == 0) continue;
      int c = code_color[code];
      if (scale == 1)
      {
        m42_pset_at(x + sx, y + sy, c, x, y);
        continue;
      }
      for (int dy = 0; dy < scale; dy++)
        for (int dx = 0; dx < scale; dx++)
          m42_pset_at(x + sx * scale + dx, y + sy * scale + dy, c, x, y);
    }
  return 0;
}
