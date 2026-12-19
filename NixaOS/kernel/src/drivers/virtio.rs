use core::ptr;
use core::sync::atomic::{fence, Ordering};

use crate::alloc;
use crate::drivers::pci::PciDevice;

const VIRTIO_STATUS_ACK: u8 = 1;
const VIRTIO_STATUS_DRIVER: u8 = 2;
const VIRTIO_STATUS_DRIVER_OK: u8 = 4;
const VIRTIO_STATUS_FEATURES_OK: u8 = 8;

const VIRTIO_PCI_CAP_COMMON_CFG: u8 = 1;
const VIRTIO_PCI_CAP_NOTIFY_CFG: u8 = 2;
const VIRTIO_PCI_CAP_DEVICE_CFG: u8 = 4;

const VRING_DESC_F_WRITE: u16 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VirtqDesc {
    pub addr: u64,
    pub len: u32,
    pub flags: u16,
    pub next: u16,
}

#[repr(C)]
pub struct VirtqAvail {
    pub flags: u16,
    pub idx: u16,
    pub ring: [u16; 64],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct VirtqUsedElem {
    pub id: u32,
    pub len: u32,
}

#[repr(C)]
pub struct VirtqUsed {
    pub flags: u16,
    pub idx: u16,
    pub ring: [VirtqUsedElem; 64],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct VirtioInputEvent {
    pub event_type: u16,
    pub code: u16,
    pub value: i32,
}

/// VirtIO-PCI modern transport handle for a single input device.
pub struct VirtioInputDevice {
    pub common_cfg: u64,
    pub notify_base: u64,
    pub notify_off_mul: u32,
    pub device_cfg: u64,
    pub queue_size: u16,
    pub queue_notify_off: u16,
    pub desc: *mut VirtqDesc,
    pub avail: *mut VirtqAvail,
    pub used: *mut VirtqUsed,
    pub events: *mut VirtioInputEvent,
    pub last_used_idx: u16,
    pub is_tablet: bool,
    pub is_mouse: bool,
    pub is_keyboard: bool,
    pub name: [u8; 32],
    pub name_len: usize,
}

impl VirtioInputDevice {
    pub const fn empty() -> Self {
        Self {
            common_cfg: 0,
            notify_base: 0,
            notify_off_mul: 0,
            device_cfg: 0,
            queue_size: 0,
            queue_notify_off: 0,
            desc: ptr::null_mut(),
            avail: ptr::null_mut(),
            used: ptr::null_mut(),
            events: ptr::null_mut(),
            last_used_idx: 0,
            is_tablet: false,
            is_mouse: false,
            is_keyboard: false,
            name: [0u8; 32],
            name_len: 0,
        }
    }

