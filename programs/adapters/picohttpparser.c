/* picohttpparser, as programs/adapters/http.c uses it. */
#include <picohttpparser.h>

#include "http.h"

static struct phr_header headers[MAX_HEADERS];

static struct part part(const char *text, const char *from, size_t length) {
  return from ? (struct part){(int)(from - text), (int)length} : (struct part){-1, -1};
}

static void keep(struct message *message, const char *text, int result, size_t count) {
  message->result = result;
  message->header_count = (int)count;
  for (size_t i = 0; i < count; i++) {
    message->headers[i].name = part(text, headers[i].name, headers[i].name_len);
    message->headers[i].value = part(text, headers[i].value, headers[i].value_len);
  }
}

void read_request(const char *text, size_t length, struct message *message) {
  const char *method, *path;
  size_t method_length, path_length, count = MAX_HEADERS;
  int result = phr_parse_request(text, length, &method, &method_length, &path, &path_length,
                                 &message->minor_version, headers, &count, 0);
  keep(message, text, result, count);
  message->method = part(text, method, method_length);
  message->path = part(text, path, path_length);
}

void read_response(const char *text, size_t length, struct message *message) {
  const char *reason;
  size_t reason_length, count = MAX_HEADERS;
  int result = phr_parse_response(text, length, &message->minor_version, &message->status, &reason,
                                  &reason_length, headers, &count, 0);
  keep(message, text, result, count);
  message->reason = part(text, reason, reason_length);
}

void read_headers(const char *text, size_t length, struct message *message) {
  size_t count = MAX_HEADERS;
  int result = phr_parse_headers(text, length, headers, &count, 0);
  keep(message, text, result, count);
}

int decode_chunks(char *text, size_t *length) {
  struct phr_chunked_decoder decoder = {.consume_trailer = 1};
  return (int)phr_decode_chunked(&decoder, text, length);
}
