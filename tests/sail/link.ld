/* The referee lives far above the memory of the program, which starts at 0. */
ENTRY(_start)
SECTIONS
{
  . = 0x80000000;
  .text : { *(.text.start) *(.text .text.*) }
  .bss (NOLOAD) : { *(.bss .bss.*) *(.sbss .sbss.*) . = ALIGN(16); . += 0x1000; stack_top = .; }
  . = 0x80010000;
  .tohost (NOLOAD) : { tohost = .; . += 8; fromhost = .; . += 8; }
  . = 0x80020000;
  .result (NOLOAD) : { begin_signature = .; result = .; . += 36 * 4; output = .; . += 0x20000; end_signature = .; }
  task = 0x80080000;
  input = 0x80080100;
  /DISCARD/ : { *(.comment) *(.riscv.attributes) *(.eh_frame*) *(.note*) }
}
