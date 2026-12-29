/* What a JSON tokenizer does for programs/adapters/tokens.c. Provided for jsmn by jsmn.c, and for its
 * rewrite by programs/rust/lineup. */
#ifndef TOKENS_H
#define TOKENS_H

#include <stddef.h>

#define MAX_TOKENS 1024

struct token { int type, start, end, size; };

/* Returns how many tokens the text has, or the error of jsmn, without keeping them. */
int count_tokens(const char *text, size_t length);

/* Fills `tokens`. Returns how many there are, or the error of jsmn. */
int read_tokens(const char *text, size_t length, struct token *tokens, int room);

#endif
