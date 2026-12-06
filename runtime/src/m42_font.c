/* 글자: 영문 8x16, 한글 16x16 (조합형 글꼴, nu40dk-kit han.c 의 UTF-8 경로를 옮김). */
#include <string.h>

#include "m42.h"
#include "m42_font_data.h"

/* UTF-8 한 글자를 읽는다. 돌려주는 값: 다음 위치. 잘못된 바이트는 '?' 로. */
static const char *utf8_next(const char *s, uint32_t *cp)
{
  const uint8_t *p = (const uint8_t *)s;
  if (p[0] < 0x80) { *cp = p[0]; return s + 1; }
  if ((p[0] & 0xE0) == 0xC0 && (p[1] & 0xC0) == 0x80)
  {
    *cp = ((uint32_t)(p[0] & 0x1F) << 6) | (p[1] & 0x3F);
    return s + 2;
  }
  if ((p[0] & 0xF0) == 0xE0 && (p[1] & 0xC0) == 0x80 && (p[2] & 0xC0) == 0x80)
  {
    *cp = ((uint32_t)(p[0] & 0x0F) << 12) | ((uint32_t)(p[1] & 0x3F) << 6) | (p[2] & 0x3F);
    return s + 3;
  }
  if ((p[0] & 0xF8) == 0xF0 && (p[1] & 0xC0) == 0x80 && (p[2] & 0xC0) == 0x80 && (p[3] & 0xC0) == 0x80)
  {
    *cp = ((uint32_t)(p[0] & 0x07) << 18) | ((uint32_t)(p[1] & 0x3F) << 12) | ((uint32_t)(p[2] & 0x3F) << 6) | (p[3] & 0x3F);
    return s + 4;
  }
  *cp = '?';
  return s + 1;
}

/* 한글 음절 하나를 32바이트(16x16) 로 조합한다. */
static void hangul_glyph(uint32_t cp, uint8_t out[32])
{
  uint32_t u   = cp - 0xAC00;
  int      jon = (int)(u % 28);
  u /= 28;
  int jung = (int)(u % 21);
  int cho  = (int)(u / 21);

  cho  = UniChoIdxTbl[cho];
  jung = UniJooIdxTbl[jung];
  jon  = UniJonIdxTbl[jon];

  int cho_type = jon ? ChoTypeCaseJongYes[jung] : ChoTypeCaseJongNo[jung];
  int jung_type = ((cho == 0 || cho == 1 || cho == 16) ? 0 : 1) + (jon ? 2 : 0);
  int jon_type = JonType[jung];

  for (int i = 0; i < 32; i++)
  {
    out[i] = (uint8_t)(han_font[cho_type * 20 + cho][i] | han_font[160 + jung_type * 22 + jung][i]);
    if (jon) out[i] |= han_font[248 + jon_type * 28 + jon][i];
  }
}

/* 글자 하나의 폭. */
static int glyph_w(uint32_t cp)
{
  return (cp >= 0x20 && cp < 0x7F) ? 8 : 16;
}

static void draw_glyph(int x, int y, uint32_t cp, int c)
{
  if (cp >= 0x20 && cp < 0x7F)
  {
    const uint8_t *g = eng_font[cp - 0x20];
    for (int r = 0; r < 16; r++)
      for (int b = 0; b < 8; b++)
        if (g[r] & (0x80 >> b)) m42_pset(x + b, y + r, c);
    return;
  }
  if (cp >= 0xAC00 && cp <= 0xD7A3)
  {
    uint8_t g[32];
    hangul_glyph(cp, g);
    for (int r = 0; r < 16; r++)
      for (int b = 0; b < 16; b++)
        if (g[r * 2 + (b >> 3)] & (0x80 >> (b & 7))) m42_pset(x + b, y + r, c);
    return;
  }
  /* 글꼴에 없는 글자: 빈 상자 */
  m42_rect(x + 2, y + 2, 12, 12, c, 0);
}

int m42_text(int x, int y, const char *s, int c)
{
  int cx = x, w = 0, maxw = 0;
  while (s && *s)
  {
    uint32_t cp;
    s = utf8_next(s, &cp);
    if (cp == '\n')
    {
      y += 16;
      cx = x;
      w = 0;
      continue;
    }
    draw_glyph(cx, y, cp, c);
    cx += glyph_w(cp);
    w += glyph_w(cp);
    if (w > maxw) maxw = w;
  }
  return maxw;
}

int m42_text_width(const char *s)
{
  int w = 0, maxw = 0;
  while (s && *s)
  {
    uint32_t cp;
    s = utf8_next(s, &cp);
    if (cp == '\n') { w = 0; continue; }
    w += glyph_w(cp);
    if (w > maxw) maxw = w;
  }
  return maxw;
}
