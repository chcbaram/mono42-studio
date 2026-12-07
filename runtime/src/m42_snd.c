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
 * 악기 (MIDI 처럼): 음 M42_SND_POLY 개를 동시에, 파트 16 개 (MIDI 채널) 마다 악기 하나. 10번 파트는 드럼.
 *   snd.inst(1, "piano")                           -- 파트에 악기 (이름 또는 MIDI 악기 번호 0 ~ 127), 이전 이름
 *   snd.note_on(1, 60, 0.8)  snd.note_on(1, "E4")  -- 누름: 음 (MIDI 번호 60 = C4 또는 이름) · 세기 0 ~ 1
 *   snd.note_off(1, 60)  snd.note_off(1)           -- 뗌 (엔벨로프 끝부분 R 이 이어짐) · 그 파트 모두
 *   snd.insts()                                    -- 악기 이름 목록
 *   snd.play("C4 E4 G4", { inst = "bell" })        -- 음표 글 · snd.tone 도 악기 소리로
 *   snd.stop("notes") / snd.busy("notes")          -- 악기 음만
 *   snd.midi("songs/a.mid", { loop = true })       -- MIDI 파일을 이 악기들로 (m42_midi.c)
 * 악기 = 파형 + 엔벨로프 (A 올라감 · D 내려감 · S 누르는 동안 · R 뗀 뒤) + 떨림 · 높이 미끄러짐 (북).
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

#define AMP_P     6000    /* 악기 음 하나 최대 크기 (여덟을 다 써도 덜 넘치게) */
#define PARTS     16
#define ENV_MAX   (1 << 24)

enum { W_SQUARE, W_TRI, W_SAW, W_SINE, W_NOISE };

/* 악기. 시간은 ms, s (지속 높이) 는 0 ~ 255. s 가 0 이면 누르고 있어도 D 만큼 뒤에 사라진다 (피아노 · 종). */
typedef struct
{
  const char *name;
  uint8_t     wave, duty;  /* duty: 네모가 켜진 몫 / 256 (128 = 반) */
  uint16_t    a, d;
  uint8_t     s;
  uint16_t    r;
  uint8_t     vib;         /* 떨림 깊이 (cent, 5.5 Hz) */
  uint8_t     sweep;       /* 시작 높이 = 음 × sweep / 16 에서 sweep_ms 동안 내려옴 (0 = 없음) */
  uint8_t     sweep_ms;
  uint16_t    hz;          /* 0 = 음 높이, 아니면 이 높이로 고정 (드럼) */
  uint8_t     vol;         /* 악기끼리 크기 맞추기 */
} inst_t;

/* 이름이 있는 악기. 마지막은 드럼 세트 (음 번호로 북 · 스네어 · 심벌을 고른다, DRUM 표) */
static const inst_t INST[] = {
  /* name      wave      duty a    d     s    r    vib sw  swms hz vol */
  { "piano",   W_SQUARE, 64,  2,   1500, 0,   250, 0,  0,  0,   0, 200 },
  { "epiano",  W_SINE,   0,   2,   1400, 50,  350, 4,  0,  0,   0, 255 },
  { "organ",   W_SQUARE, 128, 5,   0,    255, 40,  0,  0,  0,   0, 150 },
  { "lead",    W_SQUARE, 64,  8,   120,  200, 120, 12, 0,  0,   0, 170 },
  { "strings", W_SAW,    0,   180, 400,  200, 400, 8,  0,  0,   0, 170 },
  { "brass",   W_SAW,    0,   40,  200,  170, 120, 4,  0,  0,   0, 180 },
  { "flute",   W_TRI,    0,   60,  100,  220, 150, 18, 0,  0,   0, 255 },
  { "bass",    W_TRI,    0,   3,   300,  160, 80,  0,  0,  0,   0, 255 },
  { "guitar",  W_SAW,    0,   1,   350,  0,   120, 0,  0,  0,   0, 190 },
  { "bell",    W_SINE,   0,   1,   1500, 0,   600, 0,  0,  0,   0, 255 },
  { "chip",    W_SQUARE, 128, 1,   0,    255, 15,  0,  0,  0,   0, 150 },
  { "drums",   W_NOISE,  0,   1,   100,  0,   60,  0,  0,  0,   0, 200 },
};
#define N_INST  ((int)(sizeof(INST) / sizeof(INST[0])))
#define I_DRUMS (N_INST - 1)

