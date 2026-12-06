/*
 * 소리: 합성 채널 M42_SND_CH 개 (네모 · 세모 · 톱니 · 사인 · 잡음) + 음성 채널 하나 (WAV 를 조금씩 읽어 재생).
 *
 *   snd.tone(440, 80)                              -- 440 Hz 를 80 ms (빈 채널에서)
 *   snd.tone(880, 200, { wave = "tri", to = 220 }) -- 880 → 220 Hz 로 미끄러지며
 *   snd.play("C5 E5 G5:200", { len = 80 })         -- 음표 글: 이름 · 옥타브 · :길이(ms), - 쉼표
 *   snd.play("C4 E4 G4 E4", { loop = true, ch = 1, vol = 0.3 })   -- 배경 음악 (멈출 때까지)
 *   snd.voice("v/2343DF17.wav")                    -- 대사 음성 (PCM 8 · 16비트, 모노 · 스테레오, 아무 표본율)
 *   snd.stop() / snd.stop(1) / snd.stop("voice")   -- 모두 · 채널 · 음성 멈춤
 *   snd.busy() / snd.busy(1) / snd.busy("voice")   -- 소리가 나는 중인가
 *   snd.volume(0.5)                                -- 전체 소리 크기 (0 ~ 1), 이전 값을 돌려준다
 *
 * 소리를 만드는 것은 호스트다: 게임 프레임마다 m42_snd_mix(out, n) 으로 n 샘플 (M42_SND_RATE, 모노 16비트).
 * 모든 것이 VM 과 같은 스레드에서 돈다 (잠금 없음). 같은 입력이면 같은 소리 (잡음도 정해진 씨앗).
 * 음성 파일은 호스트의 stream 함수로 조금씩 읽는다 (기기: SD, 시뮬레이터: 프로젝트 파일).
 */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define QMAX      64      /* 채널 하나에 쌓을 수 있는 음표 */
#define AMP       8000    /* 채널 하나 최대 크기 (넷 + 음성을 더해도 잘 넘치지 않게) */
#define FADE      48      /* 시작 · 끝 부드럽게 (샘플, 3 ms) — 딸깍 소리 막기 */
#define VBUF      512     /* 음성 읽기 버퍼 (바이트) */
#define PATH_MAX_ 96

enum { W_SQUARE, W_TRI, W_SAW, W_SINE, W_NOISE };

typedef struct
{
  uint16_t hz, to, ms; /* hz 0 = 쉼표 */
} note_t;

typedef struct
{
  note_t   q[QMAX];
  int      qn, qi, loop;
  int      wave;
  int      vol;       /* 0 ~ 256 */
  int      on;        /* 음표를 재생하는 중 */
  uint32_t phase, inc;
  uint32_t left, total; /* 이 음표의 남은 · 전체 샘플 */
  uint16_t lfsr;
  int16_t  noise;
  uint32_t age;       /* 시작한 차례 (빈 채널이 없을 때 가장 오래된 것을 쓴다) */
} chan_t;

static chan_t   ch[M42_SND_CH];
static uint32_t age_next;
static int      master = 256;

static struct
{
  int      on;
  char     path[PATH_MAX_];
  uint32_t data_off, data_len, pos;     /* 파일 안 데이터 시작 · 길이 · 읽은 바이트 */
  int      chans, bits, vol;
  uint32_t step, frac;                  /* 원본 표본 / 출력 표본 (16.16) */
  uint8_t  buf[VBUF];
  uint32_t buf_n, buf_i;
  int16_t  cur;
} voice;

static m42_stream_fn stream_fn;
static void         *stream_ctx;

static const int16_t sine_tab[64] = {
  0,      3212,   6393,   9512,   12539,  15446,  18204,  20787,  23170,  25329,  27245,  28898,  30273,
  31356,  32137,  32609,  32767,  32609,  32137,  31356,  30273,  28898,  27245,  25329,  23170,  20787,
  18204,  15446,  12539,  9512,   6393,   3212,   0,      -3212,  -6393,  -9512,  -12539, -15446, -18204,
  -20787, -23170, -25329, -27245, -28898, -30273, -31356, -32137, -32609, -32767, -32609, -32137, -31356,
  -30273, -28898, -27245, -25329, -23170, -20787, -18204, -15446, -12539, -9512,  -6393,  -3212,
};

void m42_snd_set_stream(m42_stream_fn fn, void *ctx)
{
  stream_fn  = fn;
  stream_ctx = ctx;
}

void m42_snd_reset(void)
{
  memset(ch, 0, sizeof(ch));
  memset(&voice, 0, sizeof(voice));
  age_next = 0;
  master   = 256;
}

