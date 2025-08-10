use core::fmt;

#[derive(Clone, Copy)]
#[repr(C)]
pub struct InterruptStackFrame {
    pub instruction_pointer: u64,
    pub code_segment: u64,
    pub cpu_flags: u64,
    pub stack_pointer: u64,
    pub stack_segment: u64,
}

impl fmt::Debug for InterruptStackFrame {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("InterruptStackFrame")
            .field(
                "instruction_pointer",
                &format_args!("0x{:016x}", self.instruction_pointer),
            )
            .field("code_segment", &format_args!("0x{:04x}", self.code_segment))
            .field("cpu_flags", &format_args!("0x{:016x}", self.cpu_flags))
            .field(
                "stack_pointer",
                &format_args!("0x{:016x}", self.stack_pointer),
            )
            .field(
                "stack_segment",
                &format_args!("0x{:04x}", self.stack_segment),
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct PageFaultErrorCode(u64);

impl PageFaultErrorCode {
    pub fn present(&self) -> bool {
        self.0 & 1 != 0
    }
    pub fn write(&self) -> bool {
        self.0 & 2 != 0
    }
    pub fn user(&self) -> bool {
        self.0 & 4 != 0
    }
    pub fn reserved_write(&self) -> bool {
        self.0 & 8 != 0
    }
    pub fn instruction_fetch(&self) -> bool {
        self.0 & 16 != 0
    }
}

impl fmt::Display for PageFaultErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut causes = alloc::vec::Vec::new();
        if !self.present() {
            causes.push("page not present");
        }
        if self.write() {
            causes.push("write access");
        } else {
            causes.push("read access");
        }
        if self.user() {
            causes.push("user mode");
        } else {
            causes.push("kernel mode");
        }
        if self.reserved_write() {
            causes.push("reserved bit set");
        }
        if self.instruction_fetch() {
            causes.push("instruction fetch");
        }

        write!(f, "{}", causes.join(", "))
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
pub struct GeneralProtectionFaultErrorCode(pub u64);

impl GeneralProtectionFaultErrorCode {
    pub fn external(&self) -> bool {
        self.0 & 1 != 0
    }
    pub fn table(&self) -> u8 {
        ((self.0 >> 1) & 3) as u8
    }
    pub fn index(&self) -> u16 {
        (self.0 >> 3) as u16
    }
}

pub struct Cr2;

impl Cr2 {
    pub fn read() -> u64 {
        let value: u64;
        unsafe {
            core::arch::asm!("mov {}, cr2", out(reg) value, options(nostack, preserves_flags));
        }
        value
    }
}
