/* What a JSON library does for programs/adapters/json.c. Provided for cJSON by cjson.c, and for its
 * rewrites by programs/rust/lineup. */
#ifndef JSON_H
#define JSON_H

#include <stddef.h>

/* Reads a text, which ends with a zero, then says one of the two things below. */
void read_and_write_back(const char *text, size_t length);

/* "This is not JSON." */
void refuse(void);

/* "This is what I have read", without spaces. */
void write_back(const char *text, size_t length);

#endif
