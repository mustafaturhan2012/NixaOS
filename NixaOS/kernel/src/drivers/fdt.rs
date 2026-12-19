use core::ptr;

const FDT_MAGIC: u32 = 0xd00d_feed;
const FDT_BEGIN_NODE: u32 = 1;
const FDT_END_NODE: u32 = 2;
const FDT_PROP: u32 = 3;
const FDT_NOP: u32 = 4;
const FDT_END: u32 = 9;

#[inline]
fn be32(p: *const u8) -> u32 {
    unsafe {
        u32::from_be(ptr::read_unaligned(p as *const u32))
    }
}

#[inline]
fn be64(p: *const u8) -> u64 {
    unsafe {
        u64::from_be(ptr::read_unaligned(p as *const u64))
    }
}

fn cstr_contains(buf: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || buf.len() < needle.len() {
        return false;
    }
    for i in 0..=(buf.len() - needle.len()) {
        if &buf[i..i + needle.len()] == needle {
            return true;
        }
    }
    false
}

/// Find the PCIe ECAM base address from the Flattened Device Tree (DTB).
/// Falls back to QEMU virt default 0x40_1000_0000 if DTB is absent or unparsed.
pub fn find_pcie_ecam(dtb_addr: u64) -> u64 {
    const DEFAULT_ECAM: u64 = 0x40_1000_0000;
    if dtb_addr == 0 {
        return DEFAULT_ECAM;
    }

    let base = dtb_addr as *const u8;
    let magic = be32(base);
    if magic != FDT_MAGIC {
        crate::kprintln!("[FDT] Invalid magic {:#x}, using default ECAM", magic);
        return DEFAULT_ECAM;
    }

    let totalsize = be32(unsafe { base.add(4) }) as usize;
    let off_struct = be32(unsafe { base.add(8) }) as usize;
    let off_strings = be32(unsafe { base.add(12) }) as usize;
    if totalsize < 40 || off_struct >= totalsize || off_strings >= totalsize {
        return DEFAULT_ECAM;
    }

    let strings_base = unsafe { base.add(off_strings) };
    let mut off = off_struct;
    let end = totalsize;

    let mut depth = 0i32;
    let mut pcie_depth = 0i32;
    let mut last_reg: Option<u64> = None;

    while off + 4 <= end {
        let token = be32(unsafe { base.add(off) });
        off += 4;
        match token {
            FDT_BEGIN_NODE => {
                depth += 1;
                // Skip null-terminated node name, align to 4
                let mut name_end = off;
                while name_end < end && unsafe { *base.add(name_end) } != 0 {
                    name_end += 1;
                }
                let name = unsafe { core::slice::from_raw_parts(base.add(off), name_end - off) };
                if cstr_contains(name, b"pcie@") {
                    pcie_depth = depth;
                    last_reg = None;
                }
                off = (name_end + 4) & !3;
            }
            FDT_END_NODE => {
                if depth == pcie_depth && pcie_depth > 0 {
                    pcie_depth = 0;
                }
                depth -= 1;
            }
            FDT_PROP => {
                if off + 8 > end {
                    break;
                }
                let len = be32(unsafe { base.add(off) }) as usize;
                let nameoff = be32(unsafe { base.add(off + 4) }) as usize;
                off += 8;
                if off + len > end {
                    break;
                }
                let prop_val = unsafe { core::slice::from_raw_parts(base.add(off), len) };
                let mut s_end = off_strings + nameoff;
                while s_end < end && unsafe { *base.add(s_end) } != 0 {
                    s_end += 1;
                }
                let prop_name = unsafe {
                    core::slice::from_raw_parts(strings_base.add(nameoff), s_end - (off_strings + nameoff))
                };

                if depth == pcie_depth && pcie_depth > 0 {
                    if prop_name == b"reg" && len >= 8 {
                        last_reg = Some(be64(prop_val.as_ptr()));
                    } else if prop_name == b"compatible" && cstr_contains(prop_val, b"pci-host-ecam-generic") {
                        if let Some(addr) = last_reg {
                            return addr;
                        }
                    }
                } else if prop_name == b"compatible" && cstr_contains(prop_val, b"pci-host-ecam-generic") {
                    if let Some(addr) = last_reg {
                        return addr;
                    }
                }
                off = (off + len + 3) & !3;
            }
            FDT_NOP => {}
            FDT_END => break,
            _ => break,
        }
    }

    last_reg.unwrap_or(DEFAULT_ECAM)
}
