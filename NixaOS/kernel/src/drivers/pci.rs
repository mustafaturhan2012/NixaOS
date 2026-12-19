use core::ptr;

#[derive(Clone, Copy)]
pub struct PciDevice {
    pub ecam_base: u64,
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
    pub vendor_id: u16,
    pub device_id: u16,
}

impl PciDevice {
    #[inline]
    fn cfg_addr(&self, offset: u16) -> u64 {
        self.ecam_base
            + ((self.bus as u64) << 20)
            + ((self.dev as u64) << 15)
            + ((self.func as u64) << 12)
            + (offset as u64)
    }

    #[inline]
    pub fn read_u8(&self, offset: u16) -> u8 {
        unsafe { ptr::read_volatile(self.cfg_addr(offset) as *const u8) }
    }

    #[inline]
    pub fn read_u16(&self, offset: u16) -> u16 {
        unsafe { ptr::read_volatile(self.cfg_addr(offset) as *const u16) }
    }

    #[inline]
    pub fn read_u32(&self, offset: u16) -> u32 {
        unsafe { ptr::read_volatile(self.cfg_addr(offset) as *const u32) }
    }

    #[inline]
    pub fn write_u16(&self, offset: u16, val: u16) {
        unsafe { ptr::write_volatile(self.cfg_addr(offset) as *mut u16, val) }
    }

    /// Enable Memory Space (bit 1) + Bus Master (bit 2).
    pub fn enable_mmio_and_busmaster(&self) {
        let cmd = self.read_u16(0x04);
        self.write_u16(0x04, cmd | 0x06);
    }

    /// Read full 64-bit or 32-bit BAR address by index (0..6).
    pub fn read_bar(&self, idx: u8) -> u64 {
        if idx >= 6 {
            return 0;
        }
        let off = 0x10 + (idx as u16) * 4;
        let lo = self.read_u32(off);
        if (lo & 1) != 0 {
            // I/O BAR (unused for MMIO)
            return 0;
        }
        let bar_type = (lo >> 1) & 0x3;
        if bar_type == 2 && idx < 5 {
            let hi = self.read_u32(off + 4) as u64;
            (hi << 32) | ((lo & !0xFu32) as u64)
        } else {
            (lo & !0xFu32) as u64
        }
    }

    /// Read PCI Capabilities pointer (offset 0x34) if status bit 4 is set.
    pub fn caps_ptr(&self) -> Option<u8> {
        let status = self.read_u16(0x06);
        if (status & (1 << 4)) == 0 {
            return None;
        }
        let ptr = self.read_u8(0x34) & !0x3;
        if ptr >= 0x40 { Some(ptr) } else { None }
    }
}

/// Scan PCI bus 0 for VirtIO devices (vendor 0x1AF4).
pub fn scan_virtio(ecam_base: u64, out: &mut [PciDevice]) -> usize {
    let mut count = 0usize;
    for dev in 0..32u8 {
        for func in 0..8u8 {
            let addr = ecam_base + ((dev as u64) << 15) + ((func as u64) << 12);
            let vendor = unsafe { ptr::read_volatile(addr as *const u16) };
            if vendor == 0xFFFF || vendor == 0 {
                if func == 0 {
                    break;
                }
                continue;
            }
            let device = unsafe { ptr::read_volatile((addr + 2) as *const u16) };
            if vendor == 0x1AF4 && count < out.len() {
                out[count] = PciDevice {
                    ecam_base,
                    bus: 0,
                    dev,
                    func,
                    vendor_id: vendor,
                    device_id: device,
                };
                count += 1;
            }
            if func == 0 {
                let hdr_type = unsafe { ptr::read_volatile((addr + 0x0E) as *const u8) };
                if (hdr_type & 0x80) == 0 {
                    break;
                }
            }
        }
    }
    count
}