/* 드럼 세트 안 (General MIDI 북 번호에 맞춤) */
static const inst_t DRUM[] = {
  { "kick",  W_SINE,  0, 1, 220, 0, 60,  0, 48, 70,  55,    255 },
  { "snare", W_NOISE, 0, 1, 180, 0, 80,  0, 0,  0,   3000,  200 },
  { "hat",   W_NOISE, 0, 1, 45,  0, 30,  0, 0,  0,   12000, 140 },
  { "open",  W_NOISE, 0, 1, 350, 0, 120, 0, 0,  0,   12000, 130 },
  { "crash", W_NOISE, 0, 1, 900, 0, 400, 0, 0,  0,   9000,  130 },
  { "tom",   W_SINE,  0, 1, 260, 0, 80,  0, 32, 80,  0,     255 },
  { "clap",  W_NOISE, 0, 1, 120, 0, 60,  0, 0,  0,   2000,  180 },
};

/* 음 번호 → 드럼 소리 */
static const inst_t *drum_for(int key)
{
  switch (key)
  {
  case 35: case 36: return &DRUM[0];
  case 38: case 40: return &DRUM[1];
  case 42: case 44: return &DRUM[2];
  case 46: return &DRUM[3];
  case 49: case 51: case 52: case 55: case 57: case 59: return &DRUM[4];
  case 41: case 43: case 45: case 47: case 48: case 50: return &DRUM[5];
  case 39: return &DRUM[6];
  default: return &DRUM[2];
  }
}

static const inst_t *inst_get(int i, int key) { return i == I_DRUMS ? drum_for(key) : &INST[i]; }

/* General MIDI 악기 번호 (0 ~ 127) → 가까운 악기 */
int m42_snd_gm(int program)
{
  static const uint8_t fam[16] = {
    /* 피아노 */ 0, /* 건반 타악 */ 9, /* 오르간 */ 2, /* 기타 */ 8, /* 베이스 */ 7, /* 현 */ 4, /* 합주 */ 4,
    /* 금관 */ 5, /* 리드 */ 3, /* 관 */ 6, /* 신스 리드 */ 3, /* 신스 패드 */ 4, /* 신스 효과 */ 9,
    /* 민속 */ 8, /* 타악 */ 9, /* 효과음 */ 10,
  };
  if (program < 0 || program > 127) return 0;
  if (program == 4 || program == 5) return 1; /* 전기 피아노 */
  return fam[program / 8];
}

int m42_snd_inst_find(const char *name)
{
  for (int i = 0; i < N_INST; i++)
    if (strcmp(INST[i].name, name) == 0) return i;
  return -1;
}

const char *m42_snd_inst_name(int i) { return i >= 0 && i < N_INST ? INST[i].name : NULL; }

typedef struct
{
  uint16_t hz, to, ms; /* hz 0 = 쉼표 */
  uint8_t  key;        /* 음 이름으로 적었으면 MIDI 음 번호 (드럼 세트가 쓴다), 아니면 0 */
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
  int      inst;      /* 악기 (-1 = wave 그대로) */
} chan_t;

/* 악기 음 하나 (note_on 이 잡는다) */
typedef struct
{
  uint8_t       on, stage, part, key; /* stage 0 A · 1 D · 2 S · 3 R */
  uint8_t       held;                 /* 뗐지만 서스테인 페달로 울리는 중 */
  const inst_t *in;
  uint32_t      phase, base, inc, t, age;
  int32_t       env, step, sus;
  int           vel;                  /* 0 ~ 256 */
  uint16_t      lfsr;
  int16_t       noise;
} poly_t;

