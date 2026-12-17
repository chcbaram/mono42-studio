/* 스프라이트: 글자 격자로 정의하고, 이름으로 그린다. 비트맵은 정적 공간 하나에 쌓는다.
 * 한 점 = 코드 0 투명, 1 흰색, 2 회색 25%, 3 회색 50%, 4 회색 75%, 5 검정 — 줄마다 비트 평면 3 장 (3 비트 / 점, 줄은 바이트 단위).
 * 그릴 때 바이트 단위로 코드별 마스크를 만들어 찍는다 (점마다 풀지 않는다). */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

typedef struct
{
  char     name[M42_SPR_NAME_MAX + 1];
  uint16_t w, h;
  uint32_t off;   /* pool 안 위치 */
  uint32_t size;  /* 차지한 바이트 */
} spr_t;

static spr_t    sprs[M42_SPR_MAX] M42_SPR_TABLE_ATTR;
static int      spr_count;
static uint8_t  pool[M42_SPR_POOL_BYTES] M42_SPR_POOL_ATTR;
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

/* 한 줄 = 비트 평면 3 장 (코드의 비트 0 · 1 · 2, 각 nb 바이트, MSB = 왼쪽). 그릴 때 바이트 단위로 코드별 마스크를 만든다. */
static inline int row_bytes(int w) { return (w + 7) >> 3; }

static uint8_t get_code(const spr_t *s, const uint8_t *data, int ix, int iy)
{
  int            nb = row_bytes(s->w);
  const uint8_t *r  = data + (size_t)iy * 3 * nb + (ix >> 3);
  int            sh = 7 - (ix & 7);
  return (uint8_t)(((r[0] >> sh) & 1) | (((r[nb] >> sh) & 1) << 1) | (((r[2 * nb] >> sh) & 1) << 2));
}

