/* The little a C library needs to run on the machine. The original and its rewrite are linked with
 * this same file, so it cannot make them differ. */
#include "fj.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define RAM_SIZE (16u << 20)
/* The machine takes at most 64 KB at a time. */
#define MOST_WRITTEN (32u << 10)

__attribute__((naked, used, section(".text.start"))) void _start(void) {
  __asm__("call main\n li a7, 0\n ecall\n");
}

/* --- Calls to the machine ------------------------------------------------------------------- */

static size_t call(size_t number, size_t first, size_t second) {
  register size_t a0 __asm__("a0") = first;
  register size_t a1 __asm__("a1") = second;
  register size_t a7 __asm__("a7") = number;
  __asm__ volatile("ecall" : "+r"(a0) : "r"(a1), "r"(a7) : "memory");
  return a0;
}

size_t fj_read(void *buffer, size_t length) { return call(1, (size_t)buffer, length); }
void fj_write(const void *buffer, size_t length) {
  for (const char *next = buffer; length > 0;) {
    size_t piece = length < MOST_WRITTEN ? length : MOST_WRITTEN;
    call(2, (size_t)next, piece);
    next += piece;
    length -= piece;
  }
}
void fj_write_int(int value) { fj_write(&value, sizeof value); }

_Noreturn void exit(int code) { call(0, (size_t)code, 0); __builtin_unreachable(); }
_Noreturn void fj_out_of_memory(void) { call(3, 0, 0); __builtin_unreachable(); }
_Noreturn void fj_out_of_scope(void) { call(4, 0, 0); __builtin_unreachable(); }
_Noreturn void fj_crash(void) { __asm__ volatile("ebreak"); __builtin_unreachable(); }
_Noreturn void abort(void) { fj_crash(); }

/* --- Heap ------------------------------------------------------------------------------------
 * Blocks are handed out one after the other, always blank, and only the last one can be given back.
 * Running out stops the program with "out of memory" instead of returning NULL: an image that merely
 * announces a huge size must not be able to fake a difference. */

extern char __heap_start;
static char *heap_end;

struct block { size_t size; size_t unused[3]; };

static struct block *header(void *memory) { return (struct block *)memory - 1; }
static size_t round_up(size_t size) { return (size + 15) & ~(size_t)15; }
static size_t room(void) { return RAM_SIZE - 16 - (size_t)heap_end; }

void *malloc(size_t size) {
  if (!heap_end) heap_end = &__heap_start;
  if (size > RAM_SIZE || round_up(size) + sizeof(struct block) > room()) fj_out_of_memory();
  struct block *block = (struct block *)heap_end;
  block->size = round_up(size);
  heap_end += sizeof(struct block) + block->size;
  return block + 1;
}

static int is_last(void *memory) { return (char *)memory + header(memory)->size == heap_end; }

void free(void *memory) {
  if (memory && is_last(memory)) {
    heap_end = (char *)header(memory);
    memset(heap_end, 0, sizeof(struct block) + header(memory)->size);
  }
}

void *calloc(size_t count, size_t size) {
  if (size && count > (size_t)-1 / size) return NULL;
  return malloc(count * size);
}

void *realloc(void *memory, size_t size) {
  if (!memory) return malloc(size);
  size_t old = header(memory)->size;
  if (size <= old) return memory;
  if (is_last(memory)) {
    if (size > RAM_SIZE || round_up(size) - old > room()) fj_out_of_memory();
    heap_end += round_up(size) - old;
    header(memory)->size = round_up(size);
    return memory;
  }
  return memcpy(malloc(size), memory, old);
}

/* --- Strings -------------------------------------------------------------------------------- */

void *memcpy(void *restrict to, const void *restrict from, size_t length) {
  char *a = to;
  const char *b = from;
  if ((((size_t)a | (size_t)b) & 3) == 0)
    for (; length >= 4; a += 4, b += 4, length -= 4) *(unsigned *)a = *(const unsigned *)b;
  while (length--) *a++ = *b++;
  return to;
}

void *memmove(void *to, const void *from, size_t length) {
  char *a = to;
  const char *b = from;
  if (a <= b || a >= b + length) return memcpy(to, from, length);
  while (length--) a[length] = b[length];
  return to;
}

void *memset(void *to, int value, size_t length) {
  char *a = to;
  unsigned word = (unsigned char)value * 0x01010101u;
  for (; length && ((size_t)a & 3); length--) *a++ = value;
  for (; length >= 4; a += 4, length -= 4) *(unsigned *)a = word;
  while (length--) *a++ = value;
  return to;
}

int memcmp(const void *x, const void *y, size_t length) {
  const unsigned char *a = x, *b = y;
  for (; length--; a++, b++)
    if (*a != *b) return *a - *b;
  return 0;
}

size_t strlen(const char *text) {
  size_t length = 0;
  while (text[length]) length++;
  return length;
}

int strncmp(const char *a, const char *b, size_t length) {
  for (; length--; a++, b++) {
    if (*a != *b) return (unsigned char)*a - (unsigned char)*b;
    if (!*a) return 0;
  }
  return 0;
}

int strcmp(const char *a, const char *b) { return strncmp(a, b, (size_t)-1); }

char *strpbrk(const char *text, const char *accept) {
  for (; *text; text++)
    for (const char *a = accept; *a; a++)
      if (*a == *text) return (char *)text;
  return NULL;
}

/* --- Files: there are none. Opening one always fails. ---------------------------------------- */

int errno;
FILE *stderr;
FILE *fdopen(int file, const char *mode) { return NULL; }
int fclose(FILE *file) { return 0; }
size_t fread(void *to, size_t size, size_t count, FILE *file) { return 0; }
size_t fwrite(const void *from, size_t size, size_t count, FILE *file) { return 0; }
int fprintf(FILE *file, const char *format, ...) { return 0; }
int open(const char *path, int flags, ...) { return -1; }
int close(int file) { return -1; }
