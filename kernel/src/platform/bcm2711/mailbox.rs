/*
 * Filename: mailbox.rs
 * Purpose: Implements bounded BCM2711 firmware property-mailbox transactions.
 */

use core::ptr;

const MAILBOX_BASE: usize = 0xFE00_B880;
const MAILBOX_READ: usize = 0x00;
const MAILBOX0_STATUS: usize = 0x18;
const MAILBOX1_STATUS: usize = 0x38;
const MAILBOX_WRITE: usize = 0x20;
const MAILBOX_FULL: u32 = 1 << 31;
const MAILBOX_EMPTY: u32 = 1 << 30;
const PROPERTY_CHANNEL: u32 = 8;
const TIMEOUT_MS: u64 = 500;
const PROPERTY_WORDS: usize = 30;

#[repr(C, align(64))]
struct PropertyBuffer {
    words: [u32; PROPERTY_WORDS],
}

static mut PROPERTY_BUFFER: PropertyBuffer = PropertyBuffer { words: [0; PROPERTY_WORDS] };
static mut FB_ALLOC_BASE: u64 = 0;
static mut FB_ALLOC_SIZE: u64 = 0;

pub fn framebuffer_allocation() -> Option<(u64, u64)> {
    let base = unsafe { ptr::read_volatile(ptr::addr_of!(FB_ALLOC_BASE)) };
    let size = unsafe { ptr::read_volatile(ptr::addr_of!(FB_ALLOC_SIZE)) };
    (base != 0 && size != 0).then_some((base, size))
}

fn read_register(offset: usize) -> u32 {
    unsafe { ptr::read_volatile((MAILBOX_BASE + offset) as *const u32) }
}

fn write_register(offset: usize, value: u32) {
    unsafe { ptr::write_volatile((MAILBOX_BASE + offset) as *mut u32, value) }
}

