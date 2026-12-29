/* What a program can do on the Faux Jumeaux machine: read its input, write its output, stop. */
#ifndef FJ_H
#define FJ_H

#include <stddef.h>

/* Copies the next bytes of the input into `buffer`. Returns how many, 0 at the end of the input. */
size_t fj_read(void *buffer, size_t length);

/* Appends to the output: the bytes that are compared. */
void fj_write(const void *buffer, size_t length);

/* Convenience for adapters: writes a number as 4 little-endian bytes. */
void fj_write_int(int value);

/* "We agreed not to compare this input." Only counts when the original says it; a rewrite that says
 * it where the original answers is treated as if it had crashed. */
_Noreturn void fj_out_of_scope(void);

/* "The memory is full." Never counts as a difference. `malloc` calls it by itself. */
_Noreturn void fj_out_of_memory(void);

/* Stops as a crash does. `abort`, failed assertions and Rust panics end here. */
_Noreturn void fj_crash(void);

#endif
