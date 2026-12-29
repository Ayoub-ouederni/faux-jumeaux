/* Enters and leaves user mode, and counts what the program does there. */
.option norvc
.equ CAUSE, 32 * 4
.equ PC, 33 * 4
.equ STEPS, 34 * 4
/* Instructions of ours between the two looks at minstret: lw, mret, csrrw, sw. */
.equ OURS, 4
.equ MPP, 0x1800
.equ RAM_SIZE, 16 << 20
.equ BELOW_THAT, 1 << 3
.equ EXECUTE, 1 << 2
.equ WRITE, 1 << 1
.equ READ, 1

.section .text.start
.globl _start
_start:
  la t0, trap
  csrw mtvec, t0
  csrw mcounteren, zero        /* the program sees no clock */
  li t0, RAM_SIZE >> 2         /* the program only sees its own memory, and may use all of it */
  csrw pmpaddr0, t0
  li t0, BELOW_THAT | READ | WRITE | EXECUTE
  csrw pmpcfg0, t0
  la t0, result
  csrw mscratch, t0
  la t1, task
  lw t1, 4(t1)
  sw t1, 2 * 4(t0)             /* sp */
  j leave

.align 2
trap:
  csrrw sp, mscratch, sp
  sw t0, 5 * 4(sp)
  csrr t0, minstret
.irp n, 1,3,4,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
  sw x\n, \n * 4(sp)
.endr
  lw t1, STEPS(sp)
  add t0, t0, t1
  addi t0, t0, -OURS
  sw t0, STEPS(sp)
  csrr t0, mscratch
  sw t0, 2 * 4(sp)
  csrw mscratch, sp
  csrr t0, mcause
  sw t0, CAUSE(sp)
  csrr t0, mepc
  sw t0, PC(sp)
  la sp, stack_top
  call trapped

leave:
  csrr sp, mscratch
  li t0, MPP
  csrc mstatus, t0
  lw t0, PC(sp)
  csrw mepc, t0
.irp n, 1,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
  lw x\n, \n * 4(sp)
.endr
  csrw minstret, zero
  lw sp, 2 * 4(sp)
  mret