/* 이름 자리 · 그림 공간을 잡고 (같은 이름 · 같은 크기 이하면 다시 쓴다) 비운 비트 평면을 돌려준다. 실패 = NULL (*err). */
static uint8_t *spr_alloc(const char *name, int w, int h, int *err)
{
  *err = 0;
  if (w <= 0 || h <= 0 || w > M42_SPR_W_MAX || h > M42_SPR_H_MAX)
  {
    *err = -2;
    return NULL;
  }
  int      nb   = row_bytes(w);
  uint32_t need = (uint32_t)h * 3u * (uint32_t)nb;

  spr_t *s = find(name);
  if (!(s && s->size >= need)) /* 같은 이름 · 같은 크기 이하면 자리를 다시 쓴다 */
  {
    if ((!s && spr_count >= M42_SPR_MAX) || pool_used + need > M42_SPR_POOL_BYTES)
    {
      *err = -1;
      return NULL;
    }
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
  return data;
}

static inline void put_code(uint8_t *data, int nb, int x, int y, uint8_t code)
{
  uint8_t *r = data + (size_t)y * 3 * nb;
  uint8_t  m = (uint8_t)(0x80u >> (x & 7));
  if (code & 1) r[x >> 3] |= m;
  if (code & 2) r[nb + (x >> 3)] |= m;
  if (code & 4) r[2 * nb + (x >> 3)] |= m;
}

int m42_spr_def(const char *name, int w, int h, const char *rows)
{
  int      err;
  uint8_t *data = spr_alloc(name, w, h, &err);
  if (!data) return err;
  int nb = row_bytes(w);
  for (int y = 0; y < h; y++)
    for (int x = 0; x < w; x++) put_code(data, nb, x, y, char_code(rows[y * w + x]));
  return 0;
}

int m42_spr_capture(const char *name, int x, int y, int w, int h, int key)
{
  int      err;
  uint8_t *data = spr_alloc(name, w, h, &err);
  if (!data) return err;
  int nb = row_bytes(w);
  for (int sy = 0; sy < h; sy++)
    for (int sx = 0; sx < w; sx++)
    {
      int px = x + sx, py = y + sy;
      if (px < 0 || py < 0 || px >= M42_SCREEN_W || py >= M42_SCREEN_H) continue; /* 화면 밖 = 투명 */
      int v = m42_pget(px, py);
      if (v == key) continue;
      put_code(data, nb, sx, sy, v ? 5 : 1);
    }
  return 0;
}

int m42_spr_find(const char *name)
{
  spr_t *s = find(name);
  return s ? (int)(s - sprs) : -1;
}

void m42_spr_size(int idx, int *w, int *h)
{
  int ok = idx >= 0 && idx < spr_count;
  if (w) *w = ok ? sprs[idx].w : 0;
  if (h) *h = ok ? sprs[idx].h : 0;
}

int m42_spr(const char *name, int x, int y, int flip, int scale)
{
  return m42_spr_draw(m42_spr_find(name), x, y, flip, scale);
}

int m42_spr_draw(int idx, int x, int y, int flip, int scale)
{
  if (idx < 0 || idx >= spr_count) return -1;
  const spr_t *s = &sprs[idx];
  if (scale < 1) scale = 1;
  /* 화면 밖이면 건너뛴다 (맵은 보이는 칸만 부르지만 가장자리 칸이 걸친다) */
  if (x >= M42_SCREEN_W || y >= M42_SCREEN_H || x + s->w * scale <= 0 || y + s->h * scale <= 0) return 0;
  /* 그리기 사각형 밖이면 줄을 풀지 않는다 */
  if (x > m42_clx1 || x + s->w * scale - 1 < m42_clx0 || y > m42_cly1 || y + s->h * scale - 1 < m42_cly0) return 0;
  const uint8_t *data = &pool[s->off];
  int            nb   = row_bytes(s->w);

  if (scale == 1)
  {
    /* 줄마다 평면 3 장에서 코드별 마스크 (1 흰색 · 2 · 3 · 4 회색 · 5 검정) 를 바이트로 만들어 찍는다 */
    uint8_t mk[6][M42_SPR_W_MAX / 8 + 1];
    uint8_t tmp[3][M42_SPR_W_MAX / 8 + 1];
    int     pad = nb * 8 - s->w; /* 마지막 바이트의 남는 비트 */
    for (int sy = 0; sy < s->h; sy++)
    {
      int py = y + sy;
      if (py < m42_cly0) continue;
      if (py > m42_cly1) break;
      int            iy = (flip & 2) ? s->h - 1 - sy : sy;
      const uint8_t *r  = data + (size_t)iy * 3 * nb;
      M42_DRAW(spr_rows, 1);
      const uint8_t *p0 = r, *p1 = r + nb, *p2 = r + 2 * nb;
      if (flip & 1)
      {
        /* 좌우 뒤집기: 바이트 순서 · 비트 순서를 뒤집고 남는 비트만큼 왼쪽으로 민다 */
        for (int k = 0; k < 3; k++)
        {
          const uint8_t *src = r + k * nb;
          for (int b = 0; b < nb; b++) tmp[k][b] = m42_rev8[src[nb - 1 - b]];
          if (pad)
            for (int b = 0; b < nb; b++)
              tmp[k][b] = (uint8_t)((tmp[k][b] << pad) | (b + 1 < nb ? tmp[k][b + 1] >> (8 - pad) : 0));
        }
        p0 = tmp[0], p1 = tmp[1], p2 = tmp[2];
      }
      uint8_t used = 0;
      for (int b = 0; b < nb; b++)
      {
        uint8_t a = p0[b], c = p1[b], d = p2[b];
        uint8_t m1 = (uint8_t)(a & ~c & ~d), m2 = (uint8_t)(~a & c & ~d), m3 = (uint8_t)(a & c & ~d);
        uint8_t m4 = (uint8_t)(~a & ~c & d), m5 = (uint8_t)(a & ~c & d);
        mk[1][b] = m1, mk[2][b] = m2, mk[3][b] = m3, mk[4][b] = m4, mk[5][b] = m5;
        used |= (uint8_t)((m1 ? 2 : 0) | (m2 ? 4 : 0) | (m3 ? 8 : 0) | (m4 ? 16 : 0) | (m5 ? 32 : 0));
      }
      for (int code = 1; code <= 5; code++)
        if (used & (1u << code)) m42_fb_bits(x, py, mk[code], s->w, m42_fb_pat(code_color[code], py, x, y));
    }
    return 0;
  }

  for (int sy = 0; sy < s->h; sy++)
  {
    int iy = (flip & 2) ? s->h - 1 - sy : sy;
    for (int dy = 0; dy < scale; dy++)
    {
      int py = y + sy * scale + dy;
      if (py < m42_cly0 || py > m42_cly1) continue;
      uint8_t pat[6];
      for (int code = 1; code <= 5; code++) pat[code] = m42_fb_pat(code_color[code], py, x, y);
      for (int sx = 0; sx < s->w; sx++)
      {
        int     ix   = (flip & 1) ? s->w - 1 - sx : sx;
        uint8_t code = get_code(s, data, ix, iy);
        if (code == 0) continue;
        int px = x + sx * scale;
        m42_fb_span(px, px + scale - 1, py, pat[code]);
      }
    }
  }
  return 0;
}
