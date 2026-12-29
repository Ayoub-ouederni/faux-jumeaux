/* Compares JSON libraries: each one reads a text, then writes back what it has read.
 *
 * Input: a text. Output: "refused", or "=" and the text written back.
 *
 * How something is written does not count: 1e21 and 1e+21 are the same answer, and so are "A" and "\u0041".
 * So this file, which both sides share, writes numbers and escapes again in its own way: small whole numbers as
 * they are, the others as the 64 bits of the nearest `double` after a "#", and characters without an escape
 * if they can do without.
 *
 * Left out from the start:
 * - texts that are not UTF-8 or contain a zero, since the rewrites take a Rust `&str`;
 * - the escape \u0000, since a text in C ends at the first zero.
 */
#include "json.h"

#include <string.h>

#include "fj.h"

#define MAX_INPUT 60000

/* --- What both sides have agreed to read --------------------------------------------------------- */

static int is_utf8(const unsigned char *text, size_t length) {
  for (size_t i = 0; i < length;) {
    unsigned first = text[i++], more, smallest, value;
    if (first == 0) return 0;
    if (first < 0x80) continue;
    if (first >= 0xc0 && first < 0xe0) more = 1, smallest = 0x80, value = first & 0x1f;
    else if (first >= 0xe0 && first < 0xf0) more = 2, smallest = 0x800, value = first & 0x0f;
    else if (first >= 0xf0 && first < 0xf8) more = 3, smallest = 0x10000, value = first & 0x07;
    else return 0;
    /* The zero after the text stops this loop in time. */
    for (; more; more--, i++) {
      if ((text[i] & 0xc0) != 0x80) return 0;
      value = value << 6 | (text[i] & 0x3f);
    }
    if (value < smallest || value > 0x10ffff || (value >= 0xd800 && value < 0xe000)) return 0;
  }
  return 1;
}

/* --- Numbers, with whole arithmetic only: the machine has no floating point ----------------------- */

/* 800 digits are more than enough: if there are others, all that matters is that they are there. */
#define MAX_DIGITS 800
#define WORDS 130

struct large { unsigned word[WORDS]; int words; };

/* number = number * by + plus */
static void grow(struct large *number, unsigned by, unsigned plus) {
  unsigned long long carry = plus;
  for (int i = 0; i < number->words; i++) {
    carry += (unsigned long long)number->word[i] * by;
    number->word[i] = (unsigned)carry;
    carry >>= 32;
  }
  if (carry) number->word[number->words++] = (unsigned)carry;
}

static void times_power_of_ten(struct large *number, int power) {
  for (; power >= 9; power -= 9) grow(number, 1000000000, 0);
  for (; power > 0; power--) grow(number, 10, 0);
}

static void shift_left(struct large *number, int bits) {
  int whole = bits / 32, rest = bits % 32;
  number->word[number->words] = 0;
  for (int i = number->words; i >= 0; i--) {
    unsigned below = i && rest ? number->word[i - 1] >> (32 - rest) : 0;
    number->word[i + whole] = number->word[i] << rest | below;
  }
  for (int i = 0; i < whole; i++) number->word[i] = 0;
  number->words += whole + 1;
  while (number->words && !number->word[number->words - 1]) number->words--;
}

static int bit_length(const struct large *number) {
  int bits = (number->words - 1) * 32;
  for (unsigned top = number->word[number->words - 1]; top; top >>= 1) bits++;
  return bits;
}

static int compare(const struct large *a, const struct large *b) {
  if (a->words != b->words) return a->words - b->words;
  for (int i = a->words - 1; i >= 0; i--)
    if (a->word[i] != b->word[i]) return a->word[i] > b->word[i] ? 1 : -1;
  return 0;
}

static void subtract(struct large *from, const struct large *what) {
  long long carry = 0;
  for (int i = 0; i < from->words; i++) {
    carry += (long long)from->word[i] - (i < what->words ? what->word[i] : 0);
    from->word[i] = (unsigned)carry;
    carry >>= 32;
  }
  while (from->words && !from->word[from->words - 1]) from->words--;
}

/* The bits of the `double` nearest to above / below; of two that are as near, the even one. */
static unsigned long long nearest(struct large *above, struct large *below) {
  int exponent = bit_length(above) - bit_length(below);
  if (exponent > 0) shift_left(below, exponent);
  else shift_left(above, -exponent);
  if (compare(above, below) < 0) shift_left(above, 1), exponent--;
  /* Now above / below is between 1 and 2, and the number is that times 2 to the exponent. */
  if (exponent > 1023) return 0x7ffULL << 52;
  int bits = exponent >= -1022 ? 53 : 53 + 1022 + exponent;
  if (bits < 0) return 0;
  unsigned long long value = 0;
  for (int i = 0; i < bits; i++) {
    value <<= 1;
    if (compare(above, below) >= 0) subtract(above, below), value |= 1;
    shift_left(above, 1);
  }
  int rest = compare(above, below);
  if (exponent >= -1022) value += (unsigned long long)(exponent + 1022) << 52;
  return value + (rest > 0 || (rest == 0 && value & 1));
}

