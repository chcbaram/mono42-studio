/*
 * 게임 저장 (m42_save.c) — m42_lua.c 만 쓰는 내부 헤더.
 */
#ifndef M42_SAVE_H_
#define M42_SAVE_H_

#include "m42.h"

#include "lua.h"

/* 새 VM 에 `save` 표를 만들고 저장 파일(M42_SAVE_FILE)을 읽는다. 파일이 깨졌으면 기록에 알리고 빈 저장으로. */
void m42_save_open(lua_State *l, m42_read_fn reader, void *ctx);
/* 바뀐 것이 있으면 파일로 쓴다. force = 0 이면 M42_SAVE_EVERY 프레임에 한 번까지만. 오류는 기록에 남긴다. */
void m42_save_flush(lua_State *l, int force, uint32_t frame);

#endif /* M42_SAVE_H_ */
