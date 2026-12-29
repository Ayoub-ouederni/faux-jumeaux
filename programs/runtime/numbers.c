/* Numbers to text and back. Exact floating point is the hard part: it comes from musl, unchanged but for the
 * size of its `long double`, which is a `double` here. */
#include <ctype.h>
#include <errno.h>
#include <float.h>
#include <limits.h>
#include <math.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#undef LDBL_MANT_DIG
#undef LDBL_MIN_EXP
#undef LDBL_MAX_EXP
#undef LDBL_EPSILON
#undef LDBL_MIN
#undef LDBL_MAX
#define LDBL_MANT_DIG DBL_MANT_DIG
#define LDBL_MIN_EXP DBL_MIN_EXP
#define LDBL_MAX_EXP DBL_MAX_EXP
#define LDBL_EPSILON DBL_EPSILON
#define LDBL_MIN DBL_MIN
#define LDBL_MAX DBL_MAX
#define fabsl fabs
#define copysignl copysign
#define frexpl frexp
#define scalbnl scalbn
#define fmodl fmod

#include "../third_party/musl-1.2.5/fmod.c"
#include "../third_party/musl-1.2.5/frexp.c"
#include "../third_party/musl-1.2.5/scalbn.c"
double ldexp(double x, int n) { return scalbn(x, n); }

/* --- Reading. musl reads from a FILE: here, from a text. ---------------------------------------- */

struct FILE { const unsigned char *at, *start; };
#define shgetc(f) (*(f)->at++)
#define shunget(f) ((f)->at--)
#define shlim(f, limit) ((f)->start = (f)->at)
#include "../third_party/musl-1.2.5/floatscan.h"

double strtod(const char *restrict text, char **restrict end) {
  struct FILE file = {(const unsigned char *)text, (const unsigned char *)text};
  double value = __floatscan(&file, 1, 1);
  /* When there is no number, musl puts `start` where it stopped. */
  if (end) *end = (char *)(file.at == file.start ? (const unsigned char *)text : file.at);
  return value;
}

double atof(const char *text) { return strtod(text, NULL); }

int sscanf(const char *restrict text, const char *restrict format, ...) {
  const char *from = text;
  int found = 0;
  va_list to;
  va_start(to, format);
  for (; *format; format++) {
    if (isspace((unsigned char)*format)) {
      while (isspace((unsigned char)*from)) from++;
      continue;
    }
    if (*format != '%') {
      if (*from++ != *format) break;
      continue;
    }
    int is_long = *++format == 'l';
    format += is_long;
    char *end = (char *)from;
    if (strchr("diux", *format)) {
      long value = *format == 'd' ? strtol(from, &end, 10) : *format == 'i' ? strtol(from, &end, 0)
                 : (long)strtoul(from, &end, *format == 'u' ? 10 : 16);
      if (end != from) *va_arg(to, long *) = value;
    } else if (strchr("feg", *format)) {
      double value = strtod(from, &end);
      if (end != from && is_long) *va_arg(to, double *) = value;
      else if (end != from) *va_arg(to, float *) = (float)value;
    } else {
      abort();
    }
    if (end == from) break;
    from = end;
    found++;
  }
  va_end(to);
  return found || *text ? found : -1;
}

/* --- Writing. musl writes to a FILE: here, to a text of limited length. ------------------------- */

struct text { char *to; size_t room, length; };

static void out(struct text *text, const char *from, size_t length) {
  for (; length; length--, from++, text->length++)
    if (text->length < text->room) text->to[text->length] = *from;
}

/* The flags of musl: one bit per character. */
#define ALT_FORM (1u << ('#' - ' '))
#define ZERO_PAD (1u << ('0' - ' '))
#define LEFT_ADJ (1u << ('-' - ' '))
#define PAD_POS (1u << (' ' - ' '))
#define MARK_POS (1u << ('+' - ' '))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define MIN(a, b) ((a) < (b) ? (a) : (b))

static void pad(struct text *text, char with, int width, int length, int flags) {
  if (flags & (LEFT_ADJ | ZERO_PAD)) return;
  for (; length < width; length++) out(text, &with, 1);
}

static const char xdigits[16] = "0123456789ABCDEF";

