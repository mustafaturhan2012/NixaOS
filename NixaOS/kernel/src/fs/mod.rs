extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[derive(Clone)]
pub enum NodeKind {
    Dir,
    File(Vec<u8>),
    ProcDynamic(&'static str),
}

#[derive(Clone)]
pub struct FsNode {
    pub path: String,
    pub mode: u16, // Linux-like octal mode, e.g. 0o755, 0o644
    pub owner: &'static str,
    pub kind: NodeKind,
}

static mut NODES: Option<Vec<FsNode>> = None;
static mut CWD: Option<String> = None;
static mut TOTAL_RAM_BYTES: u64 = 1024 * 1024 * 1024;
static mut FB_INFO: (u32, u32) = (1280, 720);

pub fn init(total_ram: u64, fb_w: u32, fb_h: u32) {
    unsafe {
        TOTAL_RAM_BYTES = total_ram;
        FB_INFO = (fb_w, fb_h);
        CWD = Some(String::from("/home/nixa"));
        NODES = Some(Vec::new());
    }

    // Create Linux-like filesystem hierarchy
    let dirs = [
        "/",
        "/bin",
        "/dev",
        "/etc",
        "/home",
        "/home/nixa",
        "/home/nixa/Documents",
        "/home/nixa/Pictures",
        "/proc",
        "/sys",
        "/sys/kernel",
        "/tmp",
        "/usr",
        "/usr/share",
        "/var",
        "/var/log",
    ];
    for d in dirs {
        add_dir(d);
    }

    // System files
    let _ = write_file(
        "/etc/os-release",
        b"NAME=\"NixaOS\"\n\
PRETTY_NAME=\"NixaOS 1.0 Aurora (ARM64)\"\n\
ID=nixa\n\
ID_LIKE=linux\n\
VERSION=\"1.0.0\"\n\
VERSION_CODENAME=aurora\n\
HOME_URL=\"https://nixa.os\"\n\
ARCH=aarch64\n",
    );
    let _ = write_file("/etc/hostname", b"nixa-arm64\n");
    let _ = write_file(
        "/etc/motd",
        b"Welcome to NixaOS 1.0 Aurora - Built from scratch in Rust + C\n\
Type 'help' for commands, 'neofetch' for system overview.\n",
    );
    let _ = write_file(
        "/etc/passwd",
        b"root:x:0:0:root:/root:/bin/nixa-sh\n\
nixa:x:1000:1000:Nixa User:/home/nixa:/bin/nixa-sh\n",
    );

    // Home files
    let _ = write_file(
        "/home/nixa/README.txt",
        b"NixaOS 1.0 Aurora\n\
=================\n\n\
Merhaba! Bu isletim sistemi sifirdan Rust ve C ile yazilmistir.\n\n\
Ozellikler:\n\
- Bare-metal ARM64 Rust cekirdegi (aarch64-unknown-none)\n\
- C ile yazilmis gercek zamanli 3-pass Gaussian blur & glassmorphism motoru\n\
- Canli animasyonlu prosedurel Aurora duvar kagidi (4 tema)\n\
- VirtIO-Tablet fare ve VirtIO-Keyboard suruculeri\n\
- Linux benzeri VFS (/etc, /proc, /sys, /home/nixa, /var/log)\n\
- ARM64 svc #0 sistem cagri arayuzu (syscall)\n\
- nixa-sh kabugu, Dosya Yoneticisi, Not Defteri, Sistem Izleyici, Ayarlar\n",
    );
    let _ = write_file(
        "/home/nixa/notes.txt",
        b"Yapilacaklar:\n\
- Ayarlar uygulamasindan farkli duvar kagitlarini dene\n\
- Terminalde 'neofetch' ve 'ps' calistir\n\
- Blur yogunlugunu degistirip cam efektini izle\n\
- Masaustune sag tiklayarak hizli menuyu ac\n",
    );
    let _ = write_file(
        "/home/nixa/Documents/kernel_notes.md",
        b"# NixaOS Architecture\n\n\
1. Bootloader (boot/): Pure Rust UEFI (aarch64-unknown-uefi)\n\
2. Kernel (kernel/): Bare-metal ARM64 Rust + freestanding C\n\
3. Graphics (kernel/c/): 3-pass box blur, SDF glass panels, aurora shader\n\
4. Input: PCIe ECAM + VirtIO-PCI Modern Tablet & Keyboard\n\
5. Syscalls: ARM64 SVC #0 Linux-compatible syscall numbers\n",
    );
    let _ = write_file("/home/nixa/Pictures/aurora.meta", b"preset=0\nname=Aurora Cyan\n");
    let _ = write_file("/home/nixa/Pictures/sunset.meta", b"preset=2\nname=Cyber Sunset\n");

    // Placeholder /bin entries for realism
    for cmd in ["nixa-sh", "ls", "cat", "ps", "free", "uname", "neofetch", "dmesg"] {
        let p = format!("/bin/{}", cmd);
        let _ = write_file(&p, b"#!/nixa/builtin\n");
        set_mode(&p, 0o755);
    }

    // Dynamic Linux-like /proc & /sys & /var/log files
    add_proc("/proc/version", "version");
    add_proc("/proc/cpuinfo", "cpuinfo");
    add_proc("/proc/meminfo", "meminfo");
    add_proc("/proc/uptime", "uptime");
    add_proc("/proc/mounts", "mounts");
    add_proc("/sys/kernel/ostype", "ostype");
    add_proc("/sys/kernel/osrelease", "osrelease");
    add_proc("/var/log/dmesg", "dmesg");
}

fn add_dir(path: &str) {
    unsafe {
        if let Some(nodes) = NODES.as_mut() {
            if !nodes.iter().any(|n| n.path == path) {
                nodes.push(FsNode {
                    path: String::from(path),
                    mode: 0o755,
                    owner: if path.starts_with("/home/nixa") { "nixa" } else { "root" },
                    kind: NodeKind::Dir,
                });
            }
        }
    }
}

fn add_proc(path: &str, key: &'static str) {
    unsafe {
        if let Some(nodes) = NODES.as_mut() {
            nodes.push(FsNode {
                path: String::from(path),
                mode: 0o444,
                owner: "root",
                kind: NodeKind::ProcDynamic(key),
            });
        }
    }
}

fn set_mode(path: &str, mode: u16) {
    unsafe {
        if let Some(nodes) = NODES.as_mut() {
            if let Some(n) = nodes.iter_mut().find(|n| n.path == path) {
                n.mode = mode;
            }
        }
    }
}

pub fn cwd() -> String {
    unsafe {
        CWD.clone().unwrap_or_else(|| String::from("/"))
    }
}

pub fn set_cwd(path: &str) -> Result<String, &'static str> {
    let norm = normalize_path(path);
    if is_dir(&norm) {
        unsafe { CWD = Some(norm.clone()) };
        Ok(norm)
    } else if exists(&norm) {
        Err("Not a directory")
    } else {
        Err("No such file or directory")
    }
}

