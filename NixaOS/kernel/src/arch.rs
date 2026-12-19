use core::arch::{asm, global_asm};
use core::fmt;
use core::ptr;

const PL011_DR: *mut u32 = 0x0900_0000 as *mut u32;
const PL011_FR: *const u32 = 0x0900_0018 as *const u32;

const DMESG_CAP: usize = 8192;
static mut DMESG_BUF: [u8; DMESG_CAP] = [0u8; DMESG_CAP];
static mut DMESG_LEN: usize = 0;

static mut TIMER_FREQ: u64 = 62_500_000;
static mut BOOT_TICKS: u64 = 0;

#[inline]
pub fn uart_putc(b: u8) {
    unsafe {
        while (ptr::read_volatile(PL011_FR) & (1 << 5)) != 0 {}
        ptr::write_volatile(PL011_DR, b as u32);
    }
}

pub fn log_str(s: &str) {
    for b in s.bytes() {
        if b == b'\n' {
            uart_putc(b'\r');
        }
        uart_putc(b);
        unsafe {
            if DMESG_LEN < DMESG_CAP {
                DMESG_BUF[DMESG_LEN] = b;
                DMESG_LEN += 1;
            }
        }
    }
}

pub fn dmesg_bytes() -> &'static [u8] {
    unsafe { &DMESG_BUF[..DMESG_LEN] }
}

pub struct UartWriter;

impl fmt::Write for UartWriter {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        log_str(s);
        Ok(())
    }
}

#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let _ = write!($crate::arch::UartWriter, $($arg)*);
    }};
}

#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => {{
        $crate::kprint!($($arg)*);
        $crate::kprint!("\n");
    }};
}

/// Initialize FP/NEON, timer baseline, and ARM64 EL1 exception vectors.
pub fn init() {
    unsafe {
        // Enable FP/SIMD/NEON at EL1 (CPACR_EL1.FPEN = 0b11)
        let mut cpacr: u64;
        asm!("mrs {0}, cpacr_el1", out(reg) cpacr, options(nostack, preserves_flags));
        cpacr |= 3 << 20;
        asm!("msr cpacr_el1, {0}", in(reg) cpacr, options(nostack, preserves_flags));
        asm!("isb", options(nostack, preserves_flags));

        // Install exception vector table
        extern "C" {
            static exception_vectors: u8;
        }
        let vbar = &exception_vectors as *const u8 as u64;
        asm!("msr vbar_el1, {0}", in(reg) vbar, options(nostack, preserves_flags));
        asm!("isb", options(nostack, preserves_flags));

        // Read ARM Generic Timer frequency & start counter
        let mut freq: u64;
        let mut cnt: u64;
        asm!("mrs {0}, cntfrq_el0", out(reg) freq, options(nostack, preserves_flags));
        asm!("mrs {0}, cntvct_el0", out(reg) cnt, options(nostack, preserves_flags));
        if freq == 0 {
            freq = 62_500_000;
        }
        TIMER_FREQ = freq;
        BOOT_TICKS = cnt;
    }
}

#[inline]
pub fn timer_freq() -> u64 {
    unsafe { TIMER_FREQ }
}

#[inline]
pub fn read_ticks() -> u64 {
    let cnt: u64;
    unsafe {
        asm!("mrs {0}, cntvct_el0", out(reg) cnt, options(nostack, preserves_flags));
    }
    cnt.wrapping_sub(unsafe { BOOT_TICKS })
}

#[inline]
pub fn now_us() -> u64 {
    let ticks = read_ticks() as u128;
    let freq = unsafe { TIMER_FREQ } as u128;
    ((ticks * 1_000_000) / freq) as u64
}

#[inline]
pub fn now_ms() -> u64 {
    now_us() / 1000
}

#[inline]
pub fn now_secs_f32() -> f32 {
    (now_us() as f32) * 0.000_001
}

#[inline]
pub fn dsb() {
    unsafe { asm!("dsb sy", options(nostack, preserves_flags)) };
}

#[inline]
pub fn current_el() -> u64 {
    let el: u64;
    unsafe { asm!("mrs {0}, CurrentEL", out(reg) el, options(nostack, preserves_flags)) };
    (el >> 2) & 3
}

/// Issue a real ARM64 Linux-ABI `svc #0` system call.
#[inline]
pub fn syscall6(num: u64, a0: u64, a1: u64, a2: u64, a3: u64, a4: u64, a5: u64) -> i64 {
    let ret: i64;
    unsafe {
        asm!(
            "svc #0",
            inlateout("x0") a0 => ret,
            in("x1") a1,
            in("x2") a2,
            in("x3") a3,
            in("x4") a4,
            in("x5") a5,
            in("x8") num,
            options(nostack)
        );
    }
    ret
}

/// Power off QEMU / machine via PSCI SYSTEM_OFF (HVC conduit).
pub fn poweroff() -> ! {
    crate::kprintln!("[PSCI] SYSTEM_OFF");
    unsafe {
        asm!(
            "mov x0, #0x0008",
            "movk x0, #0x8400, lsl #16",
            "hvc #0",
            options(noreturn)
        );
    }
}

/// Reboot QEMU / machine via PSCI SYSTEM_RESET (HVC conduit).
pub fn reboot() -> ! {
    crate::kprintln!("[PSCI] SYSTEM_RESET");
    unsafe {
        asm!(
            "mov x0, #0x0009",
            "movk x0, #0x8400, lsl #16",
            "hvc #0",
            options(noreturn)
        );
    }
}

pub fn halt() -> ! {
    loop {
        unsafe { asm!("wfe") };
    }
}