static chan_t   ch[M42_SND_CH];
static poly_t   pv[M42_SND_POLY];
static uint8_t  part_inst[PARTS];
static uint8_t  sustain[PARTS];
static int16_t  bend[PARTS];          /* -8192 ~ 8191 = ±2 반음 */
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
  memset(pv, 0, sizeof(pv));
  memset(&voice, 0, sizeof(voice));
  for (int i = 0; i < M42_SND_CH; i++) ch[i].inst = -1;
  for (int i = 0; i < PARTS; i++) part_inst[i] = 0, sustain[i] = 0, bend[i] = 0;
  m42_midi_reset();
  part_inst[9] = (uint8_t)I_DRUMS; /* MIDI 10 번 채널 = 드럼 */
  age_next = 0;
  master   = 256;
}

/* ── 합성 ── */

static uint32_t hz_inc(uint32_t hz) { return (uint32_t)(((uint64_t)hz << 32) / M42_SND_RATE); }

int m42_snd_read(const char *path, uint32_t off, void *buf, uint32_t len)
{
  return stream_fn ? stream_fn(stream_ctx, path, off, buf, len) : -1;
}

static uint32_t ms_n(uint32_t ms) { return ms * M42_SND_RATE / 1000u; }

/* MIDI 음 번호 → 위상 증가 (69 = A4 = 440 Hz). 8 옥타브 표 (mHz) 를 옮겨 낮은 음도 정확하게 */
static uint32_t key_inc(int key)
{
  static const uint32_t mhz8[12] = { 4186009, 4434922, 4698636, 4978032, 5274041, 5587652,
                                     5919911, 6271927, 6644875, 7040000, 7458620, 7902133 };
  if (key < 0) key = 0;
  if (key > 127) key = 127;
  int      oct = key / 12 - 1;
  uint64_t mhz = oct <= 8 ? mhz8[key % 12] >> (8 - oct) : (uint64_t)mhz8[key % 12] << (oct - 8);
  if (mhz > M42_SND_RATE * 500u) mhz = M42_SND_RATE * 500u; /* 나이퀴스트 넘지 않게 */
  return (uint32_t)((mhz << 32) / (M42_SND_RATE * 1000u));
}

/* 피치 벤드를 더한 높이: b (-8192 ~ 8191) = ±2 반음. 이웃 반음 사이를 선형으로 */
static uint32_t bent_inc(int key, int b)
{
  if (b == 0) return key_inc(key);
  int32_t s  = b * 2;                         /* 1/8192 반음 단위 */
  int     si = s >= 0 ? s / 8192 : -((-s + 8191) / 8192);
  int32_t fr = s - si * 8192;                 /* 0 ~ 8191 */
  uint32_t a = key_inc(key + si), c = key_inc(key + si + 1);
  return (uint32_t)((int64_t)a + ((int64_t)c - a) * fr / 8192);
}

/* 발진기 한 표본. 잡음은 한 주기마다 새 값 (높이가 높을수록 거친 소리) */
static int osc(int wave, int duty, uint32_t *ph, uint32_t inc, uint16_t *lfsr, int16_t *noise)
{
  uint32_t prev = *ph;
  *ph += inc;
  uint32_t p = *ph;
  switch (wave)
  {
  case W_TRI:
  {
    uint32_t q = p >> 16; /* 0 ~ 65535 */
    return q < 32768 ? (int)q * 2 - 32768 : 32767 - ((int)q - 32768) * 2;
  }
  case W_SAW: return (int)(p >> 16) - 32768;
  case W_SINE: return sine_tab[p >> 26];
  case W_NOISE:
    if (p < prev)
    {
      uint16_t b = (uint16_t)((*lfsr ^ (*lfsr >> 1)) & 1u);
      *lfsr      = (uint16_t)((*lfsr >> 1) | (b << 14));
      *noise     = (*lfsr & 1u) ? 32767 : -32768;
    }
    return *noise;
  default: return (p >> 24) < (uint32_t)duty ? 32767 : -32768;
  }
}

