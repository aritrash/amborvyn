/*
 * Filename: boot-pi4.S
 * Purpose: Enters Amborvyn on Raspberry Pi 4, preserves the firmware DTB pointer and establishes EL1 state.
 */

.section .text.boot, "ax"
.global _start
.type _start, %function

_start:
    msr daifset, #0xf

    // Preserve the device-tree pointer supplied by Raspberry Pi firmware.
    mov x20, x0

    // Raspberry Pi firmware may enter at EL2; transition to AArch64 EL1 if needed.
    mrs x1, CurrentEL
    cmp x1, #0x8
    b.eq .Lfrom_el2
    cmp x1, #0x4
    b.eq .Lat_el1
    b .Lhalt

.Lfrom_el2:
    mov x2, #0x80000000
    msr hcr_el2, x2
    // Do not trap SIMD/FP accesses back to EL2 after entering EL1.
    msr cptr_el2, xzr
    mov x2, #3
    msr cnthctl_el2, x2
    msr cntvoff_el2, xzr
    mov x2, #0x3C5
    msr spsr_el2, x2
    adr x2, .Lat_el1
    msr elr_el2, x2
    eret

.Lat_el1:
    msr daifset, #0xf
    msr spsel, #1
    isb

    // Enable FP/Advanced SIMD.
    mov x0, #0x300000
    msr cpacr_el1, x0
    isb

    // Establish CPU0's independent bootstrap stack.
    ldr x0, =__bootstrap_stacks_start
    mov x1, #0x4000
    add sp, x0, x1

    // Install EL1 exception vectors.
    ldr x0, =exception_vectors
    msr vbar_el1, x0
    isb

    // CPU0 is the sole owner of primary BSS initialization.
    ldr x0, =__bss_start
    ldr x1, =__bss_end

1:
    cmp x0, x1
    b.hs 2f
    str xzr, [x0], #8
    b 1b

2:
    // Switch CPU0 to its dedicated kernel/exception stack.
    ldr x0, =__kernel_stacks_start
    mov x1, #0x10000
    add sp, x0, x1

    // Pass the firmware-provided FDT address unchanged to the shared Rust entry point.
    mov x0, x20
    bl rust_main

.Lhalt:
    wfe
    b .Lhalt
