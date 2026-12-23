/*
 * Filename: fdt.rs
 * Purpose: Parses the Flattened Device Tree and discovers physical RAM regions and reservations.
 */

use fdt::Fdt;

pub struct FdtMemoryInfo {
    pub reservations: super::reservations::ReservationSet,
    pub total_size: u64,
}

pub fn discover_cpus(fdt_address: usize) -> Option<usize> {
    use crate::arch::aarch64::cpu;

    crate::uart_puts("[CPU] Discovering processor topology...\n");

    let header = fdt_address as *const u32;
    let total_size = unsafe { core::ptr::read_volatile(header.add(1)) }.to_be() as usize;

    if total_size < 40 {
        crate::uart_puts("[CPU] ERROR: Invalid device tree size\n");
        return None;
    }

    let data = unsafe { core::slice::from_raw_parts(fdt_address as *const u8, total_size) };

    let tree = match Fdt::new(data) {
        Ok(tree) => tree,
        Err(_) => {
            crate::uart_puts("[CPU] ERROR: FDT parser rejected the device tree\n");
            return None;
        }
    };

    cpu::reset_topology();

    for entry in tree.cpus() {
        let hardware_id = entry.ids().first() as u64;

        let enabled = match entry
            .property("status")
            .and_then(|property| property.as_str())
        {
            None | Some("okay") | Some("ok") => true,
            Some("disabled") => false,
            Some(_) => {
                crate::uart_puts("[CPU] ERROR: Unrecognized CPU status property\n");
                return None;
            }
        };

        if !cpu::register_cpu(hardware_id, enabled) {
            crate::uart_puts("[CPU] ERROR: Invalid, duplicate or excessive CPU topology\n");
            return None;
        }
    }

    let boot_mpidr = cpu::read_mpidr();
    let boot_logical_id = match cpu::finalize_topology(boot_mpidr) {
        Some(id) => id,
        None => {
            crate::uart_puts("[CPU] ERROR: Boot CPU could not be resolved in FDT topology\n");
            return None;
        }
    };

    crate::uart_puts("[CPU] Current MPIDR: ");
    crate::uart_put_hex(cpu::affinity_id(boot_mpidr));
    crate::uart_puts("\n[CPU] Current logical CPU: ");
    crate::uart_put_hex(boot_logical_id as u64);
    crate::uart_puts("\n");

    for logical_id in 0..cpu::cpu_count() {
        let entry = match cpu::get_cpu(logical_id) {
            Some(entry) => entry,
            None => {
                crate::uart_puts("[CPU] ERROR: Failed to read CPU descriptor\n");
                return None;
            }
        };

        crate::uart_puts("[CPU] Hardware CPU ");
        crate::uart_put_hex(entry.hardware_id);
        crate::uart_puts(" | Logical CPU ");
        crate::uart_put_hex(entry.logical_id as u64);
        crate::uart_puts(" | Present: YES | Enabled: ");
        crate::uart_puts(if entry.enabled { "YES" } else { "NO" });
        crate::uart_puts(" | Online: ");
        crate::uart_puts(if entry.online { "YES" } else { "NO" });
        crate::uart_puts("\n");
    }

    crate::uart_puts("[CPU] Online processors: ");
    crate::uart_put_hex(cpu::online_count() as u64);
    crate::uart_puts("/");
    crate::uart_put_hex(cpu::cpu_count() as u64);
    crate::uart_puts("\n");

    Some(boot_logical_id)
}