    pub fn probe(dev: &PciDevice) -> Option<Self> {
        dev.enable_mmio_and_busmaster();

        let mut cap_ptr = dev.caps_ptr()?;
        let mut common_cfg = 0u64;
        let mut notify_base = 0u64;
        let mut notify_off_mul = 0u32;
        let mut device_cfg = 0u64;

        let mut guard = 0;
        while cap_ptr != 0 && guard < 32 {
            guard += 1;
            let cap_id = dev.read_u8(cap_ptr as u16);
            let next = dev.read_u8(cap_ptr as u16 + 1);
            if cap_id == 0x09 {
                let cfg_type = dev.read_u8(cap_ptr as u16 + 3);
                let bar = dev.read_u8(cap_ptr as u16 + 4);
                let offset = dev.read_u32(cap_ptr as u16 + 8) as u64;
                let bar_addr = dev.read_bar(bar);
                if bar_addr != 0 {
                    match cfg_type {
                        VIRTIO_PCI_CAP_COMMON_CFG => common_cfg = bar_addr + offset,
                        VIRTIO_PCI_CAP_NOTIFY_CFG => {
                            notify_base = bar_addr + offset;
                            notify_off_mul = dev.read_u32(cap_ptr as u16 + 16);
                        }
                        VIRTIO_PCI_CAP_DEVICE_CFG => device_cfg = bar_addr + offset,
                        _ => {}
                    }
                }
            }
            cap_ptr = next & !0x3;
        }

        if common_cfg == 0 || notify_base == 0 || device_cfg == 0 {
            return None;
        }

        let mut inst = Self::empty();
        inst.common_cfg = common_cfg;
        inst.notify_base = notify_base;
        inst.notify_off_mul = notify_off_mul;
        inst.device_cfg = device_cfg;

        unsafe {
            // Reset device
            ptr::write_volatile((common_cfg + 0x14) as *mut u8, 0);
            fence(Ordering::SeqCst);
            // ACK + DRIVER
            ptr::write_volatile((common_cfg + 0x14) as *mut u8, VIRTIO_STATUS_ACK);
            ptr::write_volatile(
                (common_cfg + 0x14) as *mut u8,
                VIRTIO_STATUS_ACK | VIRTIO_STATUS_DRIVER,
            );

            // Negotiate features: accept VIRTIO_F_VERSION_1 (bit 32)
            ptr::write_volatile((common_cfg + 0x00) as *mut u32, 0);
            let _f0 = ptr::read_volatile((common_cfg + 0x04) as *const u32);
            ptr::write_volatile((common_cfg + 0x08) as *mut u32, 0);
            ptr::write_volatile((common_cfg + 0x0C) as *mut u32, 0);

            ptr::write_volatile((common_cfg + 0x00) as *mut u32, 1);
            let f1 = ptr::read_volatile((common_cfg + 0x04) as *const u32);
            ptr::write_volatile((common_cfg + 0x08) as *mut u32, 1);
            ptr::write_volatile((common_cfg + 0x0C) as *mut u32, f1 & 1); // bit 32 = VERSION_1

            ptr::write_volatile(
                (common_cfg + 0x14) as *mut u8,
                VIRTIO_STATUS_ACK | VIRTIO_STATUS_DRIVER | VIRTIO_STATUS_FEATURES_OK,
            );
            let status = ptr::read_volatile((common_cfg + 0x14) as *const u8);
            if (status & VIRTIO_STATUS_FEATURES_OK) == 0 {
                return None;
            }

            // Identify device via VIRTIO_INPUT_CFG_ID_NAME (select=1, subsel=0)
            ptr::write_volatile((device_cfg + 0) as *mut u8, 1);
            ptr::write_volatile((device_cfg + 1) as *mut u8, 0);
            fence(Ordering::SeqCst);
            let sz = ptr::read_volatile((device_cfg + 2) as *const u8) as usize;
            let copy_len = sz.min(31);
            for i in 0..copy_len {
                inst.name[i] = ptr::read_volatile((device_cfg + 8 + i as u64) as *const u8);
            }
            inst.name_len = copy_len;

            // Check supported EV bits (select=0x11)
            ptr::write_volatile((device_cfg + 0) as *mut u8, 0x11);
            ptr::write_volatile((device_cfg + 1) as *mut u8, 0x03); // EV_ABS
            fence(Ordering::SeqCst);
            let has_abs = ptr::read_volatile((device_cfg + 2) as *const u8) > 0;

            ptr::write_volatile((device_cfg + 0) as *mut u8, 0x11);
            ptr::write_volatile((device_cfg + 1) as *mut u8, 0x02); // EV_REL
            fence(Ordering::SeqCst);
            let has_rel = ptr::read_volatile((device_cfg + 2) as *const u8) > 0;

            let name_slice = &inst.name[..inst.name_len];
            let contains = |pat: &[u8]| -> bool {
                name_slice.windows(pat.len()).any(|w| w == pat)
            };

            if contains(b"Tablet") || contains(b"tablet") || has_abs {
                inst.is_tablet = true;
            } else if contains(b"Mouse") || contains(b"mouse") || has_rel {
                inst.is_mouse = true;
            } else if contains(b"Keyboard") || contains(b"keyboard") {
                inst.is_keyboard = true;
            } else {
                // Unknown input device; check EV_KEY
                ptr::write_volatile((device_cfg + 0) as *mut u8, 0x11);
                ptr::write_volatile((device_cfg + 1) as *mut u8, 0x01);
                fence(Ordering::SeqCst);
                if ptr::read_volatile((device_cfg + 2) as *const u8) > 0 {
                    inst.is_keyboard = true;
                }
            }

            // Configure queue 0 (eventq)
            ptr::write_volatile((common_cfg + 0x16) as *mut u16, 0);
            let max_q = ptr::read_volatile((common_cfg + 0x18) as *const u16);
            if max_q == 0 {
                return None;
            }
            let qsize = max_q.min(64);
            inst.queue_size = qsize;
            ptr::write_volatile((common_cfg + 0x18) as *mut u16, qsize);
            inst.queue_notify_off = ptr::read_volatile((common_cfg + 0x1E) as *const u16);

            // Allocate page-aligned DMA memory:
            // page 0: desc table + avail ring
            // page 1: used ring
            // page 2: event buffers array
            let dma = alloc::alloc_dma_pages(3);
            if dma.is_null() {
                return None;
            }
            inst.desc = dma as *mut VirtqDesc;
            inst.avail = dma.add(16 * 64) as *mut VirtqAvail;
            inst.used = dma.add(4096) as *mut VirtqUsed;
            inst.events = dma.add(8192) as *mut VirtioInputEvent;

            ptr::write_volatile((common_cfg + 0x20) as *mut u64, inst.desc as u64);
            ptr::write_volatile((common_cfg + 0x28) as *mut u64, inst.avail as u64);
            ptr::write_volatile((common_cfg + 0x30) as *mut u64, inst.used as u64);
            ptr::write_volatile((common_cfg + 0x1C) as *mut u16, 1); // queue_enable

            // Pre-post all event buffers
            for i in 0..qsize {
                let d = inst.desc.add(i as usize);
                (*d).addr = inst.events.add(i as usize) as u64;
                (*d).len = core::mem::size_of::<VirtioInputEvent>() as u32;
                (*d).flags = VRING_DESC_F_WRITE;
                (*d).next = 0;
                (*inst.avail).ring[i as usize] = i;
            }
            (*inst.avail).flags = 0;
            fence(Ordering::SeqCst);
            crate::arch::dsb();
            ptr::write_volatile(&mut (*inst.avail).idx, qsize);

            // DRIVER_OK
            ptr::write_volatile(
                (common_cfg + 0x14) as *mut u8,
                VIRTIO_STATUS_ACK | VIRTIO_STATUS_DRIVER | VIRTIO_STATUS_FEATURES_OK | VIRTIO_STATUS_DRIVER_OK,
            );
            fence(Ordering::SeqCst);
            crate::arch::dsb();
            inst.notify();
        }

        Some(inst)
    }

