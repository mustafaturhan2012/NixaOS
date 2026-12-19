#[repr(C)]
#[derive(Clone, Copy)]
pub struct BootInfo {
    pub magic: u64,
    pub fb_addr: u64,
    pub fb_size: u64,
    pub fb_width: u32,
    pub fb_height: u32,
    pub fb_stride: u32,
    pub fb_is_bgr: u32,
    pub heap_base: u64,
    pub heap_size: u64,
    pub total_ram: u64,
    pub dtb_addr: u64,
    pub kernel_base: u64,
    pub kernel_size: u64,
}

pub const BOOT_INFO_MAGIC: u64 = 0x4E49_5841_4F53_3031; // "NIXAOS01"