#[repr(C)]
pub struct TrapFrame {
    pub x: [u64; 30],
    pub lr: u64,
    pub elr: u64,
    pub spsr: u64,
    pub esr: u64,
    pub far: u64,
    pub _pad: u64,
}

#[no_mangle]
extern "C" fn rust_sync_exception(frame: &mut TrapFrame) {
    let ec = (frame.esr >> 26) & 0x3F;
    if ec == 0x15 {
        // SVC64 instruction: dispatch Linux-like syscall!
        let num = frame.x[8];
        let ret = crate::syscall::dispatch(
            num,
            frame.x[0],
            frame.x[1],
            frame.x[2],
            frame.x[3],
            frame.x[4],
            frame.x[5],
        );
        frame.x[0] = ret as u64;
        return;
    }

    crate::kprintln!(
        "\n[KERNEL FAULT] Sync exception EC={:#x} ESR={:#x} ELR={:#x} FAR={:#x}",
        ec,
        frame.esr,
        frame.elr,
        frame.far
    );
    crate::kprintln!(
        "  x0={:#x} x1={:#x} x2={:#x} x3={:#x} lr={:#x}",
        frame.x[0],
        frame.x[1],
        frame.x[2],
        frame.x[3],
        frame.lr
    );
    halt();
}

#[no_mangle]
extern "C" fn rust_unexpected_exception(kind: u64, esr: u64, elr: u64, far: u64) {
    crate::kprintln!(
        "\n[KERNEL FAULT] Unexpected exception kind={} ESR={:#x} ELR={:#x} FAR={:#x}",
        kind,
        esr,
        elr,
        far
    );
    halt();
}

// Kernel entry stub + ARM64 EL1 exception vector table
global_asm!(
    r#"
    .section .text.boot, "ax"
    .global _start
_start:
    // Save BootInfo pointer (x0) in callee-saved x19
    mov x19, x0

    // Enable FP/SIMD right away before any Rust/C code runs
    mrs x1, cpacr_el1
    orr x1, x1, #(3 << 20)
    msr cpacr_el1, x1
    isb

    // Switch to our dedicated 1 MiB kernel stack
    adrp x1, __stack_top
    add  x1, x1, :lo12:__stack_top
    mov  sp, x1

    // Zero .bss section
    adrp x1, __bss_start
    add  x1, x1, :lo12:__bss_start
    adrp x2, __bss_end
    add  x2, x2, :lo12:__bss_end
1:
    cmp x1, x2
    b.hs 2f
    str xzr, [x1], #8
    b 1b
2:
    // Restore BootInfo pointer to x0 and jump into Rust kmain
    mov x0, x19
    bl kmain
3:
    wfe
    b 3b

    // Exception Vector Table (must be 2048-byte aligned)
    .align 11
    .global exception_vectors
exception_vectors:
    // Current EL with SP0
    .balign 0x80
    mov x0, #0
    b unexpected_stub
    .balign 0x80
    mov x0, #1
    b unexpected_stub
    .balign 0x80
    mov x0, #2
    b unexpected_stub
    .balign 0x80
    mov x0, #3
    b unexpected_stub

    // Current EL with SPx
    .balign 0x80
    b sync_el1_spx
    .balign 0x80
    mov x0, #5
    b unexpected_stub
    .balign 0x80
    mov x0, #6
    b unexpected_stub
    .balign 0x80
    mov x0, #7
    b unexpected_stub

    // Lower EL AArch64
    .balign 0x80
    b sync_el1_spx
    .balign 0x80
    mov x0, #9
    b unexpected_stub
    .balign 0x80
    mov x0, #10
    b unexpected_stub
    .balign 0x80
    mov x0, #11
    b unexpected_stub

    // Lower EL AArch32
    .balign 0x80
    mov x0, #12
    b unexpected_stub
    .balign 0x80
    mov x0, #13
    b unexpected_stub
    .balign 0x80
    mov x0, #14
    b unexpected_stub
    .balign 0x80
    mov x0, #15
    b unexpected_stub

unexpected_stub:
    mrs x1, esr_el1
    mrs x2, elr_el1
    mrs x3, far_el1
    bl rust_unexpected_exception
4:
    wfe
    b 4b

sync_el1_spx:
    // Allocate 288-byte TrapFrame (36 u64 slots, 16-byte aligned)
    sub sp, sp, #288
    stp x0,  x1,  [sp, #0]
    stp x2,  x3,  [sp, #16]
    stp x4,  x5,  [sp, #32]
    stp x6,  x7,  [sp, #48]
    stp x8,  x9,  [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x19, [sp, #144]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]

    mrs x9,  elr_el1
    mrs x10, spsr_el1
    mrs x11, esr_el1
    mrs x12, far_el1
    stp x30, x9,  [sp, #240]
    stp x10, x11, [sp, #256]
    stp x12, xzr, [sp, #272]

    mov x0, sp
    bl rust_sync_exception

    ldp x30, x9,  [sp, #240]
    ldp x10, x11, [sp, #256]
    msr elr_el1,  x9
    msr spsr_el1, x10

    ldp x0,  x1,  [sp, #0]
    ldp x2,  x3,  [sp, #16]
    ldp x4,  x5,  [sp, #32]
    ldp x6,  x7,  [sp, #48]
    ldp x8,  x9,  [sp, #64]
    ldp x10, x11, [sp, #80]
    ldp x12, x13, [sp, #96]
    ldp x14, x15, [sp, #112]
    ldp x16, x17, [sp, #128]
    ldp x18, x19, [sp, #144]
    ldp x20, x21, [sp, #160]
    ldp x22, x23, [sp, #176]
    ldp x24, x25, [sp, #192]
    ldp x26, x27, [sp, #208]
    ldp x28, x29, [sp, #224]
    add sp, sp, #288
    eret
    "#
);
