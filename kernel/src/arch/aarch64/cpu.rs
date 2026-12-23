/*
 * Filename: cpu.rs
 * Purpose: Identifies AArch64 processors and maintains the kernel's logical CPU topology.
 */

use core::cell::UnsafeCell;

pub const MAX_CPUS: usize = 8;
const MPIDR_AFFINITY_MASK: u64 = 0x0000_00FF_00FF_FFFF;

#[derive(Clone, Copy)]
pub struct CpuInfo {
    pub hardware_id: u64,
    pub logical_id: usize,
    pub present: bool,
    pub enabled: bool,
    pub online: bool,
}

impl CpuInfo {
    const EMPTY: Self = Self {
        hardware_id: 0,
        logical_id: 0,
        present: false,
        enabled: false,
        online: false,
    };
}

struct CpuTopology {
    cpus: [CpuInfo; MAX_CPUS],
    count: usize,
    initialized: bool,
}

impl CpuTopology {
    const fn new() -> Self {
        Self {
            cpus: [CpuInfo::EMPTY; MAX_CPUS],
            count: 0,
            initialized: false,
        }
    }
}

struct CpuTopologyCell(UnsafeCell<CpuTopology>);
unsafe impl Sync for CpuTopologyCell {}

static TOPOLOGY: CpuTopologyCell = CpuTopologyCell(UnsafeCell::new(CpuTopology::new()));

fn with_topology<R>(operation: impl FnOnce(&mut CpuTopology) -> R) -> R {
    unsafe { operation(&mut *TOPOLOGY.0.get()) }
}

pub fn read_mpidr() -> u64 {
    let mpidr: u64;
    unsafe {
        core::arch::asm!("mrs {}, MPIDR_EL1", out(reg) mpidr, options(nostack, preserves_flags));
    }
    mpidr
}

pub const fn affinity_id(mpidr: u64) -> u64 {
    mpidr & MPIDR_AFFINITY_MASK
}

pub fn reset_topology() {
    with_topology(|topology| {
        topology.cpus = [CpuInfo::EMPTY; MAX_CPUS];
        topology.count = 0;
        topology.initialized = false;
    });
}

pub fn register_cpu(hardware_id: u64, enabled: bool) -> bool {
    with_topology(|topology| {
        if topology.initialized || topology.count >= MAX_CPUS {
            return false;
        }

        let hardware_id = affinity_id(hardware_id);

        if topology.cpus[..topology.count]
            .iter()
            .any(|cpu| cpu.hardware_id == hardware_id)
        {
            return false;
        }

        let logical_id = topology.count;
        topology.cpus[logical_id] = CpuInfo {
            hardware_id,
            logical_id,
            present: true,
            enabled,
            online: false,
        };
        topology.count += 1;
        true
    })
}

pub fn finalize_topology(boot_mpidr: u64) -> Option<usize> {
    with_topology(|topology| {
        if topology.count == 0 || topology.initialized {
            return None;
        }

        let boot_hardware_id = affinity_id(boot_mpidr);
        let boot_cpu = topology.cpus[..topology.count]
            .iter_mut()
            .find(|cpu| cpu.hardware_id == boot_hardware_id)?;

        if !boot_cpu.enabled {
            return None;
        }

        boot_cpu.online = true;
        let logical_id = boot_cpu.logical_id;
        topology.initialized = true;
        Some(logical_id)
    })
}

pub fn current_cpu_id() -> Option<usize> {
    let hardware_id = affinity_id(read_mpidr());
    with_topology(|topology| {
        if !topology.initialized {
            return None;
        }

        topology.cpus[..topology.count]
            .iter()
            .find(|cpu| cpu.present && cpu.hardware_id == hardware_id)
            .map(|cpu| cpu.logical_id)
    })
}

pub fn cpu_count() -> usize {
    with_topology(|topology| topology.count)
}

pub fn online_count() -> usize {
    with_topology(|topology| {
        topology.cpus[..topology.count]
            .iter()
            .filter(|cpu| cpu.online)
            .count()
    })
}

pub fn get_cpu(logical_id: usize) -> Option<CpuInfo> {
    with_topology(|topology| {
        if !topology.initialized || logical_id >= topology.count {
            return None;
        }

        let cpu = topology.cpus[logical_id];
        if cpu.present { Some(cpu) } else { None }
    })
}

pub fn is_initialized() -> bool {
    with_topology(|topology| topology.initialized)
}
