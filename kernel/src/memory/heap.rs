/*
 * Filename: heap.rs
 * Purpose: Provides Amborvyn's global kernel heap backed by the physical buddy allocator.
 */

use core::alloc::{GlobalAlloc, Layout};
use core::ptr::NonNull;
use linked_list_allocator::Heap;
use spin::Mutex;

const HEAP_ORDER: u8 = 10;
const HEAP_SIZE: usize = (crate::memory::buddy::PAGE_SIZE as usize) << HEAP_ORDER;

pub struct KernelHeap {
    heap: Mutex<Heap>,
}

impl KernelHeap {
    pub const fn new() -> Self {
        Self {
            heap: Mutex::new(Heap::empty()),
        }
    }

    pub fn initialize(&self) -> bool {
        let mut heap = self.heap.lock();

        if !heap.bottom().is_null() {
            crate::uart_puts("[HEAP] ERROR: Heap already initialized\n");
            return false;
        }

        let physical_address = match unsafe { crate::memory::buddy::allocate_pages(HEAP_ORDER) } {
            Some(address) => address,
            None => {
                crate::uart_puts("[HEAP] ERROR: Buddy allocation failed\n");
                return false;
            }
        };

        let heap_address = physical_address as usize as *mut u8;

        if (physical_address as usize) % HEAP_SIZE != 0 {
            crate::uart_puts("[HEAP] ERROR: Backing region is incorrectly aligned\n");
            unsafe {
                crate::memory::buddy::free_pages_order(physical_address, HEAP_ORDER);
            }
            return false;
        }

        unsafe {
            heap.init(heap_address, HEAP_SIZE);
        }

        crate::uart_puts("[HEAP] Global heap initialized\n");
        crate::uart_puts("[HEAP] Backing address: ");
        crate::uart_put_hex(physical_address);
        crate::uart_puts("\n[HEAP] Backing size: ");
        crate::uart_put_hex(HEAP_SIZE as u64);
        crate::uart_puts(" bytes\n");

        true
    }
}

unsafe impl GlobalAlloc for KernelHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut heap = self.heap.lock();

        if heap.bottom().is_null() {
            return core::ptr::null_mut();
        }

        match heap.allocate_first_fit(layout) {
            Ok(address) => address.as_ptr(),
            Err(_) => core::ptr::null_mut(),
        }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        if pointer.is_null() {
            return;
        }

        let mut heap = self.heap.lock();

        if heap.bottom().is_null() {
            return;
        }

        let pointer = match NonNull::new(pointer) {
            Some(pointer) => pointer,
            None => return,
        };

        unsafe {
            heap.deallocate(pointer, layout);
        }
    }
}

#[global_allocator]
pub static GLOBAL_HEAP: KernelHeap = KernelHeap::new();

pub fn initialize() -> bool {
    GLOBAL_HEAP.initialize()
}

/// Exercises the global allocator using Box and Vec.
pub fn self_test() -> bool {
    use alloc::boxed::Box;
    use alloc::vec::Vec;

    crate::uart_puts("[HEAP] Running allocation self-test...\n");

    let value = Box::new(0xA8B0_7F1C_D35E_6249u64);

    if *value != 0xA8B0_7F1C_D35E_6249 {
        crate::uart_puts("[HEAP] ERROR: Box verification failed\n");
        return false;
    }

    crate::uart_puts("[HEAP] Box allocation verified\n");

    let mut values = Vec::new();

    if values.try_reserve_exact(128).is_err() {
        crate::uart_puts("[HEAP] ERROR: Vec allocation failed\n");
        return false;
    }

    for index in 0..128u64 {
        values.push(index * index);
    }

    for index in 0..128usize {
        if values[index] != (index as u64) * (index as u64) {
            crate::uart_puts("[HEAP] ERROR: Vec data verification failed\n");
            return false;
        }
    }

    crate::uart_puts("[HEAP] Vec allocation and data verification passed\n");

    drop(values);
    drop(value);

    crate::uart_puts("[HEAP] Deallocation completed\n");
    crate::uart_puts("[HEAP] Self-test passed\n");

    true
}
