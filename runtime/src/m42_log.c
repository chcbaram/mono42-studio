/* 기록 고리 버퍼: 가득 차면 가장 오래된 줄을 버린다. */
#include <stdarg.h>
#include <stdio.h>
#include <string.h>

#include "m42.h"

static char lines[M42_LOG_LINES][M42_LOG_LINE_MAX] M42_LOG_ATTR;
static int  head, count;

void m42_log(const char *fmt, ...)
{
  int at = (head + count) % M42_LOG_LINES;
  if (count == M42_LOG_LINES) head = (head + 1) % M42_LOG_LINES;
  else count++;
  va_list ap;
  va_start(ap, fmt);
  vsnprintf(lines[at], M42_LOG_LINE_MAX, fmt, ap);
  va_end(ap);
}

int m42_log_pop(char *buf, int size)
{
  if (size > 0) buf[0] = '\0';
  if (count == 0 || size <= 0) return -1;
  strncpy(buf, lines[head], (size_t)size - 1);
  buf[size - 1] = '\0';
  head = (head + 1) % M42_LOG_LINES;
  count--;
  return (int)strlen(buf);
}

void m42_log_clear(void)
{
  head  = 0;
  count = 0;
}
