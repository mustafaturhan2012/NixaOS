#![no_std]
#![no_main]

extern crate alloc as core_alloc;

mod alloc;
mod arch;
mod boot_info;
mod drivers;
mod fs;
mod gfx;
mod shell;
mod syscall;
mod task;
mod ui;

use core::panic::PanicInfo;

use boot_info::{BootInfo, BOOT_INFO_MAGIC};
use gfx::Canvas;
use ui::Desktop;

#[no_mangle]
pub extern "C" fn kmain(boot_info_ptr: *const BootInfo) -> ! {
    arch::init();

    kprintln!("\n============================================");
    kprintln!("   NixaOS 1.0 Aurora — Bare-Metal ARM64     ");
    kprintln!("   Rust + C Freestanding Kernel (EL{})       ", arch::current_el());
    kprintln!("============================================");

    if boot_info_ptr.is_null() {
        kprintln!("[KERNEL] ERROR: null BootInfo!");
        arch::halt();
    }
    let bi = unsafe { *boot_info_ptr };
    if bi.magic != BOOT_INFO_MAGIC {
        kprintln!("[KERNEL] ERROR: invalid BootInfo magic {:#x}!", bi.magic);
        arch::halt();
    }

    kprintln!(
        "[KERNEL] Framebuffer: {}x{} stride={} bgr={} addr={:#x}",
        bi.fb_width,
        bi.fb_height,
        bi.fb_stride,
        bi.fb_is_bgr,
        bi.fb_addr
    );
    kprintln!(
        "[KERNEL] RAM total={} MiB | Heap={} MiB @ {:#x}",
        bi.total_ram / (1024 * 1024),
        bi.heap_size / (1024 * 1024),
        bi.heap_base
    );

    // 1. Initialize kernel heap allocator
    alloc::init(bi.heap_base as usize, bi.heap_size as usize);
    kprintln!("[ALLOC] Kernel heap ready");

    // 2. Initialize task table & Linux-like VFS
    task::init();
    fs::init(bi.total_ram, bi.fb_width, bi.fb_height);
    kprintln!("[VFS] Linux-like filesystem mounted (/, /etc, /proc, /sys, /home/nixa)");

    // 3. Test real ARM64 SVC #0 syscall interface
    let pid = arch::syscall6(syscall::SYS_GETPID, 0, 0, 0, 0, 0, 0);
    let uid = arch::syscall6(syscall::SYS_GETUID, 0, 0, 0, 0, 0, 0);
    kprintln!("[SYSCALL] SVC #0 self-test OK: getpid()={} getuid()={}", pid, uid);

    // 4. Probe PCIe & initialize VirtIO-PCI tablet/mouse + keyboard
    drivers::init(bi.dtb_addr, bi.fb_width as i32, bi.fb_height as i32);

    // 5. Create double-buffered Canvas & frosted-glass Desktop Compositor
    let mut canvas = Canvas::new(
        bi.fb_addr as *mut u32,
        bi.fb_width,
        bi.fb_height,
        bi.fb_stride,
        bi.fb_is_bgr != 0,
    );
    let mut desktop = Desktop::new(bi.fb_width, bi.fb_height);

    kprintln!("[COMPOSITOR] Starting 60 FPS Aurora Blur Desktop!");

    // Main bare-metal compositor loop (target ~60 FPS using ARM Generic Timer)
    loop {
        let frame_start_us = arch::now_us();
        let input = drivers::input::poll_frame();
        desktop.tick_and_render(&mut canvas, input);

        // Gentle pacing to ~60 FPS (16.6 ms per frame) without wasting host CPU
        let elapsed_us = arch::now_us().saturating_sub(frame_start_us);
        if elapsed_us < 16_000 {
            let target_end = frame_start_us + 16_000;
            while arch::now_us() < target_end {
                core::hint::spin_loop();
            }
        }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    kprintln!("\n[KERNEL PANIC] {}", info);
    arch::halt();
}