static int digit_at(const char *text, const char *end) { return text < end && *text >= '0' && *text <= '9'; }

/* Writes the number that starts at `text`. Returns where it ends. */
static const char *write_number(const char *text, const char *end) {
  static struct large above, below;
  int negative = *text == '-', digits = 0, power = 0, after_point = 0, is_zero = 1;
  above.words = below.words = 0;
  for (text += negative; digit_at(text, end) || (text < end && *text == '.' && !after_point); text++) {
    if (*text == '.') {
      after_point = 1;
    } else if (digits < MAX_DIGITS) {
      grow(&above, 10, *text - '0');
      power -= after_point;
      if (*text != '0') is_zero = 0;
      digits += !is_zero;
    } else {
      /* Too small to be worth more than "a little above". */
      if (*text != '0') above.word[0] |= 1;
      power += !after_point;
    }
  }
  if (text + 1 < end && (*text == 'e' || *text == 'E')) {
    int sign = text[1] == '-' ? -1 : 1, exponent = 0;
    const char *from = text + 1 + (text[1] == '-' || text[1] == '+');
    for (; digit_at(from, end); text = ++from)
      if (exponent < 100000) exponent = exponent * 10 + *from - '0';
    power += sign * exponent;
  }

  unsigned long long value = 0;
  if (!is_zero && digits + power > 310) {
    value = 0x7ffULL << 52;
  } else if (!is_zero && digits + power > -330) {
    grow(&below, 0, 1);
    times_power_of_ten(power > 0 ? &above : &below, power > 0 ? power : -power);
    value = nearest(&above, &below);
  }
  /* 0 and -0 are the same number. */
  if (value && negative) fj_write("-", 1);

  char shown[17], *at = shown + sizeof shown;
  int exponent = (int)(value >> 52) - 1023;
  unsigned long long mantissa = (value & ((1ULL << 52) - 1)) | 1ULL << 52;
  if (value == 0) {
    *--at = '0';
  } else if (exponent >= 0 && exponent < 32 && !(mantissa << (exponent + 12))) {
    for (unsigned whole = mantissa >> (52 - exponent); whole; whole /= 10) *--at = '0' + whole % 10;
  } else {
    for (int i = 0; i < 16; i++, value >>= 4) *--at = "0123456789abcdef"[value & 15];
    *--at = '#';
  }
  fj_write(at, shown + sizeof shown - at);
  return text;
}

/* --- Characters ----------------------------------------------------------------------------------- */

/* The value of 4 hexadecimal digits, or -1. */
static int four_digits(const char *text, const char *end) {
  int value = 0;
  if (end - text < 4) return -1;
  for (int i = 0; i < 4; i++) {
    int c = text[i] | 32;
    if (c >= 'a' && c <= 'f') value = value * 16 + c - 'a' + 10;
    else if (text[i] >= '0' && text[i] <= '9') value = value * 16 + c - '0';
    else return -1;
  }
  return value;
}

/* Writes the character whose escape starts at `text`. Returns where the escape ends. Halves of characters
 * (surrogates) stay as they are. */
static const char *write_escape(const char *text, const char *end) {
  if (end - text < 2) return end;
  if (text[1] == '/') {
    fj_write("/", 1);
    return text + 2;
  }
  int value = text[1] == 'u' ? four_digits(text + 2, end) : -1, length = value < 0 ? 2 : 6;
  const char *with_name = "\bb\tt\nn\ff\rr\"\"\\\\";
  for (const char *at = with_name; *at; at += 2) {
    if (value == *at) {
      char named[2] = {'\\', at[1]};
      fj_write(named, 2);
      return text + length;
    }
  }
  if (value < 0x20 || (value >= 0xd800 && value < 0xe000)) {
    fj_write(text, length);
  } else {
    char bytes[] = {0xe0 | value >> 12, 0x80 | (value >> 6 & 0x3f), 0x80 | (value & 0x3f)};
    int first = value >= 0x800 ? 0 : value >= 0x80 ? 1 : 2;
    if (first == 1) bytes[1] |= 0x40;
    if (first == 2) bytes[2] = value;
    fj_write(bytes + first, 3 - first);
  }
  return text + length;
}

/* --- The answer ----------------------------------------------------------------------------------- */

void refuse(void) { fj_write("refused", 7); }

void write_back(const char *text, size_t length) {
  fj_write("=", 1);
  const char *end = text + length, *kept = text;
  int in_string = 0;
  while (text < end) {
    int is_escape = in_string && *text == '\\';
    if (is_escape || (!in_string && digit_at(text + (*text == '-'), end))) {
      fj_write(kept, text - kept);
      kept = text = is_escape ? write_escape(text, end) : write_number(text, end);
    } else if (*text++ == '"') {
      in_string = !in_string;
    }
  }
  fj_write(kept, end - kept);
}

int main(void) {
  static char text[MAX_INPUT + 1];
  size_t length = 0, more;
  while (length < MAX_INPUT && (more = fj_read(text + length, MAX_INPUT - length))) length += more;
  if (!is_utf8((const unsigned char *)text, length) || strstr(text, "\\u0000")) fj_out_of_scope();
  read_and_write_back(text, length);
  return 0;
}
