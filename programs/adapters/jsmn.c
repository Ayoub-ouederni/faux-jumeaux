/* jsmn, as programs/adapters/tokens.c uses it. */
#include "jsmn.h"

#include "tokens.h"

int count_tokens(const char *text, size_t length) {
  jsmn_parser parser;
  jsmn_init(&parser);
  return jsmn_parse(&parser, text, length, NULL, 0);
}

int read_tokens(const char *text, size_t length, struct token *tokens, int room) {
  static jsmntok_t found[MAX_TOKENS];
  jsmn_parser parser;
  jsmn_init(&parser);
  int count = jsmn_parse(&parser, text, length, found, room);
  for (int i = 0; i < count; i++)
    tokens[i] = (struct token){found[i].type, found[i].start, found[i].end, found[i].size};
  return count;
}
