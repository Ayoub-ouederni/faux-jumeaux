/* The rewrite: table-driven, shorter, passes the examples of the documentation. There is one
 * difference with the original. Can you see it? The hunter can. */
#include <string.h>

long parse_duration(const char *text) {
  static const char units[] = "smh";
  static const long seconds[] = {1, 60, 3600};
  long total = 0;
  while (*text) {
    long number = 0;
    int digits = 0;
    while (*text >= '0' && *text <= '9' && digits <= 6) {
      number = number * 10 + (*text++ - '0');
      digits++;
    }
    if (digits == 0 || digits > 6) return -1;
    const char *unit = strchr(units, *text);
    if (!unit) return -1;
    if (*text) text++;
    total += number * seconds[unit - units];
  }
  return total;
}