pub fn inspect(fdt_address: usize, memblock: &mut super::memblock::MemBlock) -> Option<u64> {
    crate::uart_puts("[FDT] Initializing Rust FDT parser...\n");

    let header = fdt_address as *const u32;
    let total_size = unsafe { core::ptr::read_volatile(header.add(1)) }.to_be() as usize;

    if total_size < 40 {
        crate::uart_puts("[FDT] ERROR: Invalid device tree size\n");
        return None;
    }

    let data = unsafe { core::slice::from_raw_parts(fdt_address as *const u8, total_size) };

    let tree = match Fdt::new(data) {
        Ok(tree) => tree,
        Err(_) => {
            crate::uart_puts("[FDT] ERROR: Rust FDT parser rejected the blob\n");
            return None;
        }
    };

    let reservations = match discover_reservations(&tree) {
        Some(reservations) => reservations,
        None => return None,
    };

    for region in reservations.regions() {
        if !memblock.reserve(region.base, region.size) {
            crate::uart_puts("[FDT] ERROR: Failed to import reservation into MemBlock\n");
            return None;
        }
    }

    crate::uart_puts("[FDT] Rust parser initialized successfully\n");
    crate::uart_puts("[FDT] Parsed blob size: ");
    crate::uart_put_hex(tree.total_size() as u64);
    crate::uart_puts(" bytes\n");

    crate::uart_puts("[MEMORY] Discovering physical RAM regions...\n");

    let mut region_count = 0usize;
    let mut total_memory = 0u64;

    for region in tree.memory().regions() {
        let base = region.starting_address as usize as u64;
        let size = match region.size {
            Some(size) if size > 0 => size as u64,
            _ => {
                crate::uart_puts("[MEMORY] ERROR: Invalid RAM region size\n");
                return None;
            }
        };

        let end = match base.checked_add(size) {
            Some(end) => end,
            None => {
                crate::uart_puts("[MEMORY] ERROR: RAM region address overflow\n");
                return None;
            }
        };

        if !memblock.add_memory(base, size) {
            crate::uart_puts("[MEMORY] ERROR: Failed to register RAM region\n");
            return None;
        }

        total_memory = match total_memory.checked_add(size) {
            Some(total) => total,
            None => {
                crate::uart_puts("[MEMORY] ERROR: Total RAM size overflow\n");
                return None;
            }
        };

        crate::uart_puts("[MEMORY] RAM region ");
        crate::uart_put_hex(region_count as u64);
        crate::uart_puts("\n         Base: ");
        crate::uart_put_hex(base);
        crate::uart_puts("\n         End: ");
        crate::uart_put_hex(end);
        crate::uart_puts("\n         Size: ");
        crate::uart_put_hex(size);
        crate::uart_puts(" bytes\n");

        region_count += 1;
    }

    if region_count == 0 {
        crate::uart_puts("[MEMORY] ERROR: No usable RAM regions discovered\n");
        return None;
    }

    crate::uart_puts("[MEMORY] RAM regions discovered: ");
    crate::uart_put_hex(region_count as u64);
    crate::uart_puts("\n[MEMORY] Total physical RAM: ");
    crate::uart_put_hex(total_memory);
    crate::uart_puts(" bytes\n");

    Some(total_size as u64)
}

pub fn discover_reservations(tree: &Fdt<'_>) -> Option<super::reservations::ReservationSet> {
    use super::reservations::ReservationSet;

    crate::uart_puts("[MEMORY] Discovering FDT reservations...\n");

    let mut reservations = ReservationSet::new();

    for reservation in tree.memory_reservations() {
        let base = reservation.address() as usize as u64;
        let size = reservation.size() as u64;

        if !reservations.add(base, size) {
            crate::uart_puts("[MEMORY] ERROR: Invalid or excessive FDT reservation\n");
            return None;
        }

        crate::uart_puts("[MEMORY] FDT reserved region | Base: ");
        crate::uart_put_hex(base);
        crate::uart_puts(" | Size: ");
        crate::uart_put_hex(size);
        crate::uart_puts("\n");
    }

    if let Some(node) = tree.find_node("/reserved-memory") {
        crate::uart_puts("[MEMORY] Inspecting /reserved-memory...\n");

        for child in node.children() {
            match child.reg() {
                Some(regions) => {
                    for region in regions {
                        let base = region.starting_address as usize as u64;
                        let size = match region.size {
                            Some(size) if size > 0 => size as u64,
                            _ => {
                                crate::uart_puts("[MEMORY] ERROR: Invalid reserved region size\n");
                                return None;
                            }
                        };

                        if !reservations.add(base, size) {
                            crate::uart_puts(
                                "[MEMORY] ERROR: Invalid or excessive reserved region\n",
                            );
                            return None;
                        }

                        crate::uart_puts("[MEMORY] Reserved node: ");
                        crate::uart_puts(child.name);
                        crate::uart_puts(" | Base: ");
                        crate::uart_put_hex(base);
                        crate::uart_puts(" | Size: ");
                        crate::uart_put_hex(size);
                        crate::uart_puts("\n");
                    }
                }
                None => {
                    crate::uart_puts("[MEMORY] Reserved node has no static reg range: ");
                    crate::uart_puts(child.name);
                    crate::uart_puts("\n");
                }
            }
        }
    }

    crate::uart_puts("[MEMORY] Total FDT reservations: ");
    crate::uart_put_hex(reservations.len() as u64);
    crate::uart_puts("\n");

    Some(reservations)
}
