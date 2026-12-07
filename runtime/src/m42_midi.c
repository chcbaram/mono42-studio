/*
 * MIDI 파일 재생 (표준 MIDI 파일, 형식 0 · 1). 소리는 악기 음 (m42_snd.c 의 note_on · 파트 16) 으로 낸다.
 *
 *   snd.midi("songs/joy.mid", { loop = true, vol = 0.8, tempo = 1.0 })  -- → true, 길이 (초) | false, 까닭
 *   snd.midi_time()                                                    -- 재생한 시간 (초), 안 하면 nil
 *   snd.stop("midi") / snd.busy("midi")
 *
 * 파일은 통째로 올리지 않는다: 트랙마다 32 바이트씩 호스트의 stream 함수로 읽는다 (음성 WAV 와 같은 길, 기기: SD).
 * 시간은 표본 단위: m42_snd_mix 가 표본마다 m42_midi_sample() 을 불러 tick 을 센다 (프레임 단위면 박자가 흔들린다).
 *
 * 다루는 것: 음 켬 · 끔, 악기 바꿈 (General MIDI 번호 → 가까운 악기, 10 번 채널은 드럼 그대로), 조절 7 (크기) ·
 * 11 (표현) · 64 (서스테인 페달) · 121 (조절 초기화) · 120 · 123 (모두 끔), 피치 벤드 (±2 반음), 템포 메타.
 * 그 밖 (애프터터치 · 시스템 익스클루시브 · 다른 메타) 은 건너뛴다. SMPTE 시간 · 형식 2 는 받지 않는다.
 */
#include <string.h>

#include "m42.h"
#include "m42_internal.h"

#include "lauxlib.h"
#include "lua.h"

#define MTRACKS 16
#define TBUF    32
#define MPATH   96

typedef struct
{
  uint32_t start, end, pos; /* 파일 안 트랙 데이터 [start, end), 읽은 곳 */
  uint32_t next;            /* 다음 이벤트의 tick (절대) */
  uint8_t  run, done;       /* running status */
  uint8_t  buf[TBUF];
  uint8_t  bn, bi;
} mtrack_t;

static struct
{
  int      on, loop, vol; /* vol 0 ~ 256 */
  char     path[MPATH];
  int      ntr;
  mtrack_t tr[MTRACKS];
  uint32_t ppq, tempo;    /* tick / 4분음표, µs / 4분음표 */
  uint32_t tick, speed;   /* 지금 tick, 빠르기 (256 = 1 배) */
  uint64_t acc;
  uint32_t samples, len_ms;
  uint8_t  cc7[16], cc11[16];
} M;

void m42_midi_reset(void) { memset(&M, 0, sizeof(M)); }

/* ── 트랙 읽기 ── */

static int tbyte(mtrack_t *t)
{
  if (t->bi >= t->bn)
  {
    if (t->pos >= t->end) return -1;
    uint32_t n = t->end - t->pos;
    if (n > TBUF) n = TBUF;
    int r = m42_snd_read(M.path, t->pos, t->buf, n);
    if (r <= 0) return -1;
    t->pos += (uint32_t)r;
    t->bn = (uint8_t)r;
    t->bi = 0;
  }
  return t->buf[t->bi++];
}

static int tvar(mtrack_t *t, uint32_t *v) /* 가변 길이 수 */
{
  *v = 0;
  for (int i = 0; i < 4; i++)
  {
    int b = tbyte(t);
    if (b < 0) return -1;
    *v = (*v << 7) | (uint32_t)(b & 0x7F);
    if (!(b & 0x80)) return 0;
  }
  return -1;
}

static void tskip(mtrack_t *t, uint32_t n)
{
  while (n--)
    if (tbyte(t) < 0) return;
}

static void track_rewind(mtrack_t *t)
{
  uint32_t d;
  t->pos = t->start;
  t->bn = t->bi = 0;
  t->run = 0;
  t->done = 0;
  t->next = 0;
  if (tvar(t, &d) < 0) t->done = 1;
  else t->next = d;
}

static void parts_reset(void)
{
  for (int p = 1; p <= 16; p++)
  {
    m42_snd_note_off(p, -1);
    m42_snd_sustain(p, 0);
    m42_snd_bend(p, 0);
    m42_snd_program(p, p == 10 ? m42_snd_inst_find("drums") : 0);
    M.cc7[p - 1]  = 100; /* MIDI 기본 */
    M.cc11[p - 1] = 127;
  }
}