/* ── 합성 ── */

static uint32_t hz_inc(uint32_t hz) { return (uint32_t)(((uint64_t)hz << 32) / M42_SND_RATE); }

static void start_note(chan_t *c)
{
  const note_t *n = &c->q[c->qi];
  c->total = c->left = (uint32_t)n->ms * M42_SND_RATE / 1000u;
  c->inc   = hz_inc(n->hz);
  c->on    = 1;
}

/* 다음 음표로. 없으면 끝 (loop 면 처음부터) */
static void next_note(chan_t *c)
{
  c->qi++;
  if (c->qi >= c->qn)
  {
    if (!c->loop)
    {
      c->on = 0;
      c->qn = c->qi = 0;
      return;
    }
    c->qi = 0;
  }
  start_note(c);
}

static int chan_sample(chan_t *c)
{
  if (!c->on) return 0;
  if (c->left == 0)
  {
    next_note(c);
    if (!c->on) return 0;
  }
  const note_t *n = &c->q[c->qi];
  uint32_t      done = c->total - c->left;
  c->left--;
  if (n->hz == 0) return 0;
  if (n->to && (done & 63) == 0) /* 미끄러지기: 64 샘플마다 높이를 다시 */
  {
    int32_t hz = n->hz + (int32_t)((int64_t)((int32_t)n->to - n->hz) * done / (c->total ? c->total : 1));
    c->inc     = hz_inc(hz > 0 ? (uint32_t)hz : 1u);
  }
  uint32_t prev = c->phase;
  c->phase += c->inc;
  int s;
  switch (c->wave)
  {
  case W_TRI:
  {
    uint32_t p = c->phase >> 16; /* 0 ~ 65535 */
    s          = p < 32768 ? (int)p * 2 - 32768 : 32767 - ((int)p - 32768) * 2;
    break;
  }
  case W_SAW: s = (int)(c->phase >> 16) - 32768; break;
  case W_SINE: s = sine_tab[c->phase >> 26]; break;
  case W_NOISE:
    if (c->phase < prev) /* 한 주기마다 새 값 */
    {
      uint16_t b = (uint16_t)((c->lfsr ^ (c->lfsr >> 1)) & 1u);
      c->lfsr    = (uint16_t)((c->lfsr >> 1) | (b << 14));
      c->noise   = (c->lfsr & 1u) ? 32767 : -32768;
    }
    s = c->noise;
    break;
  default: s = (c->phase & 0x80000000u) ? -32768 : 32767; break;
  }
  int amp = AMP * c->vol / 256;
  if (done < FADE) amp = amp * (int)done / FADE;
  if (c->left < FADE) amp = amp * (int)c->left / FADE;
  return s * amp / 32768;
}

/* 채널 고르기: want (1 ~ M42_SND_CH) 가 있으면 그것, 없으면 빈 채널, 없으면 가장 오래된 것. 0 부터 번호 */
static int pick(int want)
{
  if (want >= 1 && want <= M42_SND_CH) return want - 1;
  int best = 0;
  for (int i = 0; i < M42_SND_CH; i++)
  {
    if (!ch[i].on) return i;
    if (ch[i].age < ch[best].age) best = i;
  }
  return best;
}

static void chan_begin(int i, int wave, int vol, int loop)
{
  chan_t *c = &ch[i];
  c->wave   = wave;
  c->vol    = vol;
  c->loop   = loop;
  c->qi     = 0;
  c->phase  = 0;
  c->lfsr   = 0x7ACE;
  c->age    = ++age_next;
  if (c->qn > 0) start_note(c);
  else c->on = 0;
}

int m42_snd_tone(int chan, uint32_t hz, uint32_t ms, uint32_t to, int wave, int vol)
{
  int i            = pick(chan);
  ch[i].q[0]       = (note_t){ (uint16_t)(hz > 20000 ? 20000 : hz), (uint16_t)(to > 20000 ? 20000 : to),
                               (uint16_t)(ms > 60000 ? 60000 : ms) };
  ch[i].qn         = 1;
  chan_begin(i, wave, vol, 0);
  return i + 1;
}

void m42_snd_stop(int chan)
{
  if (chan == 0)
  {
    for (int i = 0; i < M42_SND_CH; i++) ch[i].on = 0, ch[i].qn = 0;
    voice.on = 0;
  }
  else if (chan > 0 && chan <= M42_SND_CH) ch[chan - 1].on = 0, ch[chan - 1].qn = 0;
  else if (chan < 0) voice.on = 0;
}

