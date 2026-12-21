.section .text.boot, "ax"
.global _start
.type _start, %function

_start:
    msr daifset, #0xf

    // Enable FP/Advanced SIMD.
    mov x0, #0x300000
    msr cpacr_el1, x0
    isb

    // Establish bootstrap stack.
    ldr x0, =__stack_top
    mov sp, x0

    // Install EL1 exception vector table.
    ldr x0, =exception_vectors
    msr vbar_el1, x0
    isb

    // Clear BSS.
    ldr x0, =__bss_start
    ldr x1, =__bss_end

1:
    cmp x0, x1
    b.hs 2f
    str xzr, [x0], #8
    b 1b

2:
    // Pass QEMU's bare-metal FDT address to the Rust kernel.
    movz x0, #0x4000, lsl #16
    bl rust_main

3:
    wfe
    b 3b

.size _start, . - _start