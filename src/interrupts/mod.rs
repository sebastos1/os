use core::arch::asm;
use core::sync::atomic::AtomicU32;

mod gdt;
mod handlers;
mod idt;
mod keyboard;
mod pic;
pub mod stack_frame;

static SYSTEM_TICKS: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(transparent)]
struct Address(pub u64);

#[derive(Debug, Clone, Copy)]
#[repr(C, packed(2))]
struct TablePointer {
    limit: u16,
    base: Address,
}

pub fn init() {
    gdt::init();
    pic::init();
    idt::init();

    // enable interrupts
    unsafe {
        asm!("sti", options(preserves_flags, nostack));
    }
}