int m42_snd_busy(int chan)
{
  if (chan < 0) return voice.on;
  if (chan > 0) return chan <= M42_SND_CH && ch[chan - 1].on;
  for (int i = 0; i < M42_SND_CH; i++)
    if (ch[i].on) return 1;
  return voice.on;
}

/* ── 음성 (WAV) ── */

static uint32_t rd16(const uint8_t *p) { return (uint32_t)p[0] | ((uint32_t)p[1] << 8); }
static uint32_t rd32(const uint8_t *p) { return rd16(p) | (rd16(p + 2) << 16); }

static int sread(uint32_t off, void *buf, uint32_t len)
{
  return stream_fn ? stream_fn(stream_ctx, voice.path, off, buf, len) : -1;
}

/* WAV 머리를 읽는다. 0 성공, 아니면 까닭 */
static const char *voice_open(const char *path)
{
  memset(&voice, 0, sizeof(voice));
  if (strlen(path) >= PATH_MAX_) return "path too long";
  strcpy(voice.path, path);
  uint8_t h[12];
  int     r = sread(0, h, 12);
  if (r < 0) return "no file";
  if (r < 12 || memcmp(h, "RIFF", 4) || memcmp(h + 8, "WAVE", 4)) return "not a WAV file";
  uint32_t off = 12, rate = 0;
  int      fmt_ok = 0;
  for (int guard = 0; guard < 32; guard++)
  {
    uint8_t c[24];
    r = sread(off, c, 24);
    if (r < 8) return "no data chunk";
    uint32_t sz = rd32(c + 4);
    if (!memcmp(c, "fmt ", 4))
    {
      if (r < 24) return "bad fmt chunk";
      if (rd16(c + 8) != 1) return "only PCM WAV";
      voice.chans = (int)rd16(c + 10);
      rate        = rd32(c + 12);
      voice.bits  = (int)rd16(c + 22);
      if (voice.chans < 1 || voice.chans > 2 || (voice.bits != 8 && voice.bits != 16) || rate < 1000 ||
          rate > 96000)
        return "only 8 / 16-bit mono / stereo PCM";
      fmt_ok = 1;
    }
    else if (!memcmp(c, "data", 4))
    {
      if (!fmt_ok) return "data before fmt";
      voice.data_off = off + 8;
      voice.data_len = sz;
      voice.step     = (uint32_t)(((uint64_t)rate << 16) / M42_SND_RATE);
      return NULL;
    }
    off += 8 + sz + (sz & 1u);
  }
  return "no data chunk";
}

/* 원본 표본 하나 (모노로). 끝이면 0 을 돌려주고 on = 0 */
static int16_t voice_frame(void)
{
  int bytes = voice.chans * voice.bits / 8;
  if (voice.buf_i + (uint32_t)bytes > voice.buf_n)
  {
    if (voice.pos >= voice.data_len)
    {
      voice.on = 0;
      return 0;
    }
    uint32_t want = voice.data_len - voice.pos;
    if (want > VBUF) want = VBUF;
    want -= want % (uint32_t)bytes;
    int r = sread(voice.data_off + voice.pos, voice.buf, want);
    if (r < bytes)
    {
      voice.on = 0;
      return 0;
    }
    voice.pos += (uint32_t)r;
    voice.buf_n = (uint32_t)r;
    voice.buf_i = 0;
  }
  const uint8_t *p = voice.buf + voice.buf_i;
  voice.buf_i += (uint32_t)bytes;
  int s;
  if (voice.bits == 16)
  {
    s = (int16_t)rd16(p);
    if (voice.chans == 2) s = (s + (int16_t)rd16(p + 2)) / 2;
  }
  else
  {
    s = ((int)p[0] - 128) << 8;
    if (voice.chans == 2) s = (s + (((int)p[1] - 128) << 8)) / 2;
  }
  return (int16_t)s;
}

static int voice_sample(void)
{
  if (!voice.on) return 0;
  /* 출력 한 샘플마다 원본을 step 만큼 나아간다 (가장 가까운 표본) */
  voice.frac += voice.step;
  while (voice.frac >= 0x10000u && voice.on)
  {
    voice.cur = voice_frame();
    voice.frac -= 0x10000u;
  }
  return voice.cur * voice.vol / 256;
}

int m42_snd_voice(const char *path, int vol, const char **why)
{
  const char *e = voice_open(path);
  if (e)
  {
    voice.on = 0;
    if (why) *why = e;
    return 0;
  }
  voice.vol  = vol;
  voice.frac = voice.step < 0x10000u ? 0x10000u - voice.step : 0; /* 첫 출력에서 첫 표본을 읽는다 */
  voice.on   = 1;
  return 1;
}

