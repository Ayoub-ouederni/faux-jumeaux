/* What the Rust standard library asks of the RISC Zero target, whose instruction set is ours.
 * A panic counts as a crash; there is no console, no environment, and no randomness. */
#include "fj.h"

#include <stdlib.h>

_Noreturn void sys_halt(void) { fj_crash(); }
_Noreturn void sys_panic(const char *message, size_t length) { fj_crash(); }
void sys_log(const char *message, size_t length) {}

void sys_rand(unsigned *words, size_t count) {
  while (count--) *words++ = 0;
}

size_t sys_getenv(unsigned *words, size_t count, const char *name, size_t length) { return (size_t)-1; }
size_t sys_argc(void) { return 0; }
size_t sys_argv(unsigned *words, size_t count, size_t index) { return 0; }

void *sys_alloc_aligned(size_t size, size_t alignment) {
  size_t memory = (size_t)malloc(size + alignment);
  return (void *)((memory + alignment - 1) & ~(alignment - 1));
}

size_t sys_read(unsigned file, void *to, size_t length) { return 0; }
void sys_write(unsigned file, const void *from, size_t length) {}
