#![no_std]
#![feature(abi_x86_interrupt)]

extern crate alloc;
extern crate rlibc;

#[macro_use]
mod vga;
mod interrupts;
mod memory;
mod util;

#[no_mangle]
pub extern "C" fn rust_main(multiboot_addr: usize) {
    vga::clear_screen();
    util::init();
    memory::init(multiboot_addr);
    interrupts::init();

    println!("Loop reached");

    util::hlt_loop()
}

use core::panic::PanicInfo;
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("\nPANIC: {}", info);
    util::hlt_loop()
}
