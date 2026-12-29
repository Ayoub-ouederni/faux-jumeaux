/* The calls of fj.h on an ordinary computer, to run the same adapters without the machine.
 *
 * Input: any number of inputs, each after its length. Output: for each of them how the program stopped (its exit
 * code, or 255 if it crashed), the length of its output, and its output. Compile with -Dmain=program. */
#undef main
#include "fj.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

#define ROOM (64u << 20)

int program(void);

static struct { unsigned length; char bytes[ROOM]; } *output; /* shared with the child */
static char input[1 << 16];
static unsigned input_length, input_read;

size_t fj_read(void *buffer, size_t length) {
  if (length > input_length - input_read) length = input_length - input_read;
  memcpy(buffer, input + input_read, length);
  input_read += length;
  return length;
}
void fj_write(const void *buffer, size_t length) {
  if (length > ROOM - output->length) abort();
  memcpy(output->bytes + output->length, buffer, length);
  output->length += length;
}
void fj_write_int(int value) { fj_write(&value, sizeof value); }
_Noreturn void fj_out_of_scope(void) { _exit(4); }
_Noreturn void fj_out_of_memory(void) { _exit(3); }
_Noreturn void fj_crash(void) { abort(); }

int main(void) {
  output = mmap(NULL, sizeof *output, PROT_READ | PROT_WRITE, MAP_SHARED | MAP_ANON, -1, 0);
  if (output == MAP_FAILED) return 1;
  while (fread(&input_length, sizeof input_length, 1, stdin) == 1) {
    if (input_length > sizeof input || fread(input, 1, input_length, stdin) != input_length) return 1;
    output->length = 0;
    /* A child for each input: a crash, or what the program leaves behind, must not touch the next one. */
    pid_t child = fork();
    if (child == 0) _exit(program());
    int status;
    if (child < 0 || waitpid(child, &status, 0) != child) return 1;
    unsigned stopped = WIFEXITED(status) ? WEXITSTATUS(status) : 255;
    fwrite(&stopped, sizeof stopped, 1, stdout);
    fwrite(&output->length, sizeof output->length, 1, stdout);
    fwrite(output->bytes, 1, output->length, stdout);
  }
  return 0;
}
