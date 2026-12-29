/* What an HTTP parser does for programs/adapters/http.c. Provided for picohttpparser by picohttpparser.c, and
 * for its rewrite by programs/rust/lineup. */
#ifndef HTTP_H
#define HTTP_H

#include <stddef.h>

#define MAX_HEADERS 32

/* Where something is in the text. Both are -1 if it is nowhere. */
struct part { int start, length; };

struct message {
  int result; /* the length of the message, -1 if it is not valid, -2 if the end is missing */
  int minor_version, status;
  struct part method, path, reason;
  int header_count;
  struct { struct part name, value; } headers[MAX_HEADERS];
};

/* Each one fills what it knows of `message`, whose numbers are all -1 before. */
void read_request(const char *text, size_t length, struct message *message);
void read_response(const char *text, size_t length, struct message *message);
void read_headers(const char *text, size_t length, struct message *message);

/* Takes the "chunked" encoding away, in place. Returns what is left after it, -1 or -2 as above, and changes
 * `length` to what has been decoded. */
int decode_chunks(char *text, size_t *length);

#endif
