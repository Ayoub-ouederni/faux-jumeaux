/* Layout expected by the machine: code, then stack, then data, then heap.
 * The stack grows down towards the code, which cannot be written: an overflow is always noticed. */
ENTRY(_start)
STACK_SIZE = DEFINED(STACK_SIZE) ? STACK_SIZE : 0x10000;

SECTIONS
{
  . = 0;
  .text : { KEEP(*(.text.start)) *(.text .text.*) . = ALIGN(4); }
  __code_end = .;
  . = ALIGN(. + STACK_SIZE, 16);
  __data_start = .;
  .rodata : { *(.rodata .rodata.*) *(.srodata .srodata.*) }
  .data : { *(.data .data.*) *(.sdata .sdata.*) }
  __data_end = .;
  .bss (NOLOAD) : { *(.sbss .sbss.*) *(.bss .bss.*) *(COMMON) }
  . = ALIGN(16);
  __heap_start = .;
  /DISCARD/ : { *(.comment) *(.riscv.attributes) *(.eh_frame*) *(.note*) }
}