void m42_snd_mix(int16_t *out, int n)
{
  for (int k = 0; k < n; k++)
  {
    int s = 0;
    for (int i = 0; i < M42_SND_CH; i++) s += chan_sample(&ch[i]);
    s += voice_sample();
    s = s * master / 256;
    out[k] = (int16_t)(s > 32767 ? 32767 : s < -32768 ? -32768 : s);
  }
}

/* ── Lua ── */

static int opt_vol(lua_State *l, int t, const char *k, int def)
{
  if (!lua_istable(l, t)) return def;
  lua_getfield(l, t, k);
  int v = def;
  if (!lua_isnil(l, -1))
  {
    lua_Number x = luaL_checknumber(l, -1);
    v            = x <= 0 ? 0 : x >= 1 ? 256 : (int)(x * 256);
  }
  lua_pop(l, 1);
  return v;
}

/* 수 (소수면 반올림 — 계산한 Hz · ms 를 그대로 넘겨도 되게) */
static lua_Integer check_round(lua_State *l, int i)
{
  lua_Number v = luaL_checknumber(l, i);
  luaL_argcheck(l, v > -1e9 && v < 1e9, i, "number out of range");
  return (lua_Integer)(v < 0 ? v - 0.5 : v + 0.5);
}

static lua_Integer opt_int(lua_State *l, int t, const char *k, lua_Integer def)
{
  if (!lua_istable(l, t)) return def;
  lua_getfield(l, t, k);
  lua_Integer v = lua_isnil(l, -1) ? def : check_round(l, -1);
  lua_pop(l, 1);
  return v;
}

static int opt_wave(lua_State *l, int t)
{
  static const char *const names[] = { "square", "tri", "saw", "sine", "noise", NULL };
  if (!lua_istable(l, t)) return W_SQUARE;
  lua_getfield(l, t, "wave");
  int w = W_SQUARE;
  if (!lua_isnil(l, -1))
  {
    const char *s = luaL_checkstring(l, -1);
    for (w = 0; names[w] && strcmp(names[w], s); w++) {}
    if (!names[w]) return luaL_error(l, "snd: wave must be square, tri, saw, sine or noise (got '%s')", s);
  }
  lua_pop(l, 1);
  return w;
}

static int opt_ch(lua_State *l, int t)
{
  lua_Integer c = opt_int(l, t, "ch", 0);
  if (c < 0 || c > M42_SND_CH) return luaL_error(l, "snd: ch must be 1 ~ %d", M42_SND_CH);
  return (int)c;
}

/* snd.tone(hz, ms, [opt]) → 채널 */
static int l_tone(lua_State *l)
{
  lua_Integer hz = check_round(l, 1), ms = check_round(l, 2);
  luaL_argcheck(l, hz >= 0, 1, "hz must be >= 0");
  luaL_argcheck(l, ms >= 0, 2, "ms must be >= 0");
  lua_Integer to = opt_int(l, 3, "to", 0);
  lua_pushinteger(l, m42_snd_tone(opt_ch(l, 3), (uint32_t)hz, (uint32_t)ms, (uint32_t)(to > 0 ? to : 0),
                                  opt_wave(l, 3), opt_vol(l, 3, "vol", 128)));
  return 1;
}

/* 음표 이름 → Hz (A4 = 440). 반음 수 = (옥타브 + 1) × 12 + 음 */
static uint32_t note_hz(int semis)
{
  /* 2^(n/12) 를 표 + 옥타브 자리 옮김으로 (C0 = 16.35 Hz 부터) */
  static const uint32_t c0x100[12] = { 4186, 4435, 4699, 4978, 5274, 5588, 5920, 6272, 6645, 7040, 7459, 7902 };
  int oct = semis / 12, n = semis % 12; /* c0x100 = C8 ~ B8 (Hz). C8 = 4186 */
  if (oct >= 8) return oct == 8 ? c0x100[n] : 20000;
  return (c0x100[n] >> (8 - oct)) + ((c0x100[n] >> (7 - oct)) & 1u); /* 반올림 */
}

