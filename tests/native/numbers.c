/* Reads numbers in a piece of text and writes them in many ways, with programs/runtime/numbers.c on the machine and
 * with the C library of this computer elsewhere. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "fj.h"

static void show(const char *line) { fj_write(line, strlen(line)); }

int main(void) {
  static char text[65], line[2048];
  fj_read(text, 64);
  for (const char *from = text; *from; from++) {
    char *end;
    double value = strtod(from, &end), read = -1;
    fj_write_int((int)(end - from));
    /* C libraries do not agree on how to write what is not a number. */
    if (end == from || isnan(value)) continue;
    fj_write(&value, sizeof value);
    snprintf(line, sizeof line, "%g|%.17g|%.0f|%+.3e|% 12.4G|%-14.6f|%014.2f|%#.0e;", value, value, value, value, value, value, value, value);
    show(line);
    fj_write_int(sscanf(from, "%lg", &read));
    fj_write(&read, sizeof read);

    int whole = (unsigned char)text[0] * 16777619 ^ (int)(end - from) * 40503;
    unsigned width = (unsigned char)*from % 14;
    snprintf(line, sizeof line, "%d|%*d|%-8d|%+.3d|%08d|%u|%x|%#X|%#o|%.*x|%lld|%llx|%c|%-5s|%.2s|%%;", whole, (int)width, whole >> 20, whole >> 24,
             whole >> 28, -(whole >> 16), (unsigned)whole, (unsigned)whole, (unsigned)whole >> 7, (unsigned)whole >> 9, (int)width, (unsigned)whole >> 12,
             (long long)whole * whole, (unsigned long long)(unsigned)whole << 13, 'a' + (int)width, "ab", "abc");
    show(line);
    char little[9];
    fj_write_int(snprintf(little, sizeof little, "%.12g and more", value));
    show(little);
  }
  return 0;
}
