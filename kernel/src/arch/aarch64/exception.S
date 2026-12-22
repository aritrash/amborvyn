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
    // Preserve all general-purpose registers.
    sub sp, sp, #256
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x19, [sp, #144]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]
    str x30, [sp, #240]

    // Capture architectural exception state.
    mrs x0, esr_el1
    mrs x1, elr_el1
    mrs x2, far_el1
    mrs x3, spsr_el1

    // Rust returns true only when it has safely handled the exception.
    bl rust_exception_handler

    cbz x0, 1f

    // Restore the interrupted context.
    ldp x0, x1, [sp, #0]
    ldp x2, x3, [sp, #16]
    ldp x4, x5, [sp, #32]
    ldp x6, x7, [sp, #48]
    ldp x8, x9, [sp, #64]
    ldp x10, x11, [sp, #80]
    ldp x12, x13, [sp, #96]
    ldp x14, x15, [sp, #112]
    ldp x16, x17, [sp, #128]
    ldp x18, x19, [sp, #144]
    ldp x20, x21, [sp, #160]
    ldp x22, x23, [sp, #176]
    ldp x24, x25, [sp, #192]
    ldp x26, x27, [sp, #208]
    ldp x28, x29, [sp, #224]
    ldr x30, [sp, #240]
    add sp, sp, #256
    eret

1:
    wfe
    b 1b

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