pub fn normalize_path(input: &str) -> String {
    let raw = if input.starts_with('/') {
        input.to_string()
    } else if input == "~" {
        String::from("/home/nixa")
    } else if let Some(rest) = input.strip_prefix("~/") {
        format!("/home/nixa/{}", rest)
    } else {
        let cur = cwd();
        if cur == "/" {
            format!("/{}", input)
        } else {
            format!("{}/{}", cur, input)
        }
    };

    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    if parts.is_empty() {
        String::from("/")
    } else {
        let mut out = String::new();
        for p in parts {
            out.push('/');
            out.push_str(p);
        }
        out
    }
}

pub fn exists(path: &str) -> bool {
    let norm = normalize_path(path);
    unsafe {
        NODES
            .as_ref()
            .map(|ns| ns.iter().any(|n| n.path == norm))
            .unwrap_or(false)
    }
}

pub fn is_dir(path: &str) -> bool {
    let norm = normalize_path(path);
    unsafe {
        NODES
            .as_ref()
            .and_then(|ns| ns.iter().find(|n| n.path == norm))
            .map(|n| matches!(n.kind, NodeKind::Dir))
            .unwrap_or(false)
    }
}

pub fn mkdir(path: &str) -> Result<(), &'static str> {
    let norm = normalize_path(path);
    if exists(&norm) {
        return Err("File exists");
    }
    let parent = parent_of(&norm);
    if !is_dir(&parent) {
        return Err("Parent directory does not exist");
    }
    add_dir(&norm);
    Ok(())
}

pub fn write_file(path: &str, data: &[u8]) -> Result<(), &'static str> {
    let norm = normalize_path(path);
    let parent = parent_of(&norm);
    if !is_dir(&parent) {
        return Err("Parent directory does not exist");
    }
    unsafe {
        if let Some(nodes) = NODES.as_mut() {
            if let Some(n) = nodes.iter_mut().find(|n| n.path == norm) {
                match &mut n.kind {
                    NodeKind::File(buf) => {
                        buf.clear();
                        buf.extend_from_slice(data);
                        return Ok(());
                    }
                    NodeKind::Dir => return Err("Is a directory"),
                    NodeKind::ProcDynamic(_) => return Err("Read-only filesystem"),
                }
            }
            nodes.push(FsNode {
                path: norm,
                mode: 0o644,
                owner: "nixa",
                kind: NodeKind::File(data.to_vec()),
            });
            Ok(())
        } else {
            Err("VFS not initialized")
        }
    }
}

pub fn remove(path: &str) -> Result<(), &'static str> {
    let norm = normalize_path(path);
    if norm == "/" {
        return Err("Cannot remove root");
    }
    if norm.starts_with("/proc") || norm.starts_with("/sys") {
        return Err("Read-only filesystem");
    }
    unsafe {
        if let Some(nodes) = NODES.as_mut() {
            if let Some(idx) = nodes.iter().position(|n| n.path == norm) {
                if matches!(nodes[idx].kind, NodeKind::Dir) {
                    let prefix = format!("{}/", norm);
                    if nodes.iter().any(|n| n.path.starts_with(&prefix)) {
                        return Err("Directory not empty");
                    }
                }
                nodes.remove(idx);
                return Ok(());
            }
        }
    }
    Err("No such file or directory")
}

