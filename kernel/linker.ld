/*
 * Filename: linker.ld
 * Purpose: Defines the AArch64 kernel memory layout, section placement and linker symbols.
 */

ENTRY(_start)

SECTIONS
{
    . = 0x40200000;
    __kernel_start = .;

    .text : ALIGN(16)
    {
        KEEP(*(.text.boot))

        . = ALIGN(2048);
        __vectors_start = .;
        KEEP(*(.text.vectors))
        __vectors_end = .;

        *(.text .text.*)
    }

    .rodata : ALIGN(16)
    {
        KEEP(*(.rodata.splash))
        *(.rodata .rodata.*)
    }

    .data : ALIGN(16)
    {
        *(.data .data.*)
    }

    .bss (NOLOAD) : ALIGN(16)
    {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    }

    .stack (NOLOAD) : ALIGN(16)
    {
        __stack_bottom = .;
        . += 0x10000;
        __stack_top = .;
    }

    . = ALIGN(4096);
    __kernel_end = .;
}