/* 이벤트 하나 (play 0 이면 템포만 — 길이 재기) */
static void track_event(mtrack_t *t, int play)
{
  int b = tbyte(t);
  if (b < 0)
  {
    t->done = 1;
    return;
  }
  int status = b, d1 = -1;
  if (b < 0x80)
  {
    if (!t->run)
    {
      t->done = 1; /* 깨진 트랙 */
      return;
    }
    status = t->run;
    d1     = b;
  }
  if (status < 0xF0)
  {
    t->run = (uint8_t)status;
    if (d1 < 0) d1 = tbyte(t);
    int type = status & 0xF0, part = (status & 0x0F) + 1;
    int d2   = (type == 0xC0 || type == 0xD0) ? 0 : tbyte(t);
    if (d1 < 0 || d2 < 0)
    {
      t->done = 1;
      return;
    }
    if (play)
    {
      switch (type)
      {
      case 0x80: m42_snd_note_off(part, d1); break;
      case 0x90:
        if (d2 == 0) m42_snd_note_off(part, d1);
        else
        {
          int v = d2 * M.cc7[part - 1] * M.cc11[part - 1] / (127 * 127) * M.vol / 256;
          m42_snd_note_on(part, d1, v < 1 ? 1 : v);
        }
        break;
      case 0xB0:
        if (d1 == 7) M.cc7[part - 1] = (uint8_t)d2;
        else if (d1 == 11) M.cc11[part - 1] = (uint8_t)d2;
        else if (d1 == 64) m42_snd_sustain(part, d2 >= 64);
        else if (d1 == 121)
        {
          M.cc7[part - 1] = 100, M.cc11[part - 1] = 127;
          m42_snd_sustain(part, 0);
          m42_snd_bend(part, 0);
        }
        else if (d1 == 120 || d1 == 123) m42_snd_note_off(part, -1);
        break;
      case 0xC0:
        if (part != 10) m42_snd_program(part, m42_snd_gm(d1));
        break;
      case 0xE0: m42_snd_bend(part, ((d2 << 7) | d1) - 8192); break;
      default: break; /* 애프터터치 */
      }
    }
  }
  else if (status == 0xFF)
  {
    int      type = tbyte(t);
    uint32_t len;
    if (type < 0 || tvar(t, &len) < 0)
    {
      t->done = 1;
      return;
    }
    if (type == 0x2F)
    {
      t->done = 1;
      return;
    }
    if (type == 0x51 && len == 3)
    {
      int a = tbyte(t), c = tbyte(t), e = tbyte(t);
      if (a >= 0 && c >= 0 && e >= 0)
      {
        uint32_t us = ((uint32_t)a << 16) | ((uint32_t)c << 8) | (uint32_t)e;
        if (us > 0) M.tempo = us;
      }
    }
    else tskip(t, len);
  }
  else if (status == 0xF0 || status == 0xF7)
  {
    uint32_t len;
    if (tvar(t, &len) < 0) t->done = 1;
    else tskip(t, len);
  }
  else
  {
    t->done = 1; /* 파일 안에 있으면 안 되는 상태 바이트 */
    return;
  }
  if (!t->done)
  {
    uint32_t d;
    if (tvar(t, &d) < 0) t->done = 1;
    else t->next += d;
  }
}

/* tick 까지의 이벤트를 모두. 다 끝났으면 0 */
static int dispatch(uint32_t tick, int play)
{
  int alive = 0;
  for (int i = 0; i < M.ntr; i++)
  {
    mtrack_t *t = &M.tr[i];
    for (int guard = 0; !t->done && t->next <= tick && guard < 4096; guard++) track_event(t, play);
    if (!t->done) alive = 1;
  }
  return alive;
}

static void song_rewind(void)
{
  for (int i = 0; i < M.ntr; i++) track_rewind(&M.tr[i]);
  M.tempo   = 500000;
  M.tick    = 0;
  M.acc     = 0;
  M.samples = 0;
}

/* 곡 길이 (ms): 템포를 따라 끝까지 훑는다 */
static uint32_t song_length(void)
{
  song_rewind();
  uint64_t us = 0;
  uint32_t tick = 0;
  for (int guard = 0; guard < 1000000; guard++)
  {
    uint32_t next = 0xFFFFFFFFu;
    for (int i = 0; i < M.ntr; i++)
      if (!M.tr[i].done && M.tr[i].next < next) next = M.tr[i].next;
    if (next == 0xFFFFFFFFu) break;
    us += (uint64_t)(next - tick) * M.tempo / M.ppq;
    tick = next;
    dispatch(tick, 0);
  }
  return (uint32_t)(us / 1000u);
}

static uint32_t rd32be(const uint8_t *p)
{
  return ((uint32_t)p[0] << 24) | ((uint32_t)p[1] << 16) | ((uint32_t)p[2] << 8) | p[3];
}

