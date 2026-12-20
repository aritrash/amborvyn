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
    // Capture architectural exception state.
    mrs x0, esr_el1
    mrs x1, elr_el1
    mrs x2, far_el1
    mrs x3, spsr_el1

    // Transfer control to the Rust diagnostic handler.
    bl rust_exception_handler

1:
    wfe
    b 1b

.size exception_entry, . - exception_entry