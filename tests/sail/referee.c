/* Plays the part of the contract on another RISC-V computer: starts a program in user mode, answers its
 * calls as crates/machine/src/lib.rs says, and leaves how it ended between begin_signature and end_signature.
 * The program itself is not changed in any way. See tests/sail.mjs. */

#define RAM_SIZE (16u << 20)
#define MAX_TRANSFER (64u << 10)
#define MAX_OUTPUT (128u << 10)
enum { A0 = 10, A1 = 11, A7 = 17 };
enum { CALL_FROM_USER_MODE = 8 };
enum { EXIT = 0, READ = 1, WRITE = 2 };

typedef unsigned int word;
typedef unsigned char byte;

/* Written by crates/machine/tests/sail.rs, at the addresses of link.ld. */
extern const struct { word code_len, stack_top, input_len; } task;
extern const byte input[];

extern struct { word registers[32], cause, pc, steps, output_len; } result;
extern byte output[MAX_OUTPUT];
extern volatile word tohost[2];

static word read_so_far;

_Noreturn static void finish(void) {
  for (;;) tohost[0] = 1;
}

/* Comes here from entry.S, with all registers of the program already in `result`. */
void trapped(void) {
  word *x = result.registers;
  word address = x[A0], length = x[A1];
  if (result.cause != CALL_FROM_USER_MODE) finish();
  switch (x[A7]) {
    case READ:
      if (length > task.input_len - read_so_far) length = task.input_len - read_so_far;
      if (address < task.code_len || address > RAM_SIZE || length > RAM_SIZE - address) finish();
      for (word i = 0; i < length; i++) ((byte *)address)[i] = input[read_so_far++];
      x[A0] = length;
      break;
    case WRITE:
      if (address > RAM_SIZE || length > RAM_SIZE - address) finish();
      if (length > MAX_TRANSFER || result.output_len + length > MAX_OUTPUT) finish();
      for (word i = 0; i < length; i++) output[result.output_len++] = ((const byte *)address)[i];
      break;
    default:
      finish();
  }
  /* A call counts as one step, but this processor does not count it as an instruction done. */
  result.steps++;
  result.pc += 4;
}
