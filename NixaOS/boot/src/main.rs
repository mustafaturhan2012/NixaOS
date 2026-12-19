#![no_std]
#![no_main]

use core::ffi::c_void;
use core::panic::PanicInfo;
use core::ptr;

type EfiStatus = usize;
type EfiHandle = *mut c_void;
type EfiPhysicalAddress = u64;
type EfiVirtualAddress = u64;

const EFI_SUCCESS: EfiStatus = 0;
const EFI_LOAD_ERROR: EfiStatus = (1usize << 63) | 1;
const EFI_BUFFER_TOO_SMALL: EfiStatus = (1usize << 63) | 5;
const EFI_OUT_OF_RESOURCES: EfiStatus = (1usize << 63) | 9;

const ALLOCATE_ANY_PAGES: u32 = 0;
const ALLOCATE_ADDRESS: u32 = 2;
const EFI_LOADER_DATA: u32 = 2;
const EFI_CONVENTIONAL_MEMORY: u32 = 7;
const EFI_FILE_MODE_READ: u64 = 1;

const PIXEL_RGB: u32 = 0;
const PIXEL_BGR: u32 = 1;

const PL011_DR: *mut u32 = 0x0900_0000 as *mut u32;
const PL011_FR: *const u32 = 0x0900_0018 as *const u32;

fn uart_putc(b: u8) {
    unsafe {
        while (ptr::read_volatile(PL011_FR) & (1 << 5)) != 0 {}
        ptr::write_volatile(PL011_DR, b as u32);
    }
}

fn uart_print(s: &str) {
    for b in s.bytes() {
        if b == b'\n' {
            uart_putc(b'\r');
        }
        uart_putc(b);
    }
}

fn uart_hex(mut val: u64) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    uart_print("0x");
    let mut started = false;
    for i in (0..16).rev() {
        let nibble = ((val >> (i * 4)) & 0xF) as usize;
        if nibble != 0 || started || i == 0 {
            uart_putc(HEX[nibble]);
            started = true;
        }
    }
    let _ = &mut val;
}

