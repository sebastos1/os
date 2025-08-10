mod heap_allocator;

use heap_allocator::{HeapAllocator, LockedHeap};
use multiboot2::{BootInformation, BootInformationHeader};
use spin::Mutex;

#[global_allocator]
pub static HEAP_ALLOCATOR: LockedHeap = LockedHeap(Mutex::new(HeapAllocator::new()));

pub fn init(multiboot_addr: usize) {
    let boot_info =
        unsafe { BootInformation::load(multiboot_addr as *const BootInformationHeader).unwrap() };
    let kernel_end = boot_info.end_address();

    let kernel_end_page = crate::util::align_up(kernel_end, 2 * 1024 * 1024); // ends at 4mib
    let heap_start = kernel_end_page + 2 * 1024 * 1024; // 2mib guard page
    let heap_size = 4 * 1024 * 1024; // 4mib for now

    HEAP_ALLOCATOR.lock().init(heap_start, heap_size);
}
