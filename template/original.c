/* The original: reads "1h30m15s" and returns a number of seconds, or -1. Has worked for years. */
#include <string.h>

long parse_duration(const char *text) {
  long total = 0, number = 0;
  int digits = 0;
  for (; *text; text++) {
    if (*text >= '0' && *text <= '9') {
      if (++digits > 6) return -1;
      number = number * 10 + (*text - '0');
      continue;
    }
    if (!digits) return -1;
    switch (*text) {
      case 'h': total += number * 3600; break;
      case 'm': total += number * 60; break;
      case 's': total += number; break;
      default: return -1;
    }
    number = digits = 0;
  }
  return total + number; /* a number without a unit is in seconds */
}
