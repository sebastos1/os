use core::mem::size_of;
use crate::util::{align_up};
use spin::{Mutex, MutexGuard};
use core::alloc::{Layout, GlobalAlloc};

const CHUNK: usize = 16; // 16 byte chunks
const NODE_SIZE_ALIGNED: usize = align_up(size_of::<Node>(), CHUNK);

// for coalescing
const HEADER_SIZE: usize = 8;
const METADATA_SIZE: usize = HEADER_SIZE * 2;

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
struct BoundaryTag(u64);

impl BoundaryTag {
    fn new(size: usize, is_free: bool) -> Self {
        let mut tag = size as u64;
        if is_free {
            tag |= 1;
        }
        Self(tag)
    }
    
    fn size(&self) -> usize {
        (self.0 & !1) as usize
    }
    
    fn is_free(&self) -> bool {
        (self.0 & 1) != 0
    }
}

#[derive(Debug, Clone, Copy)]
#[repr(transparent)]
struct NodePointer(*mut Node);

impl NodePointer {    
    fn addr(&self) -> usize {
        self.0 as usize
    }

    fn size(&self) -> usize {
        unsafe { (*self.0).size }
    }

    fn set_size(&self, size: usize) -> Self {
        unsafe { (*self.0).size = size }
        Self(self.0)
    }

    fn next(&self) -> Option<NodePointer> {
        unsafe { (*self.0).next }
    }

    fn set_next(&self, next: Option<NodePointer>) -> Self {
        unsafe { (*self.0).next = next }
        Self(self.0)
    }
}

struct Node {
    size: usize,
    next: Option<NodePointer>,
}

pub struct HeapAllocator {
    head: Option<NodePointer>, 
    heap_start: usize,
    heap_end: usize,
}

unsafe impl Send for HeapAllocator {}

impl HeapAllocator {
    pub const fn new() -> Self {
        Self { head: None, heap_start: 0, heap_end: 0, }
    }

    pub fn init(&mut self, heap_start: usize, heap_size: usize) {
        self.heap_start = heap_start + CHUNK - HEADER_SIZE; // user data has to be aligned, so put 8 wide header at alignment - 8
        self.heap_end = align_up(heap_start + heap_size, CHUNK) - 2 * CHUNK + HEADER_SIZE; // end alignment

        let space = self.heap_end - self.heap_start - METADATA_SIZE;

        let header = BoundaryTag::new(space, true);
        unsafe { *(self.heap_start as *mut BoundaryTag) = header; }
        unsafe { *((self.heap_end - HEADER_SIZE) as *mut BoundaryTag) = header; }

        let node_addr = self.heap_start + HEADER_SIZE;
        self.head = Some(NodePointer(node_addr as *mut Node).set_next(None).set_size(space));
    }

    unsafe fn get_prev_block(&self, block_start: usize) -> Option<(usize, usize)> {
        if block_start <= self.heap_start {
            return None;
        }
        
        let prev_footer_addr = block_start - HEADER_SIZE;
        let prev_footer = *(prev_footer_addr as *const BoundaryTag);
        
        if prev_footer.is_free() {
            let prev_size = prev_footer.size();
            let prev_start = block_start - prev_size - METADATA_SIZE;
            Some((prev_start, prev_size))
        } else {
            None
        }
    }
    
    unsafe fn get_next_block(&self, block_start: usize, block_size: usize) -> Option<(usize, usize)> {
        let next_start = block_start + METADATA_SIZE + block_size;
        if next_start + HEADER_SIZE > self.heap_end {
            return None;
        }
        
        let next_header = *(next_start as *const BoundaryTag);
        
        if next_header.is_free() {
            Some((next_start, next_header.size()))
        } else {
            None
        }
    }
    
    unsafe fn remove_from_free_list(&mut self, target_data_addr: usize) {
        let mut current = self.head;
        let mut prev: Option<NodePointer> = None;
        
        while let Some(node) = current {
            if node.addr() == target_data_addr {
                if let Some(prev_node) = prev {
                    prev_node.set_next(node.next());
                } else {
                    self.head = node.next();
                }
                return;
            }
            prev = current;
            current = node.next();
        }
    }
}

pub struct LockedHeap(pub Mutex<HeapAllocator>); // dapper wrapper

impl LockedHeap {
    pub fn lock(&self) -> MutexGuard<HeapAllocator> {
      self.0.lock()
    }
}

unsafe impl GlobalAlloc for LockedHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut root = self.lock();
        let mut current = root.head;

        let layout_size = align_up(layout.size(), CHUNK);

        while let Some(free_node) = current {
            if free_node.size() >= layout_size {
                let data_addr = free_node.addr();
                let allocation_end = data_addr + layout_size;

                if allocation_end > root.heap_end {
                current = free_node.next();
                continue; // try next
            }

                let block_start = data_addr - HEADER_SIZE;
                let block_size = free_node.size();
                root.remove_from_free_list(data_addr);
                
                if block_size >= layout_size + METADATA_SIZE + 32 {
                    let remaining_size = block_size - layout_size - METADATA_SIZE;
                    
                    let alloc_header = BoundaryTag::new(layout_size, false);
                    *(block_start as *mut BoundaryTag) = alloc_header;
                    *((data_addr + layout_size) as *mut BoundaryTag) = alloc_header;
                    
                    let new_block_start = data_addr + layout_size + HEADER_SIZE;
                    let new_data_addr = new_block_start + HEADER_SIZE;
                    let free_header = BoundaryTag::new(remaining_size, true);
                    *(new_block_start as *mut BoundaryTag) = free_header;
                    *((new_data_addr + remaining_size) as *mut BoundaryTag) = free_header;
                    
                    let new_node = NodePointer(new_data_addr as *mut Node).set_size(remaining_size).set_next(root.head);
                    root.head = Some(new_node);
                } else {
                    let alloc_header = BoundaryTag::new(block_size, false);
                    *(block_start as *mut BoundaryTag) = alloc_header;
                    *((data_addr + block_size) as *mut BoundaryTag) = alloc_header;
                }
                
                return data_addr as *mut u8;
            }
            current = free_node.next();
        }
        core::ptr::null_mut()
    }
    
    unsafe fn dealloc(&self, ptr: *mut u8, _layout: Layout) {
        let mut root = self.lock();
        let data_addr = ptr as usize;
        let block_start = data_addr - HEADER_SIZE;
        
        let header = *(block_start as *const BoundaryTag);
        let mut block_size = header.size();
        let mut merge_start = block_start;
        
        if let Some((prev_start, prev_size)) = root.get_prev_block(block_start) {
            root.remove_from_free_list(prev_start + HEADER_SIZE);
            merge_start = prev_start;
            block_size += prev_size + METADATA_SIZE;
        }
        
        if let Some((next_start, next_size)) = root.get_next_block(block_start, header.size()) {
            root.remove_from_free_list(next_start + HEADER_SIZE);
            block_size += next_size + METADATA_SIZE;
        }
        
        let merge_data_addr = merge_start + HEADER_SIZE;
        let free_header = BoundaryTag::new(block_size, true);
        *(merge_start as *mut BoundaryTag) = free_header;
        *((merge_data_addr + block_size) as *mut BoundaryTag) = free_header;
        
        let node = NodePointer(merge_data_addr as *mut Node).set_size(block_size).set_next(root.head);
        root.head = Some(node);
    }
}