pub fn read_file(path: &str) -> Result<Vec<u8>, &'static str> {
    let norm = normalize_path(path);
    unsafe {
        let Some(nodes) = NODES.as_ref() else {
            return Err("VFS not initialized");
        };
        let Some(n) = nodes.iter().find(|n| n.path == norm) else {
            return Err("No such file or directory");
        };
        match &n.kind {
            NodeKind::Dir => Err("Is a directory"),
            NodeKind::File(buf) => Ok(buf.clone()),
            NodeKind::ProcDynamic(key) => Ok(render_dynamic(key).into_bytes()),
        }
    }
}

fn render_dynamic(key: &str) -> String {
    let up_s = crate::arch::now_ms() / 1000;
    let (used_b, heap_b, allocs) = crate::alloc::stats();
    let total_kb = unsafe { TOTAL_RAM_BYTES / 1024 };
    let used_kb = used_b as u64 / 1024;
    let free_kb = total_kb.saturating_sub(used_kb);
    let (fw, fh) = unsafe { FB_INFO };

    match key {
        "version" => format!(
            "NixaOS version 1.0.0-aurora (rustc 1.100 + clang 23) #1 SMP PREEMPT ARM64 EL{}\n",
            crate::arch::current_el()
        ),
        "ostype" => String::from("NixaOS\n"),
        "osrelease" => String::from("1.0.0-aurora\n"),
        "cpuinfo" => format!(
            "processor\t: 0\n\
model name\t: ARM64 Virtual Processor (QEMU HVF)\n\
architecture\t: aarch64\n\
features\t: fp asimd neon crc32\n\
timer_freq_hz\t: {}\n\
display_mode\t: {}x{}x32 GOP\n",
            crate::arch::timer_freq(),
            fw,
            fh
        ),
        "meminfo" => format!(
            "MemTotal:\t{} kB\n\
MemFree:\t{} kB\n\
KernelHeap:\t{} / {} kB\n\
AllocOps:\t{}\n",
            total_kb,
            free_kb,
            used_kb,
            heap_b / 1024,
            allocs
        ),
        "uptime" => {
            let ms = crate::arch::now_ms();
            format!("{}.{:02} {}.{:02}\n", up_s, (ms % 1000) / 10, up_s, (ms % 1000) / 10)
        }
        "mounts" => String::from(
            "nixafs / nixafs rw,relatime 0 0\n\
proc /proc proc ro,nosuid,nodev 0 0\n\
sysfs /sys sysfs ro,nosuid,nodev 0 0\n\
tmpfs /tmp tmpfs rw 0 0\n",
        ),
        "dmesg" => String::from_utf8_lossy(crate::arch::dmesg_bytes()).into_owned(),
        _ => String::new(),
    }
}

pub fn parent_of(norm: &str) -> String {
    if norm == "/" {
        return String::from("/");
    }
    match norm.rfind('/') {
        Some(0) | None => String::from("/"),
        Some(i) => norm[..i].to_string(),
    }
}

pub fn basename_of(norm: &str) -> &str {
    if norm == "/" {
        return "/";
    }
    match norm.rfind('/') {
        Some(i) => &norm[i + 1..],
        None => norm,
    }
}

#[derive(Clone)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: usize,
    pub mode: u16,
    pub owner: &'static str,
}

pub fn list_dir(path: &str) -> Result<Vec<DirEntry>, &'static str> {
    let norm = normalize_path(path);
    if !is_dir(&norm) {
        return Err("Not a directory");
    }
    let prefix = if norm == "/" {
        String::from("/")
    } else {
        format!("{}/", norm)
    };
    let mut entries = Vec::new();
    unsafe {
        if let Some(nodes) = NODES.as_ref() {
            for n in nodes.iter() {
                if n.path == norm {
                    continue;
                }
                if let Some(rest) = n.path.strip_prefix(&prefix) {
                    if !rest.contains('/') && !rest.is_empty() {
                        let size = match &n.kind {
                            NodeKind::Dir => 4096,
                            NodeKind::File(b) => b.len(),
                            NodeKind::ProcDynamic(k) => render_dynamic(k).len(),
                        };
                        entries.push(DirEntry {
                            name: String::from(rest),
                            path: n.path.clone(),
                            is_dir: matches!(n.kind, NodeKind::Dir),
                            size,
                            mode: n.mode,
                            owner: n.owner,
                        });
                    }
                }
            }
        }
    }
    entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => core::cmp::Ordering::Less,
        (false, true) => core::cmp::Ordering::Greater,
        _ => a.name.cmp(&b.name),
    });
    Ok(entries)
}

pub fn total_ram_bytes() -> u64 {
    unsafe { TOTAL_RAM_BYTES }
}
