/* Uses the C library and wide numbers on a piece of text. `long` has 4 bytes on the machine and often 8 elsewhere, so
 * only numbers that fit in both are shown. */
#include <ctype.h>
#include <stdlib.h>
#include <string.h>

#include "fj.h"

/* Whether `char` has a sign depends on the computer: not on the machine, so not here. */
static int by_letter(const void *a, const void *b) {
  return *(const unsigned char *)a - *(const unsigned char *)b;
}

static void show(const char *text, const char *found) { fj_write_int(found ? (int)(found - text) : -1); }

int main(void) {
  char text[65] = {0}, copy[65];
  int length = (int)fj_read(text, 64);

  for (const char *from = text; from <= text + strlen(text); from += 3) {
    for (int i = 0; i < 4; i++) {
      char *end;
      long long number = strtol(from, &end, (int[]){0, 10, 16, 36}[i]);
      fj_write_int(number >= 2147483647 || number <= -2147483647 ? 1234567 : (int)number);
      show(text, end);
    }
  }
  for (int i = 0; i < length; i++) {
    int c = (unsigned char)text[i];
    if (c < 128)
      fj_write_int(!!isdigit(c) | !!isalpha(c) << 1 | !!isspace(c) << 2 | !!isprint(c) << 3 | !!ispunct(c) << 4 |
                   !!isxdigit(c) << 5 | !!isupper(c) << 6 | !!isalnum(c) << 7 | tolower(c) << 8 | toupper(c) << 16);
  }
  /* The machine has no instructions for these: the compiler brings functions. */
  double real = 1;
  unsigned long long whole = 1;
  for (int i = 0; i < length; i++) {
    double part = (unsigned char)text[i] / 3.0;
    real = real * 0.75;
    real = real - part;
    whole = whole * 1000003 + (unsigned char)text[i];
  }
  whole = whole / 1009 + whole % 1000000007ULL;
  fj_write(&real, 8);
  fj_write(&whole, 8);
  show(text, strchr(text, 'e'));
  show(text, strchr(text, 0));
  show(text, strrchr(text, ' '));
  show(text, strstr(text, "one"));
  show(text, strstr(text, ""));
  show(text, memchr(text, ';', length));
  show(text, strpbrk(text, "xyz;"));
  fj_write_int((int)strspn(text, " -+0123456789"));
  fj_write_int((int)strcspn(text, "abc"));
  strcpy(copy, text);
  copy[32] = 0;
  strcat(copy, "!");
  char *other = strdup(copy);
  fj_write(other, strlen(other));
  strncpy(copy, text, 40);
  fj_write(copy, 40);
  qsort(text, length, 1, by_letter);
  fj_write(text, length);
  return 0;
}
