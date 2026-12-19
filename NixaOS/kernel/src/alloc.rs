use core::alloc::{GlobalAlloc, Layout};
use core::ptr;

#[repr(C)]
struct FreeNode {
    size: usize,
    next: *mut FreeNode,
}

/// Simple freestanding free-list + bump allocator with coalescing.
pub struct KernelAllocator {
    heap_start: usize,
    heap_end: usize,
    bump: usize,
    free_head: *mut FreeNode,
    used_bytes: usize,
    alloc_count: usize,
}

unsafe impl Send for KernelAllocator {}
unsafe impl Sync for KernelAllocator {}

static mut ALLOC: KernelAllocator = KernelAllocator {
    heap_start: 0,
    heap_end: 0,
    bump: 0,
    free_head: ptr::null_mut(),
    used_bytes: 0,
    alloc_count: 0,
};

#[global_allocator]
static GLOBAL_ALLOC: GlobalAllocWrapper = GlobalAllocWrapper;

struct GlobalAllocWrapper;

pub fn init(heap_base: usize, heap_size: usize) {
    unsafe {
        let aligned_start = (heap_base + 15) & !15;
        let aligned_end = (heap_base + heap_size) & !15;
        ALLOC.heap_start = aligned_start;
        ALLOC.heap_end = aligned_end;
        ALLOC.bump = aligned_start;
        ALLOC.free_head = ptr::null_mut();
        ALLOC.used_bytes = 0;
        ALLOC.alloc_count = 0;
    }
}

pub fn stats() -> (usize, usize, usize) {
    unsafe {
        let total = ALLOC.heap_end.saturating_sub(ALLOC.heap_start);
        (ALLOC.used_bytes, total, ALLOC.alloc_count)
    }
}

/// Allocate zeroed, page-aligned DMA memory for VirtIO rings/buffers.
pub fn alloc_dma_pages(pages: usize) -> *mut u8 {
    let size = pages * 4096;
    let layout = match Layout::from_size_align(size, 4096) {
        Ok(l) => l,
        Err(_) => return ptr::null_mut(),
    };
    unsafe {
        let p = GLOBAL_ALLOC.alloc_zeroed(layout);
        p
    }
}

#[inline]
fn align_up(val: usize, align: usize) -> usize {
    (val + align - 1) & !(align - 1)
}

unsafe impl GlobalAlloc for GlobalAllocWrapper {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let min_size = core::mem::size_of::<FreeNode>();
        let align = layout.align().max(16);
        let size = align_up(layout.size().max(min_size), 16);

        // Try free-list first (best for repeated String/Vec churn)
        let mut prev: *mut *mut FreeNode = &mut ALLOC.free_head;
        let mut cur = ALLOC.free_head;
        while !cur.is_null() {
            let addr = cur as usize;
            let node_size = (*cur).size;
            let aligned = align_up(addr, align);
            let pad = aligned - addr;
            if node_size >= size + pad {
                let next = (*cur).next;
                // Unlink node
                *prev = next;
                // Return trailing tail if large enough
                let used = size + pad;
                let rem = node_size - used;
                if rem >= min_size + 16 {
                    let tail = (addr + used) as *mut FreeNode;
                    (*tail).size = rem;
                    (*tail).next = ALLOC.free_head;
                    ALLOC.free_head = tail;
                    ALLOC.used_bytes += used;
                } else {
                    ALLOC.used_bytes += node_size;
                }
                ALLOC.alloc_count += 1;
                return aligned as *mut u8;
            }
            prev = &mut (*cur).next;
            cur = (*cur).next;
        }

        // Fallback to bump pointer
        let aligned = align_up(ALLOC.bump, align);
        let end = match aligned.checked_add(size) {
            Some(e) => e,
            None => return ptr::null_mut(),
        };
        if end > ALLOC.heap_end {
            return ptr::null_mut();
        }
        ALLOC.bump = end;
        ALLOC.used_bytes += size;
        ALLOC.alloc_count += 1;
        aligned as *mut u8
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr.is_null() {
            return;
        }
        let min_size = core::mem::size_of::<FreeNode>();
        let size = align_up(layout.size().max(min_size), 16);
        let node = ptr as *mut FreeNode;
        (*node).size = size;
        (*node).next = ALLOC.free_head;
        ALLOC.free_head = node;
        ALLOC.used_bytes = ALLOC.used_bytes.saturating_sub(size);
    }
}
