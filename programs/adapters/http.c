/* Compares HTTP parsers: everything picohttpparser says about a text, read as a request, as a response, as
 * headers alone, and as a body in chunks.
 *
 * Input: any bytes. Output: the four answers.
 */
#include "http.h"

#include <string.h>

#include "fj.h"

#define MAX_INPUT 60000

static char text[MAX_INPUT];
static size_t length;

static void show(void (*read)(const char *, size_t, struct message *)) {
  static struct message message;
  memset(&message, -1, sizeof message);
  read(text, length, &message);
  fj_write(&message, offsetof(struct message, headers));
  if (message.header_count > 0) fj_write(message.headers, message.header_count * sizeof message.headers[0]);
}

int main(void) {
  size_t more;
  while (length < MAX_INPUT && (more = fj_read(text + length, MAX_INPUT - length))) length += more;
  show(read_request);
  show(read_response);
  show(read_headers);
  int left = decode_chunks(text, &length);
  fj_write_int(left);
  if (left != -1) {
    fj_write_int((int)length);
    fj_write(text, length);
  }
  return 0;
}
