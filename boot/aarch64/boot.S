/*
 * Filename: boot.S
 * Purpose: Implements AArch64 primary and secondary CPU bootstrap entry paths with independent per-CPU stacks.
 */

.section .text.boot, "ax"
.global _start
.type _start, %function

_start:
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

    // Install EL1 exception vector table.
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

    // Pass QEMU's bare-metal FDT address to the Rust kernel.
    movz x0, #0x4000, lsl #16
    bl rust_main

3:
    wfe
    b 3b

.size _start, . - _start


/*
 * Secondary CPU entry.
 *
 * PSCI CPU_ON supplies the logical CPU ID through context_id (x3),
 * which becomes x0 at this entry point.
 *
 * This entry is intentionally not activated yet.
 */

.global secondary_cpu_entry
.type secondary_cpu_entry, %function

secondary_cpu_entry:
    msr daifset, #0xf
    msr spsel, #1
    isb

    // Reject invalid logical CPU IDs before selecting a stack.
    cmp x0, #8
    b.hs secondary_cpu_park

    // Preserve the logical CPU ID across initialization.
    mov x19, x0

    // Enable FP/Advanced SIMD.
    mov x1, #0x300000
    msr cpacr_el1, x1
    isb

    // Select this CPU's bootstrap stack.
    add x1, x19, #1
    lsl x1, x1, #14
    ldr x2, =__bootstrap_stacks_start
    add sp, x2, x1

    // Install this CPU's EL1 exception vector table.
    ldr x1, =exception_vectors
    msr vbar_el1, x1
    isb

    // Switch to this CPU's dedicated kernel/exception stack.
    add x1, x19, #1
    lsl x1, x1, #16
    ldr x2, =__kernel_stacks_start
    add sp, x2, x1

    // Enter the secondary Rust initialization path.
    mov x0, x19
    bl rust_secondary_main

secondary_cpu_park:
    wfe
    b secondary_cpu_park

.size secondary_cpu_entry, . - secondary_cpu_entry