fn uart_dec(mut val: u64) {
    let mut buf = [0u8; 20];
    if val == 0 {
        uart_putc(b'0');
        return;
    }
    let mut idx = 0;
    while val > 0 {
        buf[idx] = b'0' + (val % 10) as u8;
        val /= 10;
        idx += 1;
    }
    while idx > 0 {
        idx -= 1;
        uart_putc(buf[idx]);
    }
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
struct EfiGuid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const GOP_GUID: EfiGuid = EfiGuid {
    data1: 0x9042a9de,
    data2: 0x23dc,
    data3: 0x4a38,
    data4: [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
};

const LOADED_IMAGE_GUID: EfiGuid = EfiGuid {
    data1: 0x5b1b31a1,
    data2: 0x9562,
    data3: 0x11d2,
    data4: [0x8e, 0x3f, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

const SIMPLE_FS_GUID: EfiGuid = EfiGuid {
    data1: 0x964e5b22,
    data2: 0x6459,
    data3: 0x11d2,
    data4: [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

const FILE_INFO_GUID: EfiGuid = EfiGuid {
    data1: 0x09576e92,
    data2: 0x6d3f,
    data3: 0x11d2,
    data4: [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
};

const DTB_TABLE_GUID: EfiGuid = EfiGuid {
    data1: 0xb1b621d5,
    data2: 0xf19c,
    data3: 0x41a5,
    data4: [0x83, 0x0b, 0xd9, 0x15, 0x2c, 0x69, 0xaa, 0xe0],
};

#[repr(C)]
struct EfiTableHeader {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
}

#[repr(C)]
struct EfiConfigurationTable {
    vendor_guid: EfiGuid,
    vendor_table: *const c_void,
}

#[repr(C)]
pub struct EfiSystemTable {
    hdr: EfiTableHeader,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    console_in_handle: EfiHandle,
    con_in: *mut c_void,
    console_out_handle: EfiHandle,
    con_out: *mut c_void,
    standard_error_handle: EfiHandle,
    std_err: *mut c_void,
    runtime_services: *mut c_void,
    boot_services: *mut EfiBootServices,
    number_of_table_entries: usize,
    configuration_table: *const EfiConfigurationTable,
}

#[repr(C)]
struct EfiMemoryDescriptor {
    mem_type: u32,
    pad: u32,
    physical_start: EfiPhysicalAddress,
    virtual_start: EfiVirtualAddress,
    number_of_pages: u64,
    attribute: u64,
}

#[repr(C)]
struct EfiBootServices {
    hdr: EfiTableHeader,
    raise_tpl: *const c_void,
    restore_tpl: *const c_void,
    allocate_pages: extern "efiapi" fn(u32, u32, usize, *mut EfiPhysicalAddress) -> EfiStatus,
    free_pages: extern "efiapi" fn(EfiPhysicalAddress, usize) -> EfiStatus,
    get_memory_map: extern "efiapi" fn(*mut usize, *mut u8, *mut usize, *mut usize, *mut u32) -> EfiStatus,
    allocate_pool: extern "efiapi" fn(u32, usize, *mut *mut u8) -> EfiStatus,
    free_pool: extern "efiapi" fn(*mut u8) -> EfiStatus,
    create_event: *const c_void,
    set_timer: *const c_void,
    wait_for_event: *const c_void,
    signal_event: *const c_void,
    close_event: *const c_void,
    check_event: *const c_void,
    install_protocol_interface: *const c_void,
    reinstall_protocol_interface: *const c_void,
    uninstall_protocol_interface: *const c_void,
    handle_protocol: extern "efiapi" fn(EfiHandle, *const EfiGuid, *mut *mut c_void) -> EfiStatus,
    reserved: *const c_void,
    register_protocol_notify: *const c_void,
    locate_handle: *const c_void,
    locate_device_path: *const c_void,
    install_configuration_table: *const c_void,
    load_image: *const c_void,
    start_image: *const c_void,
    exit: extern "efiapi" fn(EfiHandle, EfiStatus, usize, *const u16) -> EfiStatus,
    unload_image: *const c_void,
    exit_boot_services: extern "efiapi" fn(EfiHandle, usize) -> EfiStatus,
    get_next_monotonic_count: *const c_void,
    stall: extern "efiapi" fn(usize) -> EfiStatus,
    set_watchdog_timer: extern "efiapi" fn(usize, u64, usize, *const u16) -> EfiStatus,
    connect_controller: *const c_void,
    disconnect_controller: *const c_void,
    open_protocol: *const c_void,
    close_protocol: *const c_void,
    open_protocol_information: *const c_void,
    protocols_per_handle: *const c_void,
    locate_handle_buffer: *const c_void,
    locate_protocol: extern "efiapi" fn(*const EfiGuid, *mut c_void, *mut *mut c_void) -> EfiStatus,
}

#[repr(C)]
struct EfiLoadedImageProtocol {
    revision: u32,
    parent_handle: EfiHandle,
    system_table: *mut EfiSystemTable,
    device_handle: EfiHandle,
    file_path: *mut c_void,
    reserved: *mut c_void,
    load_options_size: u32,
    load_options: *mut c_void,
    image_base: *mut c_void,
    image_size: u64,
    image_code_type: u32,
    image_data_type: u32,
    unload: *const c_void,
}

#[repr(C)]
struct EfiSimpleFileSystemProtocol {
    revision: u64,
    open_volume: extern "efiapi" fn(*mut EfiSimpleFileSystemProtocol, *mut *mut EfiFileProtocol) -> EfiStatus,
}

#[repr(C)]
struct EfiFileProtocol {
    revision: u64,
    open: extern "efiapi" fn(*mut EfiFileProtocol, *mut *mut EfiFileProtocol, *const u16, u64, u64) -> EfiStatus,
    close: extern "efiapi" fn(*mut EfiFileProtocol) -> EfiStatus,
    delete: *const c_void,
    read: extern "efiapi" fn(*mut EfiFileProtocol, *mut usize, *mut u8) -> EfiStatus,
    write: *const c_void,
    get_position: *const c_void,
    set_position: *const c_void,
    get_info: extern "efiapi" fn(*mut EfiFileProtocol, *const EfiGuid, *mut usize, *mut u8) -> EfiStatus,
}

#[repr(C)]
struct EfiFileInfo {
    size: u64,
    file_size: u64,
    physical_size: u64,
    create_time: [u64; 2],
    last_access_time: [u64; 2],
    modification_time: [u64; 2],
    attribute: u64,
    file_name: [u16; 64],
}

#[repr(C)]
struct EfiGopPixelBitmask {
    red: u32,
    green: u32,
    blue: u32,
    reserved: u32,
}

#[repr(C)]
struct EfiGopModeInfo {
    version: u32,
    horizontal_resolution: u32,
    vertical_resolution: u32,
    pixel_format: u32,
    pixel_information: EfiGopPixelBitmask,
    pixels_per_scan_line: u32,
}

#[repr(C)]
struct EfiGopMode {
    max_mode: u32,
    mode: u32,
    info: *mut EfiGopModeInfo,
    size_of_info: usize,
    frame_buffer_base: EfiPhysicalAddress,
    frame_buffer_size: usize,
}

#[repr(C)]
struct EfiGop {
    query_mode: extern "efiapi" fn(*mut EfiGop, u32, *mut usize, *mut *mut EfiGopModeInfo) -> EfiStatus,
    set_mode: extern "efiapi" fn(*mut EfiGop, u32) -> EfiStatus,
    blt: *const c_void,
    mode: *mut EfiGopMode,
}

/// Shared handoff structure passed in x0 to NixaOS kernel entry.
/// Must match kernel/src/boot_info.rs exactly.
#[repr(C)]
struct BootInfo {
    magic: u64,
    fb_addr: u64,
    fb_size: u64,
    fb_width: u32,
    fb_height: u32,
    fb_stride: u32,
    fb_is_bgr: u32,
    heap_base: u64,
    heap_size: u64,
    total_ram: u64,
    dtb_addr: u64,
    kernel_base: u64,
    kernel_size: u64,
}

const BOOT_INFO_MAGIC: u64 = 0x4E49_5841_4F53_3031; // "NIXAOS01"

#[repr(C)]
struct Elf64Header {
    e_ident: [u8; 16],
    e_type: u16,
    e_machine: u16,
    e_version: u32,
    e_entry: u64,
    e_phoff: u64,
    e_shoff: u64,
    e_flags: u32,
    e_ehsize: u16,
    e_phentsize: u16,
    e_phnum: u16,
    e_shentsize: u16,
    e_shnum: u16,
    e_shstrndx: u16,
}

#[repr(C)]
struct Elf64Phdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

const PT_LOAD: u32 = 1;

fn flush_icache_range(start: usize, size: usize) {
    let mut addr = start & !63usize;
    let end = (start + size + 63) & !63usize;
    unsafe {
        while addr < end {
            core::arch::asm!("dc cvau, {0}", in(reg) addr, options(nostack, preserves_flags));
            addr += 64;
        }
        core::arch::asm!("dsb ish", options(nostack, preserves_flags));
        let mut addr = start & !63usize;
        while addr < end {
            core::arch::asm!("ic ivau, {0}", in(reg) addr, options(nostack, preserves_flags));
            addr += 64;
        }
        core::arch::asm!("dsb ish", options(nostack, preserves_flags));
        core::arch::asm!("isb", options(nostack, preserves_flags));
    }
}

fn find_dtb(st: &EfiSystemTable) -> u64 {
    if st.configuration_table.is_null() {
        return 0;
    }
    for i in 0..st.number_of_table_entries {
        let entry = unsafe { &*st.configuration_table.add(i) };
        if entry.vendor_guid == DTB_TABLE_GUID {
            return entry.vendor_table as u64;
        }
    }
    0
}

fn setup_gop(bs: &EfiBootServices) -> Result<(u64, u64, u32, u32, u32, u32), EfiStatus> {
    let mut gop_ptr: *mut c_void = ptr::null_mut();
    let status = (bs.locate_protocol)(&GOP_GUID, ptr::null_mut(), &mut gop_ptr);
    if status != EFI_SUCCESS || gop_ptr.is_null() {
        return Err(status);
    }
    let gop = unsafe { &mut *(gop_ptr as *mut EfiGop) };
    let mode = unsafe { &*gop.mode };

    let mut chosen_mode = mode.mode;
    let mut best_score: i64 = -1;

    for m in 0..mode.max_mode {
        let mut info_size: usize = 0;
        let mut info_ptr: *mut EfiGopModeInfo = ptr::null_mut();
        if (gop.query_mode)(gop, m, &mut info_size, &mut info_ptr) != EFI_SUCCESS || info_ptr.is_null() {
            continue;
        }
        let info = unsafe { &*info_ptr };
        if info.pixel_format != PIXEL_RGB && info.pixel_format != PIXEL_BGR {
            continue;
        }
        let w = info.horizontal_resolution;
        let h = info.vertical_resolution;
        // Strongly prefer crisp 1280x720 or 1280x800 for smooth 60 FPS blur/animation!
        let score: i64 = if w == 1280 && h == 800 {
            1_000_000
        } else if w == 1280 && h == 720 {
            950_000
        } else if w == 1024 && h == 768 {
            800_000
        } else if w == 1440 && h == 900 {
            780_000
        } else if w <= 1920 && h <= 1080 {
            (w as i64) * 2 + (h as i64)
        } else {
            100
        };
        if score > best_score {
            best_score = score;
            chosen_mode = m;
        }
    }

    if chosen_mode != mode.mode {
        let _ = (gop.set_mode)(gop, chosen_mode);
    }

    let mode = unsafe { &*gop.mode };
    let info = unsafe { &*mode.info };
    let is_bgr = if info.pixel_format == PIXEL_BGR { 1 } else { 0 };
    Ok((
        mode.frame_buffer_base,
        mode.frame_buffer_size as u64,
        info.horizontal_resolution,
        info.vertical_resolution,
        info.pixels_per_scan_line,
        is_bgr,
    ))
}

fn load_kernel_file(image_handle: EfiHandle, bs: &EfiBootServices) -> Result<(*mut u8, usize), EfiStatus> {
    let mut li_ptr: *mut c_void = ptr::null_mut();
    let status = (bs.handle_protocol)(image_handle, &LOADED_IMAGE_GUID, &mut li_ptr);
    if status != EFI_SUCCESS {
        return Err(status);
    }
    let li = unsafe { &*(li_ptr as *const EfiLoadedImageProtocol) };

    let mut fs_ptr: *mut c_void = ptr::null_mut();
    let status = (bs.handle_protocol)(li.device_handle, &SIMPLE_FS_GUID, &mut fs_ptr);
    if status != EFI_SUCCESS {
        return Err(status);
    }
    let fs = unsafe { &mut *(fs_ptr as *mut EfiSimpleFileSystemProtocol) };

    let mut root: *mut EfiFileProtocol = ptr::null_mut();
    let status = (fs.open_volume)(fs, &mut root);
    if status != EFI_SUCCESS || root.is_null() {
        return Err(status);
    }

    // UTF-16 "\kernel.elf\0"
    let path: [u16; 12] = [
        b'\\' as u16, b'k' as u16, b'e' as u16, b'r' as u16, b'n' as u16, b'e' as u16,
        b'l' as u16, b'.' as u16, b'e' as u16, b'l' as u16, b'f' as u16, 0,
    ];
    let mut file: *mut EfiFileProtocol = ptr::null_mut();
    let status = unsafe { ((*root).open)(root, &mut file, path.as_ptr(), EFI_FILE_MODE_READ, 0) };
    if status != EFI_SUCCESS || file.is_null() {
        return Err(status);
    }

    let mut info_buf = [0u8; 512];
    let mut info_size = info_buf.len();
    let status = unsafe { ((*file).get_info)(file, &FILE_INFO_GUID, &mut info_size, info_buf.as_mut_ptr()) };
    if status != EFI_SUCCESS {
        unsafe { ((*file).close)(file) };
        unsafe { ((*root).close)(root) };
        return Err(status);
    }
    let info = unsafe { &*(info_buf.as_ptr() as *const EfiFileInfo) };
    let file_size = info.file_size as usize;

    let mut buf: *mut u8 = ptr::null_mut();
    let status = (bs.allocate_pool)(EFI_LOADER_DATA, file_size, &mut buf);
    if status != EFI_SUCCESS || buf.is_null() {
        unsafe { ((*file).close)(file) };
        unsafe { ((*root).close)(root) };
        return Err(EFI_OUT_OF_RESOURCES);
    }

    let mut remaining = file_size;
    let mut offset = 0usize;
    while remaining > 0 {
        let mut chunk = remaining;
        let status = unsafe { ((*file).read)(file, &mut chunk, buf.add(offset)) };
        if status != EFI_SUCCESS || chunk == 0 {
            let _ = (bs.free_pool)(buf);
            unsafe { ((*file).close)(file) };
            unsafe { ((*root).close)(root) };
            return Err(EFI_LOAD_ERROR);
        }
        offset += chunk;
        remaining -= chunk;
    }

    unsafe {
        ((*file).close)(file);
        ((*root).close)(root);
    }
    Ok((buf, file_size))
}

fn load_elf64(bs: &EfiBootServices, elf_data: *const u8, elf_len: usize) -> Result<(u64, u64, u64), EfiStatus> {
    if elf_len < core::mem::size_of::<Elf64Header>() {
        return Err(EFI_LOAD_ERROR);
    }
    let hdr = unsafe { &*(elf_data as *const Elf64Header) };
    // Verify magic "\x7fELF", 64-bit, little-endian, AArch64 (183)
    if &hdr.e_ident[0..4] != b"\x7fELF" || hdr.e_ident[4] != 2 || hdr.e_machine != 183 {
        uart_print("[BOOT] Invalid ELF64 AArch64 header!\n");
        return Err(EFI_LOAD_ERROR);
    }

    let mut min_addr = u64::MAX;
    let mut max_addr = 0u64;

    for i in 0..(hdr.e_phnum as usize) {
        let ph_off = hdr.e_phoff as usize + i * (hdr.e_phentsize as usize);
        if ph_off + core::mem::size_of::<Elf64Phdr>() > elf_len {
            return Err(EFI_LOAD_ERROR);
        }
        let ph = unsafe { &*(elf_data.add(ph_off) as *const Elf64Phdr) };
        if ph.p_type != PT_LOAD || ph.p_memsz == 0 {
            continue;
        }
        let base = if ph.p_paddr != 0 { ph.p_paddr } else { ph.p_vaddr };
        if base < min_addr {
            min_addr = base;
        }
        let end = base + ph.p_memsz;
        if end > max_addr {
            max_addr = end;
        }
    }

    if min_addr >= max_addr {
        return Err(EFI_LOAD_ERROR);
    }

    let alloc_start = min_addr & !0xFFF;
    let alloc_end = (max_addr + 0xFFF) & !0xFFF;
    let num_pages = ((alloc_end - alloc_start) / 4096) as usize;

    uart_print("[BOOT] Allocating kernel at ");
    uart_hex(alloc_start);
    uart_print(" (");
    uart_dec(num_pages as u64);
    uart_print(" pages)\n");

    let mut target_addr = alloc_start;
    let status = (bs.allocate_pages)(ALLOCATE_ADDRESS, EFI_LOADER_DATA, num_pages, &mut target_addr);
    if status != EFI_SUCCESS {
        uart_print("[BOOT] AllocateAddress failed: ");
        uart_hex(status as u64);
        uart_print("\n");
        return Err(status);
    }

    // Zero entire kernel footprint (covers .bss and .stack)
    unsafe {
        ptr::write_bytes(alloc_start as *mut u8, 0, (alloc_end - alloc_start) as usize);
    }

    for i in 0..(hdr.e_phnum as usize) {
        let ph_off = hdr.e_phoff as usize + i * (hdr.e_phentsize as usize);
        let ph = unsafe { &*(elf_data.add(ph_off) as *const Elf64Phdr) };
        if ph.p_type != PT_LOAD || ph.p_filesz == 0 {
            continue;
        }
        let dst_addr = if ph.p_paddr != 0 { ph.p_paddr } else { ph.p_vaddr };
        unsafe {
            ptr::copy_nonoverlapping(
                elf_data.add(ph.p_offset as usize),
                dst_addr as *mut u8,
                ph.p_filesz as usize,
            );
        }
    }

    flush_icache_range(alloc_start as usize, (alloc_end - alloc_start) as usize);
    Ok((hdr.e_entry, alloc_start, alloc_end - alloc_start))
}

#[no_mangle]
pub extern "efiapi" fn efi_main(image_handle: EfiHandle, st_ptr: *mut EfiSystemTable) -> EfiStatus {
    uart_print("\n========================================\n");
    uart_print("  NixaOS UEFI Bootloader (ARM64 Rust)   \n");
    uart_print("========================================\n");

    if st_ptr.is_null() {
        return EFI_LOAD_ERROR;
    }
    let st = unsafe { &*st_ptr };
    let bs = unsafe { &*st.boot_services };

    // Disable UEFI watchdog timer so our OS never resets after 5 minutes.
    let _ = (bs.set_watchdog_timer)(0, 0, 0, ptr::null());

    // 1. Graphics Output Protocol
    let (fb_addr, fb_size, fb_w, fb_h, fb_stride, fb_is_bgr) = match setup_gop(bs) {
        Ok(v) => v,
        Err(e) => {
            uart_print("[BOOT] GOP error: ");
            uart_hex(e as u64);
            uart_print("\n");
            return e;
        }
    };
    uart_print("[BOOT] GOP ");
    uart_dec(fb_w as u64);
    uart_print("x");
    uart_dec(fb_h as u64);
    uart_print(" stride=");
    uart_dec(fb_stride as u64);
    uart_print(" fb=");
    uart_hex(fb_addr);
    uart_print(" bgr=");
    uart_dec(fb_is_bgr as u64);
    uart_print("\n");

    // 2. Device tree (FDT)
    let dtb_addr = find_dtb(st);
    uart_print("[BOOT] DTB=");
    uart_hex(dtb_addr);
    uart_print("\n");

    // 3. Load \kernel.elf
    let (elf_buf, elf_len) = match load_kernel_file(image_handle, bs) {
        Ok(v) => v,
        Err(e) => {
            uart_print("[BOOT] Failed to load \\kernel.elf: ");
            uart_hex(e as u64);
            uart_print("\n");
            return e;
        }
    };
    uart_print("[BOOT] Loaded kernel.elf (");
    uart_dec(elf_len as u64);
    uart_print(" bytes)\n");

    let (entry_addr, k_base, k_size) = match load_elf64(bs, elf_buf, elf_len) {
        Ok(v) => v,
        Err(e) => {
            uart_print("[BOOT] ELF load error: ");
            uart_hex(e as u64);
            uart_print("\n");
            return e;
        }
    };
    let _ = (bs.free_pool)(elf_buf);
    uart_print("[BOOT] Kernel entry=");
    uart_hex(entry_addr);
    uart_print("\n");

    // 4. Allocate a clean 128 MiB contiguous heap for the bare-metal kernel
    let heap_size: u64 = 128 * 1024 * 1024;
    let heap_pages = (heap_size / 4096) as usize;
    let mut heap_base: EfiPhysicalAddress = 0;
    let status = (bs.allocate_pages)(ALLOCATE_ANY_PAGES, EFI_LOADER_DATA, heap_pages, &mut heap_base);
    if status != EFI_SUCCESS {
        uart_print("[BOOT] Heap alloc failed: ");
        uart_hex(status as u64);
        uart_print("\n");
        return status;
    }
    uart_print("[BOOT] Kernel heap=");
    uart_hex(heap_base);
    uart_print(" (128 MiB)\n");

    // 5. Allocate BootInfo struct in persistent loader data
    let mut bi_addr: EfiPhysicalAddress = 0;
    let status = (bs.allocate_pages)(ALLOCATE_ANY_PAGES, EFI_LOADER_DATA, 1, &mut bi_addr);
    if status != EFI_SUCCESS {
        return status;
    }

    // 6. Get memory map and exit boot services
    let mut map_buf_size: usize = 65536;
    let mut map_buf: *mut u8 = ptr::null_mut();
    let mut status = (bs.allocate_pool)(EFI_LOADER_DATA, map_buf_size, &mut map_buf);
    if status != EFI_SUCCESS {
        return status;
    }

    let mut total_ram: u64;
    let mut attempts = 0;
    loop {
        attempts += 1;
        let mut size = map_buf_size;
        let mut map_key: usize = 0;
        let mut desc_size: usize = 0;
        let mut desc_ver: u32 = 0;
        status = (bs.get_memory_map)(&mut size, map_buf, &mut map_key, &mut desc_size, &mut desc_ver);
        if status == EFI_BUFFER_TOO_SMALL {
            let _ = (bs.free_pool)(map_buf);
            map_buf_size = size + 16384;
            status = (bs.allocate_pool)(EFI_LOADER_DATA, map_buf_size, &mut map_buf);
            if status != EFI_SUCCESS {
                return status;
            }
            continue;
        }
        if status != EFI_SUCCESS {
            return status;
        }

        // Compute total RAM from memory map before exiting boot services
        total_ram = 0;
        let mut off = 0usize;
        while off + desc_size <= size {
            let desc = unsafe { &*(map_buf.add(off) as *const EfiMemoryDescriptor) };
            match desc.mem_type {
                EFI_CONVENTIONAL_MEMORY | 1 | 2 | 3 | 4 | 5 | 6 => {
                    total_ram = total_ram.saturating_add(desc.number_of_pages * 4096);
                }
                _ => {}
            }
            off += desc_size;
        }

        status = (bs.exit_boot_services)(image_handle, map_key);
        if status == EFI_SUCCESS {
            break;
        }
        if attempts > 8 {
            uart_print("[BOOT] ExitBootServices failed!\n");
            return status;
        }
    }

    let boot_info = bi_addr as *mut BootInfo;
    unsafe {
        ptr::write(
            boot_info,
            BootInfo {
                magic: BOOT_INFO_MAGIC,
                fb_addr,
                fb_size,
                fb_width: fb_w,
                fb_height: fb_h,
                fb_stride: fb_stride,
                fb_is_bgr,
                heap_base,
                heap_size,
                total_ram,
                dtb_addr,
                kernel_base: k_base,
                kernel_size: k_size,
            },
        );
    }

    uart_print("[BOOT] Jumping to NixaOS kernel...\n");

    let entry: extern "C" fn(*const BootInfo) -> ! = unsafe { core::mem::transmute(entry_addr) };
    entry(boot_info);
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    uart_print("[BOOT] PANIC!\n");
    loop {
        unsafe { core::arch::asm!("wfe") };
    }
}