/* 악기의 높이 바꿈: 미끄러짐 (북) · 떨림. t = 음을 시작한 뒤 표본 */
static uint32_t mod_inc(const inst_t *in, uint32_t base, uint32_t t)
{
  uint32_t inc = base;
  if (in->sweep)
  {
    uint32_t n = ms_n(in->sweep_ms);
    if (t < n) inc = base + (uint32_t)((uint64_t)base * (uint32_t)(in->sweep - 16) / 16u * (n - t) / n);
  }
  if (in->vib && t > M42_SND_RATE / 8u) /* 처음 1/8 초는 곧게 */
  {
    int sv = sine_tab[(uint32_t)((uint64_t)t * 352u / M42_SND_RATE) & 63u]; /* 5.5 Hz */
    inc    = (uint32_t)((int64_t)inc + (int64_t)inc * in->vib * sv / (32767LL * 1731)); /* 1200 / ln2 */
  }
  return inc;
}

/* 길이가 정해진 음 (snd.play · snd.tone 에 inst) 의 엔벨로프: 시작한 뒤 done 표본에서 A · D · S */
static int32_t env_at(const inst_t *in, uint32_t done)
{
  uint32_t a = ms_n(in->a), d = ms_n(in->d);
  int32_t  sus = in->s * (ENV_MAX / 255);
  if (a < 16) a = 16;
  if (done < a) return (int32_t)((int64_t)ENV_MAX * done / a);
  done -= a;
  if (done < d) return ENV_MAX - (int32_t)((int64_t)(ENV_MAX - sus) * done / d);
  return sus;
}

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
  const inst_t *in = c->inst >= 0 ? inst_get(c->inst, n->key) : NULL;
  if ((n->to || in) && (done & 63) == 0) /* 미끄러지기 · 악기 떨림: 64 샘플마다 높이를 다시 */
  {
    uint32_t base;
    if (in && in->hz) base = hz_inc(in->hz);
    else if (n->to)
    {
      int32_t hz = n->hz + (int32_t)((int64_t)((int32_t)n->to - n->hz) * done / (c->total ? c->total : 1));
      base       = hz_inc(hz > 0 ? (uint32_t)hz : 1u);
    }
    else base = hz_inc(n->hz);
    c->inc = in ? mod_inc(in, base, done) : base;
  }
  int s   = osc(in ? in->wave : c->wave, in ? in->duty : 128, &c->phase, c->inc, &c->lfsr, &c->noise);
  int amp = AMP * c->vol / 256;
  if (in) amp = (int)((int64_t)amp * in->vol / 255 * env_at(in, done) / ENV_MAX);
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