static char *fmt_u(uintmax_t value, char *end) {
  for (; value > ULONG_MAX; value /= 10) *--end = '0' + value % 10;
  for (unsigned long rest = value; rest; rest /= 10) *--end = '0' + rest % 10;
  return end;
}

#define FILE struct text
#include "../third_party/musl-1.2.5/fmt_fp.h"
#undef FILE

int vsnprintf(char *restrict to, size_t room, const char *restrict format, va_list values) {
  struct text text = {to, room, 0};
  for (; *format; format++) {
    if (*format != '%') {
      out(&text, format, 1);
      continue;
    }
    unsigned flags = 0;
    while (*++format && strchr("#0- +", *format)) flags |= 1u << (*format - ' ');
    int width = 0, precision = -1, longs = 0;
    if (*format == '*') {
      width = va_arg(values, int);
      if (width < 0) flags |= LEFT_ADJ, width = -width;
      format++;
    }
    for (; isdigit(*format); format++) width = width * 10 + *format - '0';
    if (*format == '.') {
      precision = 0;
      if (*++format == '*') precision = va_arg(values, int), format++;
      for (; isdigit(*format); format++) precision = precision * 10 + *format - '0';
    }
    /* Everything but `long long` has the size of an int. */
    for (; *format && strchr("hlzjt", *format); format++) longs += *format == 'l' ? 1 : *format == 'j' ? 2 : 0;
    if (flags & LEFT_ADJ) flags &= ~ZERO_PAD;

    char digits[24], *end = digits + sizeof digits, *start = end;
    const char *prefix = "";
    char kind = *format;
    if (!kind) break;
    if (strchr("eEfFgG", kind)) {
      fmt_fp(&text, va_arg(values, double), width, precision, flags, kind);
      continue;
    }
    if (kind == 's') {
      start = va_arg(values, char *);
      end = start;
      while ((precision < 0 || end - start < precision) && *end) end++;
      precision = -1;
    } else if (kind == 'c' || kind == '%') {
      *--start = kind == 'c' ? (char)va_arg(values, int) : '%';
      precision = -1;
    } else if (strchr("diuxXop", kind)) {
      unsigned long long value;
      if (kind == 'd' || kind == 'i') {
        long long whole = longs > 1 ? va_arg(values, long long) : va_arg(values, int);
        prefix = whole < 0 ? "-" : flags & MARK_POS ? "+" : flags & PAD_POS ? " " : "";
        value = whole < 0 ? -(unsigned long long)whole : (unsigned long long)whole;
      } else {
        value = longs > 1 ? va_arg(values, unsigned long long) : va_arg(values, unsigned);
      }
      if (kind == 'p' || (value && flags & ALT_FORM && (kind | 32) == 'x')) prefix = kind == 'X' ? "0X" : "0x";
      if ((kind | 32) == 'x' || kind == 'p')
        for (; value; value >>= 4) *--start = xdigits[value & 15] | (kind == 'X' ? 0 : 32);
      else if (kind == 'o')
        for (; value; value >>= 3) *--start = '0' + (value & 7);
      else
        start = fmt_u(value, end);
      if (kind == 'o' && flags & ALT_FORM && precision <= end - start) precision = end - start + 1;
      if (precision >= 0) flags &= ~ZERO_PAD;
      else precision = 1;
    } else {
      abort();
    }

    int zeros = MAX(precision - (int)(end - start), 0);
    int length = strlen(prefix) + zeros + (end - start);
    if (flags & ZERO_PAD && kind != 's' && kind != 'c' && kind != '%') {
      zeros += MAX(width - length, 0);
      length = MAX(width, length);
    }
    pad(&text, ' ', width, length, flags & LEFT_ADJ);
    out(&text, prefix, strlen(prefix));
    while (zeros--) out(&text, "0", 1);
    out(&text, start, end - start);
    pad(&text, ' ', width, length, flags & LEFT_ADJ ^ LEFT_ADJ);
  }
  if (room) to[MIN(text.length, room - 1)] = 0;
  return text.length;
}

int snprintf(char *restrict to, size_t room, const char *restrict format, ...) {
  va_list values;
  va_start(values, format);
  int length = vsnprintf(to, room, format, values);
  va_end(values);
  return length;
}

int sprintf(char *restrict to, const char *restrict format, ...) {
  va_list values;
  va_start(values, format);
  int length = vsnprintf(to, INT_MAX, format, values);
  va_end(values);
  return length;
}
