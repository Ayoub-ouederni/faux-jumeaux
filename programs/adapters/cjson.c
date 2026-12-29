/* cJSON, as programs/adapters/json.c uses it. */
#include <string.h>

#include "cJSON.h"
#include "json.h"

void read_and_write_back(const char *text, size_t length) {
  cJSON *value = cJSON_Parse(text);
  char *written = value ? cJSON_PrintUnformatted(value) : NULL;
  if (written) write_back(written, strlen(written));
  else refuse();
}
