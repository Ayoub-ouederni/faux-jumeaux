/* Lets the official riscv-tests run on the Faux Jumeaux machine: they exit with 0 when they pass,
 * and with the number of the failing case otherwise. */
#ifndef RISCV_TEST_H
#define RISCV_TEST_H

#define RVTEST_RV32U .macro init; .endm
#define RVTEST_RV64U RVTEST_RV32U
#define TESTNUM gp

#define RVTEST_CODE_BEGIN .section .text.start, "ax"; .globl _start; _start: li gp, 0;
#define RVTEST_CODE_END ebreak
#define RVTEST_PASS li a0, 0; li a7, 93; ecall
#define RVTEST_FAIL mv a0, gp; li a7, 93; ecall
#define RVTEST_DATA_BEGIN .align 4;
#define RVTEST_DATA_END

#endif