/* snd.play(notes, [opt]) → 채널 */
static int l_play(lua_State *l)
{
  size_t      len;
  const char *s    = luaL_checklstring(l, 1, &len);
  lua_Integer dflt = opt_int(l, 2, "len", 120);
  luaL_argcheck(l, dflt > 0, 2, "len must be > 0");
  int     wave = opt_wave(l, 2), vol = opt_vol(l, 2, "vol", 128), c = opt_ch(l, 2);
  int     loop = 0;
  note_t  q[QMAX];
  int     qn = 0, oct = 4;
  if (lua_istable(l, 2))
  {
    lua_getfield(l, 2, "loop");
    loop = lua_toboolean(l, -1);
    lua_pop(l, 1);
  }
  const char *p = s, *end = s + len;
  while (p < end)
  {
    while (p < end && (*p == ' ' || *p == ',' || *p == '\n' || *p == '\t')) p++;
    if (p >= end) break;
    const char *tok = p;
    uint32_t    hz  = 0;
    if (*p == '-' || *p == 'r' || *p == 'R') p++;
    else if (*p >= '0' && *p <= '9')
      while (p < end && *p >= '0' && *p <= '9') hz = hz * 10 + (uint32_t)(*p++ - '0');
    else
    {
      static const int base[7] = { 9, 11, 0, 2, 4, 5, 7 }; /* A B C D E F G */
      char             u       = (char)(*p & ~0x20);
      if (u < 'A' || u > 'G') goto bad;
      int n = base[u - 'A'];
      p++;
      if (p < end && *p == '#') n++, p++;
      else if (p < end && *p == 'b') n--, p++;
      if (p < end && *p >= '0' && *p <= '8') oct = *p++ - '0';
      int semis = oct * 12 + n;
      hz        = note_hz(semis < 0 ? 0 : semis);
    }
    lua_Integer ms = dflt;
    if (p < end && *p == ':')
    {
      p++;
      if (p >= end || *p < '0' || *p > '9') goto bad;
      ms = 0;
      while (p < end && *p >= '0' && *p <= '9') ms = ms * 10 + (*p++ - '0');
    }
    if (p < end && *p != ' ' && *p != ',' && *p != '\n' && *p != '\t') goto bad;
    if (qn >= QMAX) return luaL_error(l, "snd.play: too many notes (max %d)", QMAX);
    q[qn++] = (note_t){ (uint16_t)(hz > 20000 ? 20000 : hz), 0, (uint16_t)(ms > 60000 ? 60000 : ms) };
    continue;
  bad:
  {
    const char *e = tok;
    while (e < end && *e != ' ' && *e != ',' && *e != '\n') e++;
    return luaL_error(l, "snd.play: bad note '%s' (like C4 · D#5:200 · - · 440:100)",
                      lua_pushlstring(l, tok, (size_t)(e - tok)));
  }
  }
  int i = pick(c);
  memcpy(ch[i].q, q, sizeof(note_t) * (size_t)qn);
  ch[i].qn = qn;
  chan_begin(i, wave, vol, loop && qn > 0);
  lua_pushinteger(l, i + 1);
  return 1;
}

/* snd.voice(path, [opt]) → true · false, 까닭 */
static int l_voice(lua_State *l)
{
  const char *path = luaL_checkstring(l, 1);
  const char *why  = NULL;
  if (m42_snd_voice(path, opt_vol(l, 2, "vol", 256), &why))
  {
    lua_pushboolean(l, 1);
    return 1;
  }
  lua_pushboolean(l, 0);
  lua_pushstring(l, why);
  return 2;
}

static int which(lua_State *l, int i)
{
  if (lua_isnoneornil(l, i)) return 0;
  if (lua_type(l, i) == LUA_TSTRING)
  {
    if (strcmp(lua_tostring(l, i), "voice") == 0) return -1;
    return luaL_error(l, "snd: channel must be 1 ~ %d or \"voice\"", M42_SND_CH);
  }
  lua_Integer c = luaL_checkinteger(l, i);
  if (c < 1 || c > M42_SND_CH) return luaL_error(l, "snd: channel must be 1 ~ %d or \"voice\"", M42_SND_CH);
  return (int)c;
}

static int l_stop(lua_State *l)
{
  m42_snd_stop(which(l, 1));
  return 0;
}

static int l_busy(lua_State *l)
{
  lua_pushboolean(l, m42_snd_busy(which(l, 1)));
  return 1;
}

static int l_volume(lua_State *l)
{
  lua_pushnumber(l, master / 256.0);
  if (!lua_isnoneornil(l, 1))
  {
    lua_Number v = luaL_checknumber(l, 1);
    master       = v <= 0 ? 0 : v >= 1 ? 256 : (int)(v * 256);
  }
  return 1;
}

void m42_snd_open(lua_State *l)
{
  m42_snd_reset();
  static const luaL_Reg fns[] = {
    { "tone", l_tone }, { "play", l_play },     { "voice", l_voice },   { "stop", l_stop },
    { "busy", l_busy }, { "volume", l_volume }, { NULL, NULL },
  };
  luaL_newlib(l, fns);
  lua_pushinteger(l, M42_SND_RATE);
  lua_setfield(l, -2, "rate");
  lua_setglobal(l, "snd");
}
