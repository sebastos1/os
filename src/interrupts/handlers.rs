use super::idt::InterruptIndex;
use super::keyboard::No105Key;
use super::pic::PICS;
use super::stack_frame::*;
use super::SYSTEM_TICKS;
use core::sync::atomic::Ordering;
use lazy_static::lazy_static;
use pc_keyboard::{DecodedKey, HandleControl, Keyboard, ScancodeSet1};
use spin::Mutex;

pub extern "x86-interrupt" fn divide_error(stack_frame: InterruptStackFrame) {
    println!("\nEXCEPTION: DIVIDE BY ZERO");
    println!("Instruction: 0x{:x}", stack_frame.instruction_pointer);
    println!("Stack Frame: {:#?}", stack_frame);
    crate::util::hlt_loop();
}

pub extern "x86-interrupt" fn double_fault(stack_frame: InterruptStackFrame, error_code: u64) {
    println!("\nEXCEPTION: DOUBLE FAULT");
    println!("Error Code: 0x{:x}", error_code);
    println!("Stack Frame: {:#?}", stack_frame);
    crate::util::hlt_loop();
}

pub extern "x86-interrupt" fn general_protection_fault(
    stack_frame: InterruptStackFrame,
    error_code: GeneralProtectionFaultErrorCode,
) {
    println!("\nEXCEPTION: GENERAL PROTECTION FAULT");
    println!("Error Code: 0x{:x}", error_code.0);
    println!(
        "External: {}, Table: {}, Index: {}",
        error_code.external(),
        error_code.table(),
        error_code.index()
    );
    println!("Stack Frame: {:#?}", stack_frame);
    crate::util::hlt_loop();
}

pub extern "x86-interrupt" fn page_fault(
    stack_frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    println!("\nEXCEPTION: PAGE FAULT");
    println!("Accessed Address: 0x{:x}", Cr2::read());
    println!("Cause: {}", error_code);
    println!("Stack Frame: {:#?}", stack_frame);
    crate::util::hlt_loop();
}

pub extern "x86-interrupt" fn invalid_opcode(stack_frame: InterruptStackFrame) {
    println!("\nEXCEPTION: INVALID OPCODE");
    println!(
        "Invalid instruction at: 0x{:x}",
        stack_frame.instruction_pointer
    );
    println!("Stack Frame: {:#?}", stack_frame);
    crate::util::hlt_loop();
}

pub extern "x86-interrupt" fn breakpoint(stack_frame: InterruptStackFrame) {
    println!("\nBREAKPOINT at 0x{:x}", stack_frame.instruction_pointer);
    // continue after breakpoints
}

pub extern "x86-interrupt" fn overflow(stack_frame: InterruptStackFrame) {
    println!("\nEXCEPTION: OVERFLOW");
    println!("Stack Frame: {:#?}", stack_frame);
    crate::util::hlt_loop();
}

pub extern "x86-interrupt" fn timer_interrupt(mut _stack_frame: InterruptStackFrame) {
    // print!(".");
    SYSTEM_TICKS.fetch_add(1, Ordering::SeqCst);

    // context switching
    // if SYSTEM_TICKS.load(Ordering::SeqCst) % 5 == 0 {
    //     crate::process::preemptive_switch(&mut stack_frame);
    // }

    PICS.lock().send_eoi(InterruptIndex::Timer);
}

pub extern "x86-interrupt" fn keyboard_interrupt() {
    lazy_static! {
        static ref KEYBOARD: Mutex<Keyboard<No105Key, ScancodeSet1>> = Mutex::new(Keyboard::new(
            ScancodeSet1::new(),
            No105Key,
            HandleControl::Ignore
        ));
    }

    let mut keyboard = KEYBOARD.lock();
    let scancode: u8 = crate::util::inb(0x60);

    if let Ok(Some(key_event)) = keyboard.add_byte(scancode) {
        if let Some(DecodedKey::Unicode(character)) = keyboard.process_keyevent(key_event) {
            match character {
                '\n' => println!(),
                _ if (0x20..=0x7e).contains(&(character as u32)) => print!("{}", character),
                _ => {}
            }
        }
    }

    PICS.lock().send_eoi(InterruptIndex::Keyboard);
}