    #[inline]
    pub fn notify(&self) {
        let addr = self.notify_base + (self.queue_notify_off as u64) * (self.notify_off_mul as u64);
        unsafe {
            ptr::write_volatile(addr as *mut u16, 0);
        }
    }

    /// Pop next completed event from `used` ring and repost its buffer.
    pub fn poll_event(&mut self) -> Option<VirtioInputEvent> {
        if self.used.is_null() {
            return None;
        }
        unsafe {
            fence(Ordering::SeqCst);
            let used_idx = ptr::read_volatile(&(*self.used).idx);
            if used_idx == self.last_used_idx {
                return None;
            }
            let slot = (self.last_used_idx % self.queue_size) as usize;
            let elem = ptr::read_volatile(&(*self.used).ring[slot]);
            let id = (elem.id as u16) % self.queue_size;
            let ev = ptr::read_volatile(self.events.add(id as usize));
            self.last_used_idx = self.last_used_idx.wrapping_add(1);

            // Repost descriptor into avail ring
            let avail_idx = ptr::read_volatile(&(*self.avail).idx);
            let aslot = (avail_idx % self.queue_size) as usize;
            ptr::write_volatile(&mut (*self.avail).ring[aslot], id);
            fence(Ordering::SeqCst);
            crate::arch::dsb();
            ptr::write_volatile(&mut (*self.avail).idx, avail_idx.wrapping_add(1));
            self.notify();

            Some(ev)
        }
    }
}