fn timeout_expired(start: u64) -> bool {
    let frequency: u64;
    let counter: u64;
    unsafe {
        core::arch::asm!("mrs {}, cntfrq_el0", out(reg) frequency, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mrs {}, cntpct_el0", out(reg) counter, options(nomem, nostack, preserves_flags));
    }
    counter.wrapping_sub(start) >= frequency.saturating_mul(TIMEOUT_MS) / 1000
}

fn counter_now() -> u64 {
    let counter: u64;
    unsafe { core::arch::asm!("mrs {}, cntpct_el0", out(reg) counter, options(nomem, nostack, preserves_flags)); }
    counter
}

fn clean_buffer(address: usize, size: usize) {
    let mut offset = 0;
    while offset < size {
        unsafe { core::arch::asm!("dc cvac, {}", in(reg) address + offset, options(nostack, preserves_flags)); }
        offset += 64;
    }
    unsafe { core::arch::asm!("dsb sy", options(nostack, preserves_flags)); }
}

fn invalidate_buffer(address: usize, size: usize) {
    let mut offset = 0;
    while offset < size {
        unsafe { core::arch::asm!("dc ivac, {}", in(reg) address + offset, options(nostack, preserves_flags)); }
        offset += 64;
    }
    unsafe { core::arch::asm!("dsb sy", options(nostack, preserves_flags)); }
}

fn transact() -> bool {
    let buffer = ptr::addr_of_mut!(PROPERTY_BUFFER);
    let address = buffer as usize;
    if address > u32::MAX as usize || address & 0xF != 0 {
        return false;
    }

    clean_buffer(address, core::mem::size_of::<PropertyBuffer>());
    let start = counter_now();

    loop {
        if read_register(MAILBOX1_STATUS) & MAILBOX_FULL == 0 {
            write_register(MAILBOX_WRITE, (address as u32 & !0xF) | PROPERTY_CHANNEL);
            break;
        }
        if timeout_expired(start) { return false; }
        core::hint::spin_loop();
    }

    loop {
        if read_register(MAILBOX0_STATUS) & MAILBOX_EMPTY == 0 {
            let response = read_register(MAILBOX_READ);
            if response == ((address as u32 & !0xF) | PROPERTY_CHANNEL) {
                invalidate_buffer(address, core::mem::size_of::<PropertyBuffer>());
                let words = unsafe { ptr::addr_of!((*buffer).words).cast::<u32>() };
                return unsafe { ptr::read_volatile(words.add(1)) } == 0x8000_0000;
            }
        }
        if timeout_expired(start) { return false; }
        core::hint::spin_loop();
    }
}

pub fn get_core_clock_hz() -> Option<u32> {
    let buffer = ptr::addr_of_mut!(PROPERTY_BUFFER);
    let words = unsafe { ptr::addr_of_mut!((*buffer).words).cast::<u32>() };
    unsafe {
        ptr::write_bytes(words, 0, PROPERTY_WORDS);
        ptr::write_volatile(words.add(0), 8 * 4);
        ptr::write_volatile(words.add(1), 0);
        ptr::write_volatile(words.add(2), 0x0003_0002);
        ptr::write_volatile(words.add(3), 8);
        ptr::write_volatile(words.add(4), 8);
        ptr::write_volatile(words.add(5), 4);
        ptr::write_volatile(words.add(6), 0);
        ptr::write_volatile(words.add(7), 0);
    }

    if !transact() { return None; }
    let words = unsafe { ptr::addr_of!((*buffer).words).cast::<u32>() };
    let response = unsafe { [ptr::read_volatile(words.add(4)), ptr::read_volatile(words.add(5)), ptr::read_volatile(words.add(6))] };
    if response[0] & 0x8000_0000 == 0 || response[1] != 4 || response[2] == 0 { return None; }
    Some(response[2])
}

pub fn allocate_framebuffer(width: u32, height: u32) -> Option<(usize, u32, u32, u32, u32)> {
    let buffer = ptr::addr_of_mut!(PROPERTY_BUFFER);
    let words = unsafe { ptr::addr_of_mut!((*buffer).words).cast::<u32>() };
    unsafe {
        ptr::write_bytes(words, 0, PROPERTY_WORDS);
        ptr::write_volatile(words.add(0), (PROPERTY_WORDS * 4) as u32);
        ptr::write_volatile(words.add(1), 0);

        ptr::write_volatile(words.add(2), 0x0004_8003);
        ptr::write_volatile(words.add(3), 8);
        ptr::write_volatile(words.add(4), 8);
        ptr::write_volatile(words.add(5), width);
        ptr::write_volatile(words.add(6), height);

        ptr::write_volatile(words.add(7), 0x0004_8004);
        ptr::write_volatile(words.add(8), 8);
        ptr::write_volatile(words.add(9), 8);
        ptr::write_volatile(words.add(10), width);
        ptr::write_volatile(words.add(11), height);

        ptr::write_volatile(words.add(12), 0x0004_8005);
        ptr::write_volatile(words.add(13), 4);
        ptr::write_volatile(words.add(14), 4);
        ptr::write_volatile(words.add(15), 32);

        ptr::write_volatile(words.add(16), 0x0004_8006);
        ptr::write_volatile(words.add(17), 4);
        ptr::write_volatile(words.add(18), 4);
        ptr::write_volatile(words.add(19), 0);

        ptr::write_volatile(words.add(20), 0x0004_0001);
        ptr::write_volatile(words.add(21), 8);
        ptr::write_volatile(words.add(22), 4);
        ptr::write_volatile(words.add(23), 16);
        ptr::write_volatile(words.add(24), 0);

        ptr::write_volatile(words.add(25), 0x0004_0008);
        ptr::write_volatile(words.add(26), 4);
        ptr::write_volatile(words.add(27), 0);
        ptr::write_volatile(words.add(28), 0);
        ptr::write_volatile(words.add(29), 0);
    }

    if !transact() { return None; }
    let words = unsafe { ptr::addr_of!((*buffer).words).cast::<u32>() };
    let read = |index: usize| unsafe { ptr::read_volatile(words.add(index)) };
    let actual_width = read(5);
    let actual_height = read(6);
    let virtual_width = read(10);
    let virtual_height = read(11);
    let allocation_bus_address = read(23);
    let size = read(24);
    let pitch = read(28);
    if read(4) & 0x8000_0000 == 0 || read(9) & 0x8000_0000 == 0 || read(14) & 0x8000_0000 == 0 || read(18) & 0x8000_0000 == 0 || read(22) & 0x8000_0000 == 0 || read(27) & 0x8000_0000 == 0 || actual_width == 0 || actual_height == 0 || virtual_width < actual_width || virtual_height < actual_height || read(15) != 32 || read(19) != 0 || allocation_bus_address == 0 || allocation_bus_address & 0xF != 0 || size == 0 || pitch < actual_width.saturating_mul(4) {
        return None;
    }

    let physical_address = (allocation_bus_address & 0x3FFF_FFFF) as usize;
    if physical_address == 0 || physical_address as u64 + size as u64 > crate::platform::RAM_END { return None; }
    unsafe {
        ptr::write_volatile(ptr::addr_of_mut!(FB_ALLOC_BASE), physical_address as u64);
        ptr::write_volatile(ptr::addr_of_mut!(FB_ALLOC_SIZE), size as u64);
    }
    Some((physical_address, actual_width, actual_height, pitch, size))
}