/* 머리 · 트랙 자리를 읽는다. NULL = 성공 */
static const char *song_open(const char *path)
{
  m42_midi_reset();
  if (strlen(path) >= MPATH) return "path too long";
  strcpy(M.path, path);
  uint8_t h[14];
  int     r = m42_snd_read(M.path, 0, h, 14);
  if (r < 0) return "no file";
  if (r < 14 || memcmp(h, "MThd", 4) || rd32be(h + 4) < 6) return "not a MIDI file";
  int fmt = (h[8] << 8) | h[9], n = (h[10] << 8) | h[11], div = (h[12] << 8) | h[13];
  if (fmt > 1) return "only MIDI format 0 or 1";
  if (div & 0x8000) return "SMPTE time not supported";
  if (div == 0) return "bad MIDI header";
  M.ppq   = (uint32_t)div;
  uint32_t off = 8 + rd32be(h + 4);
  for (int k = 0; k < n; k++)
  {
    uint8_t c[8];
    for (int guard = 0;; guard++) /* MTrk 가 아닌 덩어리는 건너뛴다 */
    {
      if (guard > 16 || m42_snd_read(M.path, off, c, 8) < 8) return "truncated MIDI file";
      if (!memcmp(c, "MTrk", 4)) break;
      off += 8 + rd32be(c + 4);
    }
    if (M.ntr >= MTRACKS) return "too many tracks (max 16)";
    mtrack_t *t = &M.tr[M.ntr++];
    t->start    = off + 8;
    t->end      = off + 8 + rd32be(c + 4);
    off         = t->end;
  }
  if (M.ntr == 0) return "no tracks";
  return NULL;
}

int m42_midi_play(const char *path, int loop, int vol, int speed, const char **why)
{
  const char *e = song_open(path);
  if (e)
  {
    M.on = 0;
    if (why) *why = e;
    return 0;
  }
  M.len_ms = song_length();
  song_rewind();
  parts_reset();
  M.loop  = loop;
  M.vol   = vol;
  M.speed = speed < 16 ? 16 : speed;
  M.on    = 1;
  if (!dispatch(0, 1) && !loop) M.on = 0;
  return 1;
}

void m42_midi_stop(void)
{
  if (!M.on) return;
  M.on = 0;
  for (int p = 1; p <= 16; p++)
  {
    m42_snd_sustain(p, 0);
    m42_snd_note_off(p, -1);
  }
}

int      m42_midi_busy(void) { return M.on; }
uint32_t m42_midi_length_ms(void) { return M.len_ms; }

/* 표본 하나만큼 시간을 보낸다 (m42_snd_mix 가 부른다) */
void m42_midi_sample(void)
{
  if (!M.on) return;
  M.samples++;
  /* tick 한 칸 = rate × tempo / (1e6 × ppq) 표본. 정수로: 표본마다 1e6 × ppq × speed/256 을 더해 rate × tempo 마다 */
  M.acc += (uint64_t)1000000u * M.ppq * M.speed / 256u;
  uint64_t thr = (uint64_t)M42_SND_RATE * M.tempo;
  while (M.acc >= thr && M.on)
  {
    M.acc -= thr;
    M.tick++;
    if (!dispatch(M.tick, 1))
    {
      if (M.loop)
      {
        for (int p = 1; p <= 16; p++) m42_snd_note_off(p, -1);
        song_rewind();
        dispatch(0, 1);
      }
      else
      {
        M.on = 0;
        for (int p = 1; p <= 16; p++) m42_snd_sustain(p, 0); /* 남은 음은 R 로 자연스럽게 */
      }
    }
    thr = (uint64_t)M42_SND_RATE * M.tempo; /* 템포가 바뀌었을 수 있다 */
  }
}

/* ── Lua ── */

static int opt_num(lua_State *l, int t, const char *k, lua_Number def)
{
  if (!lua_istable(l, t)) return (int)(def * 256);
  lua_getfield(l, t, k);
  lua_Number v = lua_isnil(l, -1) ? def : luaL_checknumber(l, -1);
  lua_pop(l, 1);
  return (int)(v * 256 + 0.5);
}

/* snd.midi(file, [{ loop, vol, tempo }]) → true, 길이 (초) | false, 까닭 */
static int l_midi(lua_State *l)
{
  const char *path = luaL_checkstring(l, 1);
  int         loop = 0;
  if (lua_istable(l, 2))
  {
    lua_getfield(l, 2, "loop");
    loop = lua_toboolean(l, -1);
    lua_pop(l, 1);
  }
  int vol   = opt_num(l, 2, "vol", 1.0);
  int speed = opt_num(l, 2, "tempo", 1.0);
  vol       = vol < 0 ? 0 : vol > 256 ? 256 : vol;
  luaL_argcheck(l, speed >= 32 && speed <= 1024, 2, "tempo must be 0.125 ~ 4");
  const char *why = NULL;
  if (m42_midi_play(path, loop, vol, speed, &why))
  {
    lua_pushboolean(l, 1);
    lua_pushnumber(l, M.len_ms / 1000.0);
    return 2;
  }
  lua_pushboolean(l, 0);
  lua_pushstring(l, why);
  return 2;
}

/* snd.midi_time() → 재생한 초 (빠르기를 반영한 곡 안 시간이 아니라 실제로 흐른 시간), 안 하면 nil */
static int l_midi_time(lua_State *l)
{
  if (!M.on) lua_pushnil(l);
  else lua_pushnumber(l, (lua_Number)M.samples / M42_SND_RATE);
  return 1;
}

void m42_midi_register(lua_State *l)
{
  lua_pushcfunction(l, l_midi);
  lua_setfield(l, -2, "midi");
  lua_pushcfunction(l, l_midi_time);
  lua_setfield(l, -2, "midi_time");
}
