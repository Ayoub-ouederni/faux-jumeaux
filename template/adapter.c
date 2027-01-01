/* The adapter: turns bytes into a call of your library, and its answer into bytes.
 * The same file is compiled with the original and with the rewrite. This is all you have to write. */
#include "fj.h"

long parse_duration(const char *text);

int main(void) {
  char text[33] = {0};
  if (fj_read(text, 32) == 0) fj_out_of_scope(); /* we agreed not to compare empty texts */
  fj_write_int(parse_duration(text));
  return 0;
}
