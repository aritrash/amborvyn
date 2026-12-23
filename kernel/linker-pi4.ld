/*
 * Filename: linker-pi4.ld
 * Purpose: Defines the AArch64 kernel memory layout, section placement and linker symbols.
 */

ENTRY(_start)

SECTIONS
{
    . = 0x00080000;
    __kernel_start = .;

    .text : ALIGN(4096)
    {
        __text_start = .;

        KEEP(*(.text.boot))

        . = ALIGN(2048);
        __vectors_start = .;
        KEEP(*(.text.vectors))
        __vectors_end = .;

        *(.text .text.*)

        . = ALIGN(4096);
        __text_end = .;
    }

    .rodata : ALIGN(4096)
    {
        __rodata_start = .;

        KEEP(*(.rodata.splash))
        *(.rodata .rodata.*)

        . = ALIGN(4096);
        __rodata_end = .;
    }

    .data : ALIGN(4096)
    {
        __data_start = .;

        *(.data .data.*)

        . = ALIGN(4096);
        __data_end = .;
    }

    .bss (NOLOAD) : ALIGN(4096)
    {
        __bss_start = .;

        *(.bss .bss.*)
        *(COMMON)

        . = ALIGN(4096);
        __bss_end = .;
    }

    /*
    * Per-CPU stack reservation.
    * Each logical CPU receives an independent bootstrap, kernel and exception stack.
    */
    .stacks (NOLOAD) : ALIGN(4096)
    {
        __stacks_start = .;

        __bootstrap_stacks_start = .;
        __bootstrap_stack_size = 0x4000;
        . += 8 * __bootstrap_stack_size;
        __bootstrap_stacks_end = .;

        __kernel_stacks_start = .;
        __kernel_stack_size = 0x10000;
        . += 8 * __kernel_stack_size;
        __kernel_stacks_end = .;

        __exception_stacks_start = .;
        __exception_stack_size = 0x4000;
        . += 8 * __exception_stack_size;
        __exception_stacks_end = .;

        __stacks_end = .;

        /* Preserve the existing CPU0 stack symbols. */
        __stack_bottom = __kernel_stacks_start;
        __stack_top = __kernel_stacks_start + __kernel_stack_size;
    }

    . = ALIGN(4096);
    __kernel_end = .;

    ASSERT((__text_start & 0xFFF) == 0, ".text start is not page aligned")
    ASSERT((__text_end & 0xFFF) == 0, ".text end is not page aligned")
    ASSERT((__rodata_start & 0xFFF) == 0, ".rodata start is not page aligned")
    ASSERT((__rodata_end & 0xFFF) == 0, ".rodata end is not page aligned")
    ASSERT((__data_start & 0xFFF) == 0, ".data start is not page aligned")
    ASSERT((__data_end & 0xFFF) == 0, ".data end is not page aligned")
    ASSERT((__bss_start & 0xFFF) == 0, ".bss start is not page aligned")
    ASSERT((__bss_end & 0xFFF) == 0, ".bss end is not page aligned")
    ASSERT((__stack_bottom & 0xFFF) == 0, "Stack bottom is not page aligned")
    ASSERT((__stack_top & 0xFFF) == 0, "Stack top is not page aligned")
    ASSERT(__vectors_start >= __text_start, "Vector table precedes text")
    ASSERT(__vectors_end <= __text_end, "Vector table exceeds text")
}