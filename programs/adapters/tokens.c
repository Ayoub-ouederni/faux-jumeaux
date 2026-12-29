/* Compares JSON tokenizers: everything jsmn says about a text.
 *
 * Input: any bytes. Output: how many tokens there are, first when jsmn only counts them, then when it keeps
 * them; then the kind, the start, the end and the size of each.
 */
#include "tokens.h"

#include "fj.h"

#define MAX_INPUT 60000

int main(void) {
  static char text[MAX_INPUT];
  static struct token tokens[MAX_TOKENS];
  size_t length = 0, more;
  while (length < MAX_INPUT && (more = fj_read(text + length, MAX_INPUT - length))) length += more;

  fj_write_int(count_tokens(text, length));
  int count = read_tokens(text, length, tokens, MAX_TOKENS);
  fj_write_int(count);
  for (int i = 0; i < count; i++) fj_write(&tokens[i], sizeof tokens[i]);
  return 0;
}
