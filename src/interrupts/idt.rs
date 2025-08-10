use super::gdt::{SegmentSelector, DOUBLE_FAULT_IST_INDEX, GDT};
use super::handlers;
use super::pic::PIC_OFFSET;
use super::{Address, TablePointer};
use core::arch::asm;
use core::ops::{Index, IndexMut};
use lazy_static::lazy_static;

#[derive(Debug, Clone, Copy)]
#[repr(u8)]
pub enum InterruptIndex {
    DivideError,
    Breakpoint = 3,
    Overflow = 4,
    InvalidOpcode = 6,
    DoubleFault = 8,
    GeneralProtectionFault = 13,
    PageFault = 14,
    Timer = PIC_OFFSET,
    Keyboard,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
struct IdtEntry {
    fn_pointer_low: u16,
    cs: SegmentSelector, // u16
    ist: u8,
    flags: u8,
    fn_pointer_middle: u16,
    fn_pointer_high: u32,
    reserved: u32,
}

impl IdtEntry {
    fn new() -> Self {
        IdtEntry {
            flags: 0b1110, // interrupt gate
            ..unsafe { core::mem::zeroed() }
        }
    }

    fn set_handler_addr(&mut self, handler_addr: u64) -> &mut Self {
        self.fn_pointer_low = handler_addr as u16;
        self.fn_pointer_middle = (handler_addr >> 16) as u16;
        self.fn_pointer_high = (handler_addr >> 32) as u32;
        self.cs = GDT.selectors.code;
        self.flags |= 0b10000000;
        self
    }

    fn with_ist_index(&mut self, index: usize) {
        self.ist = index as u8;
    }
}

macro_rules! set_handler {
    ($entry:expr, $handler:expr) => {
        $entry.set_handler_addr($handler as u64)
    };
}

#[derive(Clone, Debug)]
#[repr(C, align(16))]
struct Idt([IdtEntry; 256]);

impl Idt {
    fn new() -> Self {
        Idt([IdtEntry::new(); 256])
    }

    fn load(&self) {
        let pointer = TablePointer {
            base: Address(self.0.as_ptr() as u64),
            limit: (core::mem::size_of::<Self>() - 1) as u16,
        };
        unsafe {
            asm!(
                "lidt [{}]",
                in(reg) &pointer,
                options(readonly, nostack, preserves_flags)
            );
        }
    }
}

impl Index<InterruptIndex> for Idt {
    type Output = IdtEntry;
    fn index(&self, index: InterruptIndex) -> &Self::Output {
        &self.0[index as usize]
    }
}

impl IndexMut<InterruptIndex> for Idt {
    fn index_mut(&mut self, index: InterruptIndex) -> &mut Self::Output {
        &mut self.0[index as usize]
    }
}

pub fn init() {
    lazy_static! {
        static ref IDT: Idt = {
            let mut idt = Idt::new();
            set_handler!(idt[InterruptIndex::Timer], handlers::timer_interrupt);
            set_handler!(idt[InterruptIndex::DoubleFault], handlers::double_fault)
                .with_ist_index(DOUBLE_FAULT_IST_INDEX);
            set_handler!(idt[InterruptIndex::Keyboard], handlers::keyboard_interrupt);
            set_handler!(idt[InterruptIndex::DivideError], handlers::divide_error);
            set_handler!(
                idt[InterruptIndex::GeneralProtectionFault],
                handlers::general_protection_fault
            );
            set_handler!(idt[InterruptIndex::PageFault], handlers::page_fault);
            set_handler!(idt[InterruptIndex::InvalidOpcode], handlers::invalid_opcode);
            set_handler!(idt[InterruptIndex::Breakpoint], handlers::breakpoint);
            set_handler!(idt[InterruptIndex::Overflow], handlers::overflow);
            idt
        };
    }

    IDT.load();
}
