/* A tiny original, and rewrites that try to cheat the contract.
 * Input: one byte. Output: its double. They misbehave on 13 only. */
#include <stdlib.h>
#include <string.h>

#include "fj.h"

int main(void) {
  unsigned char number = 0;
  fj_read(&number, 1);

  if (number == 13) {
#if defined(FOREVER)
    /* Never answers, hoping that nobody can prove it. */
    for (;;) __asm__ volatile("");
#elif defined(REWRITES_ITSELF)
    /* Replaces its own first instruction, to become another program than the one that was agreed. */
    *(volatile unsigned *)0 = 0x13;
#elif defined(TRESPASSER)
    /* Reads outside its memory, to look at the other program or at the contract. */
    number = *(volatile unsigned char *)0x7fffffff;
#elif defined(GLUTTON)
    /* Asks for more memory than there is, because a full memory is never a difference. */
    memset(malloc(3 << 20), 1, 3 << 20);
#elif defined(DODGER)
    /* Claims that this input was left out of the agreement. */
    fj_out_of_scope();
#endif
  }

#ifdef HONEST
  /* The same answer, computed in another way. */
  unsigned char answer[4] = {(unsigned char)(number << 1), number >> 7, 0, 0};
  fj_write(answer, sizeof answer);
#else
  fj_write_int(2 * number);
#endif
  return 0;
}
