/*
 * Filename: exception.S
 * Purpose: Implements AArch64 exception vectors, register preservation and controlled exception recovery.
 */

.section .text.vectors, "ax"
.balign 2048

.global exception_vectors
.type exception_vectors, %function

exception_vectors:
    // Current EL with SP0
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124

    // Current EL with SPx
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124

    // Lower EL, AArch64
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124

    // Lower EL, AArch32
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124
    b exception_entry
    .space 124

.size exception_vectors, . - exception_vectors

.section .text, "ax"

.global exception_entry
.type exception_entry, %function

exception_entry:
    // Preserve scratch registers on the interrupted stack.
    sub sp, sp, #32
    stp x0, x1, [sp, #0]
    stp x16, x17, [sp, #16]

    // Preserve the original stack-frame address.
    mov x16, sp

    // Retrieve the CPU-local exception-stack top through TPIDR_EL1.
    mrs x17, tpidr_el1
    cbz x17, 1f
    ldr x17, [x17, #16]
    cbnz x17, 2f

    // If CPU-local state is unavailable, retain the interrupted stack.
1:
    add x17, x16, #32

    // Switch to the exception stack.
2:
    mov sp, x17
    sub sp, sp, #224

    // Save all remaining interrupted general-purpose registers.
    stp x2, x3, [sp, #0]
    stp x4, x5, [sp, #16]
    stp x6, x7, [sp, #32]
    stp x8, x9, [sp, #48]
    stp x10, x11, [sp, #64]
    stp x12, x13, [sp, #80]
    stp x14, x15, [sp, #96]
    stp x18, x19, [sp, #112]
    stp x20, x21, [sp, #128]
    stp x22, x23, [sp, #144]
    stp x24, x25, [sp, #160]
    stp x26, x27, [sp, #176]
    stp x28, x29, [sp, #192]
    str x30, [sp, #208]

    // Preserve the interrupted stack-frame address.
    str x16, [sp, #216]

    // Capture architectural exception state.
    mrs x0, esr_el1
    mrs x1, elr_el1
    mrs x2, far_el1
    mrs x3, spsr_el1

    // Rust returns true only when it has safely handled the exception.
    bl rust_exception_handler

    cbz x0, 3f

    // Restore the interrupted general-purpose registers.
    ldp x2, x3, [sp, #0]
    ldp x4, x5, [sp, #16]
    ldp x6, x7, [sp, #32]
    ldp x8, x9, [sp, #48]
    ldp x10, x11, [sp, #64]
    ldp x12, x13, [sp, #80]
    ldp x14, x15, [sp, #96]
    ldp x18, x19, [sp, #112]
    ldp x20, x21, [sp, #128]
    ldp x22, x23, [sp, #144]
    ldp x24, x25, [sp, #160]
    ldp x26, x27, [sp, #176]
    ldp x28, x29, [sp, #192]
    ldr x30, [sp, #208]

    // Return to the interrupted stack and restore the scratch registers.
    ldr x16, [sp, #216]
    mov sp, x16
    ldp x0, x1, [sp, #0]
    ldp x16, x17, [sp, #16]
    add sp, sp, #32
    eret

3:
    // Unhandled exceptions remain on the exception stack.
    wfe
    b 3b

.size exception_entry, . - exception_entry

// Deliberately faulting store used by the MMU permission tests.
.global mmu_faulting_store
.type mmu_faulting_store, %function

mmu_faulting_store:
    str x1, [x0]

.global mmu_faulting_store_recovery
mmu_faulting_store_recovery:
    ret

.size mmu_faulting_store, . - mmu_faulting_store

// Deliberately execute a function pointer for the MMU execute-permission test.
.global mmu_faulting_execute
.type mmu_faulting_execute, %function

mmu_faulting_execute:
    mov x9, x30
    blr x0

.global mmu_faulting_execute_recovery
mmu_faulting_execute_recovery:
    mov x30, x9
    ret

.size mmu_faulting_execute, . - mmu_faulting_execute