static void chan_begin(int i, int wave, int vol, int loop, int inst)
{
  chan_t *c = &ch[i];
  c->inst   = inst;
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

static int tone_inst(int chan, uint32_t hz, uint32_t ms, uint32_t to, int wave, int vol, int inst)
{
  int i            = pick(chan);
  ch[i].q[0]       = (note_t){ (uint16_t)(hz > 20000 ? 20000 : hz), (uint16_t)(to > 20000 ? 20000 : to),
                               (uint16_t)(ms > 60000 ? 60000 : ms), 0 };
  ch[i].qn         = 1;
  chan_begin(i, wave, vol, 0, inst);
  return i + 1;
}

int m42_snd_tone(int chan, uint32_t hz, uint32_t ms, uint32_t to, int wave, int vol)
{
  return tone_inst(chan, hz, ms, to, wave, vol, -1);
}

/* ── 악기 음 (note_on · note_off) ── */

void m42_snd_program(int part, int inst)
{
  if (part >= 1 && part <= PARTS && inst >= 0 && inst < N_INST) part_inst[part - 1] = (uint8_t)inst;
}

int m42_snd_part_inst(int part) { return part >= 1 && part <= PARTS ? part_inst[part - 1] : 0; }

/* 지수 감쇠 계수 (/65536): n 표본 뒤에 처음 차이의 약 e^-5 (0.7 %) 가 남게 — 악기 소리처럼 처음엔 빨리, 뒤엔 천천히 */
static int32_t decay_coef(uint32_t n) { return n < 5 ? 65536 : (int32_t)((5u << 16) / n); }

/* 0 으로 볼 크기 (-54 dB) */
#define ENV_TINY (ENV_MAX >> 9)

static void pv_release(poly_t *v)
{
  if (!v->on || v->stage == 3) return;
  uint32_t r = ms_n(v->in->r);
  v->stage   = 3;
  v->step    = decay_coef(r < FADE ? FADE : r);
}

void m42_snd_note_on(int part, int key, int vel)
{
  if (part < 1 || part > PARTS || key < 0 || key > 127) return;
  if (vel <= 0)
  {
    m42_snd_note_off(part, key);
    return;
  }
  const inst_t *in = inst_get(part_inst[part - 1], key);
  /* 같은 파트 · 같은 음이 울리고 있으면 그것을 다시, 아니면 빈 것, 아니면 끝나 가는 (R) 것 중 가장 작은 것,
   * 아니면 가장 오래된 것 */
  int pick_i = -1;
  for (int i = 0; i < M42_SND_POLY && pick_i < 0; i++)
    if (pv[i].on && pv[i].part == part && pv[i].key == key) pick_i = i;
  for (int i = 0; i < M42_SND_POLY && pick_i < 0; i++)
    if (!pv[i].on) pick_i = i;
  if (pick_i < 0)
  {
    int best = -1;
    for (int i = 0; i < M42_SND_POLY; i++)
      if (pv[i].stage == 3 && (best < 0 || pv[i].env < pv[best].env)) best = i;
    if (best < 0)
    {
      best = 0;
      for (int i = 1; i < M42_SND_POLY; i++)
        if (pv[i].age < pv[best].age) best = i;
    }
    pick_i = best;
  }
  poly_t  *v = &pv[pick_i];
  uint16_t lfsr = v->on ? v->lfsr : 0x7ACE;
  memset(v, 0, sizeof(*v));
  v->on    = 1;
  v->part  = (uint8_t)part;
  v->key   = (uint8_t)key;
  v->in    = in;
  v->vel   = vel > 127 ? 256 : vel * 256 / 127;
  v->base  = in->hz ? hz_inc(in->hz) : key_inc(key);
  v->inc   = mod_inc(in, v->base, 0);
  v->lfsr  = lfsr;
  v->age   = ++age_next;
  v->sus   = in->s * (ENV_MAX / 255);
  uint32_t a = ms_n(in->a);
  if (a < 16) a = 16; /* 딸깍 소리 막기 */
  v->step = ENV_MAX / (int32_t)a;
}

void m42_snd_note_off(int part, int key)
{
  if (part < 1 || part > PARTS) return;
  for (int i = 0; i < M42_SND_POLY; i++)
    if (pv[i].on && pv[i].part == part && (key < 0 || pv[i].key == key))
    {
      if (sustain[part - 1] && key >= 0) pv[i].held = 1; /* 페달을 뗄 때 R */
      else pv_release(&pv[i]);
    }
}

void m42_snd_sustain(int part, int on)
{
  if (part < 1 || part > PARTS) return;
  sustain[part - 1] = (uint8_t)(on != 0);
  if (!on)
    for (int i = 0; i < M42_SND_POLY; i++)
      if (pv[i].on && pv[i].part == part && pv[i].held) pv_release(&pv[i]);
}

void m42_snd_bend(int part, int value)
{
  if (part < 1 || part > PARTS) return;
  bend[part - 1] = (int16_t)(value < -8192 ? -8192 : value > 8191 ? 8191 : value);
}

static int pv_sample(poly_t *v)
{
  if (!v->on) return 0;
  switch (v->stage)
  {
  case 0:
    v->env += v->step;
    if (v->env >= ENV_MAX)
    {
      v->env   = ENV_MAX;
      v->stage = 1;
      v->step  = decay_coef(ms_n(v->in->d));
    }
    break;
  case 1: /* D: S 쪽으로 지수 감쇠 */
    v->env -= (int32_t)((int64_t)(v->env - v->sus) * v->step >> 16) + 1;
    if (v->env - v->sus <= ENV_TINY)
    {
      v->env   = v->sus;
      v->stage = 2;
      if (v->sus <= 0) v->on = 0; /* 피아노 · 종: 누르고 있어도 사라짐 */
    }
    break;
  case 3: /* R: 0 쪽으로 지수 감쇠 */
    v->env -= (int32_t)((int64_t)v->env * v->step >> 16) + 1;
    if (v->env <= ENV_TINY) v->on = 0;
    break;
  default: break;
  }
  if (!v->on) return 0;
  if ((v->t & 63) == 0)
  {
    if (!v->in->hz) v->base = bent_inc(v->key, bend[v->part - 1]);
    v->inc = mod_inc(v->in, v->base, v->t);
  }
  v->t++;
  int s   = osc(v->in->wave, v->in->duty, &v->phase, v->inc, &v->lfsr, &v->noise);
  int amp = AMP_P * v->vel / 256 * v->in->vol / 255;
  return (int)((int64_t)s * amp / 32768 * (v->env >> 8) / (ENV_MAX >> 8));
}

void m42_snd_stop(int chan)
{
  if (chan == 0 || chan == -3) m42_midi_stop();
  if (chan == 0 || chan == -2)
    for (int i = 0; i < M42_SND_POLY; i++) pv[i].on = 0;
  if (chan == 0)
  {
    for (int i = 0; i < M42_SND_CH; i++) ch[i].on = 0, ch[i].qn = 0;
    voice.on = 0;
  }
  else if (chan > 0 && chan <= M42_SND_CH) ch[chan - 1].on = 0, ch[chan - 1].qn = 0;
  else if (chan == -1) voice.on = 0;
}

int m42_snd_busy(int chan)
{
  if (chan == -1) return voice.on;
  if (chan == -3) return m42_midi_busy();
  if (chan > 0) return chan <= M42_SND_CH && ch[chan - 1].on;
  if (chan == 0 && m42_midi_busy()) return 1;
  for (int i = 0; i < M42_SND_POLY; i++)
    if (pv[i].on) return 1;
  if (chan == -2) return 0;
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
    m42_midi_sample();
    for (int i = 0; i < M42_SND_CH; i++) s += chan_sample(&ch[i]);
    for (int i = 0; i < M42_SND_POLY; i++) s += pv_sample(&pv[i]);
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

/* 악기: 이름 또는 MIDI 악기 번호 (0 ~ 127). i 번째 인자 또는 표 t 의 "inst" (없으면 -1) */
static int check_inst(lua_State *l, int i)
{
  if (lua_type(l, i) == LUA_TNUMBER) return m42_snd_gm((int)check_round(l, i));
  const char *s = luaL_checkstring(l, i);
  int         n = m42_snd_inst_find(s);
  if (n < 0) return luaL_error(l, "snd: no instrument '%s' (snd.insts() lists them)", s);
  return n;
}

static int opt_inst(lua_State *l, int t)
{
  if (!lua_istable(l, t)) return -1;
  lua_getfield(l, t, "inst");
  int n = lua_isnil(l, -1) ? -1 : check_inst(l, lua_gettop(l));
  lua_pop(l, 1);
  return n;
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
  lua_pushinteger(l, tone_inst(opt_ch(l, 3), (uint32_t)hz, (uint32_t)ms, (uint32_t)(to > 0 ? to : 0),
                               opt_wave(l, 3), opt_vol(l, 3, "vol", 128), opt_inst(l, 3)));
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
  int     wave = opt_wave(l, 2), vol = opt_vol(l, 2, "vol", 128), c = opt_ch(l, 2), inst = opt_inst(l, 2);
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
    int         key = 0;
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
      key       = semis + 12 > 127 ? 127 : semis + 12;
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
    q[qn++] = (note_t){ (uint16_t)(hz > 20000 ? 20000 : hz), 0, (uint16_t)(ms > 60000 ? 60000 : ms), (uint8_t)key };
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
  chan_begin(i, wave, vol, loop && qn > 0, inst);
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
    if (strcmp(lua_tostring(l, i), "notes") == 0) return -2;
    if (strcmp(lua_tostring(l, i), "midi") == 0) return -3;
    return luaL_error(l, "snd: channel must be 1 ~ %d, \"voice\", \"notes\" or \"midi\"", M42_SND_CH);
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

/* 음: MIDI 번호 (0 ~ 127) 또는 이름 ("C4" · "D#5" · "Bb3", 옥타브를 빼면 4) */
static int check_key(lua_State *l, int i)
{
  if (lua_type(l, i) == LUA_TNUMBER)
  {
    lua_Integer k = check_round(l, i);
    luaL_argcheck(l, k >= 0 && k <= 127, i, "note must be 0 ~ 127");
    return (int)k;
  }
  const char      *s       = luaL_checkstring(l, i);
  static const int base[7] = { 9, 11, 0, 2, 4, 5, 7 }; /* A B C D E F G */
  char             u       = (char)(*s & ~0x20);
  if (u < 'A' || u > 'G') return luaL_error(l, "snd: bad note '%s' (like 60 · C4 · D#5)", s);
  int n = base[u - 'A'], oct = 4;
  s++;
  if (*s == '#') n++, s++;
  else if (*s == 'b') n--, s++;
  if (*s >= '0' && *s <= '9') oct = *s++ - '0';
  if (*s) return luaL_error(l, "snd: bad note (like 60 · C4 · D#5)");
  int k = (oct + 1) * 12 + n;
  return k < 0 ? 0 : k > 127 ? 127 : k;
}

static int check_part(lua_State *l, int i)
{
  lua_Integer p = luaL_checkinteger(l, i);
  luaL_argcheck(l, p >= 1 && p <= PARTS, i, "part must be 1 ~ 16");
  return (int)p;
}

/* snd.inst(part, [악기]) → 이전 이름 */
static int l_inst(lua_State *l)
{
  int part = check_part(l, 1);
  lua_pushstring(l, INST[part_inst[part - 1]].name);
  if (!lua_isnoneornil(l, 2)) m42_snd_program(part, check_inst(l, 2));
  return 1;
}

static int l_insts(lua_State *l)
{
  lua_createtable(l, N_INST, 0);
  for (int i = 0; i < N_INST; i++)
  {
    lua_pushstring(l, INST[i].name);
    lua_rawseti(l, -2, i + 1);
  }
  return 1;
}

/* snd.note_on(part, note, [세기 0 ~ 1, 기본 0.8]) */
static int l_note_on(lua_State *l)
{
  int        part = check_part(l, 1), key = check_key(l, 2);
  lua_Number v    = luaL_optnumber(l, 3, 0.8);
  v               = v < 0 ? 0 : v > 1 ? 1 : v;
  m42_snd_note_on(part, key, (int)(v * 127 + 0.5));
  return 0;
}

/* snd.note_off(part, [note]) — note 를 빼면 그 파트 모두 */
static int l_note_off(lua_State *l)
{
  int part = check_part(l, 1);
  m42_snd_note_off(part, lua_isnoneornil(l, 2) ? -1 : check_key(l, 2));
  return 0;
}

void m42_snd_open(lua_State *l)
{
  m42_snd_reset();
  static const luaL_Reg fns[] = {
    { "tone", l_tone },       { "play", l_play },         { "voice", l_voice }, { "stop", l_stop },
    { "busy", l_busy },       { "volume", l_volume },     { "inst", l_inst },   { "insts", l_insts },
    { "note_on", l_note_on }, { "note_off", l_note_off }, { NULL, NULL },
  };
  luaL_newlib(l, fns);
  m42_midi_register(l);
  lua_pushinteger(l, M42_SND_RATE);
  lua_setfield(l, -2, "rate");
  lua_setglobal(l, "snd");
}
