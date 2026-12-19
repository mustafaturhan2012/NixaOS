pub mod fdt;
pub mod input;
pub mod pci;
pub mod virtio;

pub fn init(dtb_addr: u64, screen_w: i32, screen_h: i32) {
    let ecam_base = fdt::find_pcie_ecam(dtb_addr);
    crate::kprintln!("[PCI] ECAM base={:#x}", ecam_base);
    input::init(ecam_base, screen_w, screen_h);
}
