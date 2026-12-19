//! Linux-compatible ARM64 system call table (dispatched via `svc #0`).

pub const SYS_GETCWD: u64 = 17;
pub const SYS_WRITE: u64 = 64;
pub const SYS_EXIT: u64 = 93;
pub const SYS_UNAME: u64 = 160;
pub const SYS_GETPID: u64 = 172;
pub const SYS_GETUID: u64 = 174;
pub const SYS_SYSINFO: u64 = 179;
pub const SYS_REBOOT: u64 = 142;

static mut SYSCALL_COUNT: u64 = 0;

pub fn count() -> u64 {
    unsafe { SYSCALL_COUNT }
}

pub fn dispatch(num: u64, a0: u64, a1: u64, a2: u64, _a3: u64, _a4: u64, _a5: u64) -> i64 {
    unsafe { SYSCALL_COUNT += 1 };
    match num {
        SYS_GETPID => crate::task::current_pid() as i64,
        SYS_GETUID => 1000, // user `nixa`
        SYS_WRITE => {
            // fd 1/2 -> UART log
            if (a0 == 1 || a0 == 2) && a1 != 0 && a2 <= 4096 {
                let slice = unsafe { core::slice::from_raw_parts(a1 as *const u8, a2 as usize) };
                if let Ok(s) = core::str::from_utf8(slice) {
                    crate::arch::log_str(s);
                    return a2 as i64;
                }
            }
            -9 // EBADF
        }
        SYS_GETCWD => {
            let cwd = crate::fs::cwd();
            let bytes = cwd.as_bytes();
            if a0 != 0 && (a1 as usize) > bytes.len() {
                unsafe {
                    core::ptr::copy_nonoverlapping(bytes.as_ptr(), a0 as *mut u8, bytes.len());
                    *(a0 as *mut u8).add(bytes.len()) = 0;
                }
                return a0 as i64;
            }
            -34 // ERANGE
        }
        SYS_UNAME => {
            // Returns uptime seconds placeholder if ptr == 0, else writes release string
            if a0 != 0 {
                let s = b"NixaOS 1.0.0-aurora aarch64\0";
                unsafe {
                    core::ptr::copy_nonoverlapping(s.as_ptr(), a0 as *mut u8, s.len());
                }
                return 0;
            }
            -14 // EFAULT
        }
        SYS_SYSINFO => {
            let (used, total, _) = crate::alloc::stats();
            let _ = (used, total);
            (crate::arch::now_ms() / 1000) as i64
        }
        SYS_REBOOT => {
            crate::arch::reboot();
        }
        SYS_EXIT => {
            crate::kprintln!("[SYSCALL] exit({})", a0);
            0
        }
        _ => -38, // ENOSYS
    }
}
