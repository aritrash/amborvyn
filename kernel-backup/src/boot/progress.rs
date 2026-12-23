/*
 * Filename: progress.rs
 * Purpose: Tracks weighted kernel boot stages and calculates boot progress.
 */

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BootStage {
    KernelEntry = 0,
    ExceptionSubsystem = 1,
    UartInitialization = 2,
    DeviceDiscovery = 3,
    VirtioTransport = 4,
    ControlQueue = 5,
    DisplayDiscovery = 6,
    FramebufferInitialization = 7,
    GraphicsInitialization = 8,
    BitmapFontInitialization = 9,
    BootSequenceComplete = 10,
}

impl BootStage {
    pub const COUNT: usize = 11;

    pub const fn weight(self) -> u8 {
        match self {
            Self::KernelEntry => 5,
            Self::ExceptionSubsystem => 10,
            Self::UartInitialization => 5,
            Self::DeviceDiscovery => 10,
            Self::VirtioTransport => 15,
            Self::ControlQueue => 10,
            Self::DisplayDiscovery => 5,
            Self::FramebufferInitialization => 10,
            Self::GraphicsInitialization => 10,
            Self::BitmapFontInitialization => 10,
            Self::BootSequenceComplete => 10,
        }
    }

    const fn mask(self) -> u32 {
        1u32 << (self as u8)
    }
}

pub struct BootProgress {
    completed: u32,
    completed_weight: u16,
}

impl BootProgress {
    pub const fn new() -> Self {
        Self {
            completed: 0,
            completed_weight: 0,
        }
    }

    pub fn complete(&mut self, stage: BootStage) -> u8 {
        let mask = stage.mask();

        if self.completed & mask == 0 {
            self.completed |= mask;
            self.completed_weight += stage.weight() as u16;
        }

        self.percent()
    }

    pub const fn percent(&self) -> u8 {
        ((self.completed_weight * 100) / 100) as u8
    }

    pub const fn is_complete(&self) -> bool {
        self.completed_weight == 100
    }

    pub const fn completed_weight(&self) -> u16 {
        self.completed_weight
    }

    pub const fn is_stage_complete(&self, stage: BootStage) -> bool {
        self.completed & stage.mask() != 0
    }
}

impl Default for BootProgress {
    fn default() -> Self {
        Self::new()
    }
}
