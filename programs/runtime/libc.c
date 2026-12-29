/* More of the C library, for the programs of others. Only what a program uses ends up in its file.
 * Everything here answers the same way for the original and for the rewrite. */
#include <ctype.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>

int isdigit(int c) { return c >= '0' && c <= '9'; }
int islower(int c) { return c >= 'a' && c <= 'z'; }
int isupper(int c) { return c >= 'A' && c <= 'Z'; }
int isalpha(int c) { return islower(c) || isupper(c); }
int isalnum(int c) { return isalpha(c) || isdigit(c); }
int isspace(int c) { return c == ' ' || (c >= '\t' && c <= '\r'); }
int isprint(int c) { return c >= ' ' && c <= '~'; }
int ispunct(int c) { return isprint(c) && c != ' ' && !isalnum(c); }
int isxdigit(int c) { return isdigit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F'); }
int tolower(int c) { return isupper(c) ? c + 32 : c; }
int toupper(int c) { return islower(c) ? c - 32 : c; }

void *memchr(const void *memory, int value, size_t length) {
  for (const unsigned char *a = memory; length--; a++)
    if (*a == (unsigned char)value) return (void *)a;
  return NULL;
}

/* As in the standard, looking for 0 finds the end of the text. */
char *strchr(const char *text, int value) {
  for (;; text++) {
    if (*text == (char)value) return (char *)text;
    if (!*text) return NULL;
  }
}

char *strrchr(const char *text, int value) {
  const char *last = NULL;
  for (;; text++) {
    if (*text == (char)value) last = text;
    if (!*text) return (char *)last;
  }
}

char *strstr(const char *text, const char *wanted) {
  size_t length = strlen(wanted);
  for (;; text++) {
    if (strncmp(text, wanted, length) == 0) return (char *)text;
    if (!*text) return NULL;
  }
}

char *strcpy(char *restrict to, const char *restrict from) { return memcpy(to, from, strlen(from) + 1); }

char *strncpy(char *restrict to, const char *restrict from, size_t length) {
  size_t i = 0;
  for (; i < length && from[i]; i++) to[i] = from[i];
  for (; i < length; i++) to[i] = 0;
  return to;
}

char *strcat(char *restrict to, const char *restrict from) { strcpy(to + strlen(to), from); return to; }

char *strdup(const char *text) { return strcpy(malloc(strlen(text) + 1), text); }

size_t strspn(const char *text, const char *accept) {
  size_t i = 0;
  while (text[i] && strchr(accept, text[i])) i++;
  return i;
}

size_t strcspn(const char *text, const char *reject) {
  size_t i = 0;
  while (text[i] && !strchr(reject, text[i])) i++;
  return i;
}

int abs(int value) { return value < 0 ? -value : value; }
long labs(long value) { return value < 0 ? -value : value; }

/* Reads the sign and the digits of a number. */
static unsigned long parse(const char *text, char **end, int base, int *negative, int *overflow) {
  const char *start = text;
  while (isspace((unsigned char)*text)) text++;
  *negative = *text == '-';
  if (*text == '-' || *text == '+') text++;
  int is_hex = text[0] == '0' && (text[1] | 32) == 'x' && isxdigit((unsigned char)text[2]);
  if (base == 0) base = is_hex ? 16 : *text == '0' ? 8 : 10;
  if (base == 16 && is_hex) text += 2;

  unsigned long value = 0;
  int digits = 0;
  *overflow = 0;
  for (;; text++, digits++) {
    int c = (unsigned char)*text;
    int digit = isdigit(c) ? c - '0' : isalpha(c) ? tolower(c) - 'a' + 10 : 99;
    if (digit >= base) break;
    if (value > (ULONG_MAX - digit) / base) *overflow = 1;
    value = value * base + digit;
  }
  if (end) *end = (char *)(digits ? text : start);
  return value;
}

unsigned long strtoul(const char *restrict text, char **restrict end, int base) {
  int negative, overflow;
  unsigned long value = parse(text, end, base, &negative, &overflow);
  if (overflow) return ULONG_MAX;
  return negative ? -value : value;
}

long strtol(const char *restrict text, char **restrict end, int base) {
  int negative, overflow;
  unsigned long value = parse(text, end, base, &negative, &overflow);
  if (overflow || value > (unsigned long)LONG_MAX + negative) return negative ? LONG_MIN : LONG_MAX;
  return (long)(negative ? -value : value);
}

int atoi(const char *text) { return (int)strtol(text, NULL, 10); }
long atol(const char *text) { return strtol(text, NULL, 10); }

/* Heapsort: never slow, whatever the input, and nothing to allocate. */
void qsort(void *base, size_t count, size_t size, int (*compare)(const void *, const void *)) {
  char *items = base;
#define ITEM(i) (items + (i) * size)
#define SWAP(i, j)                              \
  for (size_t k = 0; k < size; k++) {           \
    char kept = ITEM(i)[k];                     \
    ITEM(i)[k] = ITEM(j)[k];                    \
    ITEM(j)[k] = kept;                          \
  }
  for (size_t start = count / 2, end = count; end > 1;) {
    if (start > 0) {
      start--;
    } else {
      end--;
      SWAP(0, end)
    }
    for (size_t root = start, child; (child = 2 * root + 1) < end; root = child) {
      if (child + 1 < end && compare(ITEM(child), ITEM(child + 1)) < 0) child++;
      if (compare(ITEM(root), ITEM(child)) >= 0) break;
      SWAP(root, child)
    }
  }
}
