/* The calls of fj.h on an ordinary computer, to run the same adapters without the machine. */
#include "fj.h"

#include <stdio.h>
#include <stdlib.h>

size_t fj_read(void *buffer, size_t length) { return fread(buffer, 1, length, stdin); }
void fj_write(const void *buffer, size_t length) { fwrite(buffer, 1, length, stdout); }
void fj_write_int(int value) { fj_write(&value, sizeof value); }
_Noreturn void fj_out_of_scope(void) { exit(4); }
_Noreturn void fj_out_of_memory(void) { exit(3); }
_Noreturn void fj_crash(void) { abort(); }
