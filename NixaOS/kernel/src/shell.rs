extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fs;
use crate::task;

#[derive(Clone)]
pub struct TermLine {
    pub text: String,
    pub color: u32,
}

pub enum ShellAction {
    None,
    Clear,
    SetWallpaper(i32),
    ToggleBlur,
    OpenApp(&'static str),
    Reboot,
    Poweroff,
}

pub struct Shell {
    pub lines: Vec<TermLine>,
    pub input: String,
    pub history: Vec<String>,
    pub hist_idx: Option<usize>,
    pub scroll: usize,
    pub screen_w: u32,
    pub screen_h: u32,
}

impl Shell {
    pub fn new(screen_w: u32, screen_h: u32) -> Self {
        let mut sh = Self {
            lines: Vec::new(),
            input: String::new(),
            history: Vec::new(),
            hist_idx: None,
            scroll: 0,
            screen_w,
            screen_h,
        };
        sh.push_color("NixaOS 1.0 Aurora  ·  ARM64 Rust + C", 0x94A3B8);
        sh.push_color("'help' yazarak komutları görebilirsiniz.", 0x64748B);
        sh.push("");
        sh.run_command("neofetch");
        sh
    }

    pub fn push(&mut self, s: &str) {
        self.push_color(s, 0xE6EEF8);
    }

    pub fn push_color(&mut self, s: &str, color: u32) {
        for line in s.split('\n') {
            self.lines.push(TermLine {
                text: String::from(line),
                color,
            });
        }
        if self.lines.len() > 260 {
            let drain = self.lines.len() - 260;
            self.lines.drain(0..drain);
        }
        self.scroll = 0;
    }

    pub fn prompt(&self) -> String {
        let cwd = fs::cwd();
        let short = if cwd == "/home/nixa" {
            String::from("~")
        } else if let Some(rest) = cwd.strip_prefix("/home/nixa/") {
            format!("~/{}", rest)
        } else {
            cwd
        };
        format!("nixa@nixa-arm64:{} $ ", short)
    }

    pub fn history_up(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let idx = match self.hist_idx {
            None => self.history.len() - 1,
            Some(0) => 0,
            Some(i) => i - 1,
        };
        self.hist_idx = Some(idx);
        self.input = self.history[idx].clone();
    }

    pub fn history_down(&mut self) {
        let Some(idx) = self.hist_idx else { return };
        if idx + 1 >= self.history.len() {
            self.hist_idx = None;
            self.input.clear();
        } else {
            self.hist_idx = Some(idx + 1);
            self.input = self.history[idx + 1].clone();
        }
    }

    pub fn submit(&mut self) -> ShellAction {
        let cmd = self.input.trim().to_string();
        let prompt_line = format!("{}{}", self.prompt(), self.input);
        self.push_color(&prompt_line, 0x7FE3FF);
        self.input.clear();
        self.hist_idx = None;
        if cmd.is_empty() {
            return ShellAction::None;
        }
        self.history.push(cmd.clone());
        if self.history.len() > 64 {
            self.history.remove(0);
        }
        self.run_command(&cmd)
    }

    pub fn run_command(&mut self, line: &str) -> ShellAction {
        let mut parts = line.split_whitespace();
        let Some(cmd) = parts.next() else {
            return ShellAction::None;
        };
        let args: Vec<&str> = parts.collect();

        match cmd {
            "help" => {
                self.push_color("NixaOS nixa-sh Komutlari:", 0x5CE1E6);
                self.push("  ls, ll [yol]       Dizin icerigini listele");
                self.push("  cd [yol]           Dizin degistir");
                self.push("  pwd                Calisma dizinini goster");
                self.push("  cat <dosya>        Dosya icerigini oku");
                self.push("  echo <metin>       Ekrana yazdir");
                self.push("  write <d> <metin>  Dosyaya metin yaz");
                self.push("  touch <dosya>      Bos dosya olustur");
                self.push("  mkdir <dizin>      Klasor olustur");
                self.push("  rm <hedef>         Dosya veya bos klasor sil");
                self.push("  neofetch / fetch   Sistem ozeti & ASCII logo");
                self.push("  uname [-a]         Cekirdek bilgisi");
                self.push("  ps / free / uptime Surec, bellek, calisma suresi");
                self.push("  dmesg              Cekirdek baslangic loglari");
                self.push("  syscall            ARM64 svc #0 sistem cagri testi");
                self.push("  wallpaper <0-3>    Duvar kagidi temasini degistir");
                self.push("  blur               Blur efektini ac/kapat");
                self.push("  open <uygulama>    files|edit|monitor|settings");
                self.push("  clear / reboot / poweroff");
            }
            "clear" => {
                self.lines.clear();
                return ShellAction::Clear;
            }
            "pwd" => {
                let cwd = fs::cwd();
                self.push(&cwd);
            }
            "whoami" => self.push("nixa"),
            "hostname" => self.push("nixa-arm64"),
            "id" => self.push("uid=1000(nixa) gid=1000(nixa) groups=1000(nixa),27(sudo)"),
            "uname" => {
                if args.first() == Some(&"-a") {
                    self.push("NixaOS nixa-arm64 1.0.0-aurora #1 SMP PREEMPT aarch64 Rust+C");
                } else {
                    self.push("NixaOS");
                }
            }
            "cd" => {
                let target = args.first().copied().unwrap_or("/home/nixa");
                if let Err(e) = fs::set_cwd(target) {
                    self.push_color(&format!("cd: {}: {}", target, e), 0xFF7B8A);
                }
            }
            "ls" | "ll" => {
                let long = cmd == "ll" || args.contains(&"-l") || args.contains(&"-la");
                let target = args.iter().find(|a| !a.starts_with('-')).copied().unwrap_or(".");
                match fs::list_dir(target) {
                    Ok(entries) => {
                        if entries.is_empty() {
                            self.push_color("(bos)", 0x7A8FA6);
                        } else if long {
                            for e in entries {
                                let kind = if e.is_dir { 'd' } else { '-' };
                                let mode = format!(
                                    "{}{:o} {:>4} {:>6} {}",
                                    kind, e.mode, e.owner, e.size, e.name
                                );
                                self.push_color(&mode, if e.is_dir { 0x67D5FF } else { 0xE6EEF8 });
                            }
                        } else {
                            let mut row = String::new();
                            for e in entries {
                                let item = if e.is_dir {
                                    format!("{}/  ", e.name)
                                } else {
                                    format!("{}  ", e.name)
                                };
                                row.push_str(&item);
                            }
                            self.push_color(&row, 0xA8F0FF);
                        }
                    }
                    Err(e) => self.push_color(&format!("ls: {}: {}", target, e), 0xFF7B8A),
                }
            }
            "cat" => {
                let Some(path) = args.first() else {
                    self.push_color("kullanim: cat <dosya>", 0xFFC86B);
                    return ShellAction::None;
                };
                match fs::read_file(path) {
                    Ok(bytes) => {
                        let s = String::from_utf8_lossy(&bytes);
                        self.push(s.trim_end_matches('\n'));
                    }
                    Err(e) => self.push_color(&format!("cat: {}: {}", path, e), 0xFF7B8A),
                }
            }
            "echo" => {
                let msg = args.join(" ");
                self.push(&msg);
            }
            "write" => {
                if args.len() < 2 {
                    self.push_color("kullanim: write <dosya> <metin...>", 0xFFC86B);
                } else {
                    let path = args[0];
                    let content = format!("{}\n", args[1..].join(" "));
                    if let Err(e) = fs::write_file(path, content.as_bytes()) {
                        self.push_color(&format!("write: {}", e), 0xFF7B8A);
                    } else {
                        self.push_color(&format!("Kaydedildi: {}", path), 0x5CE6A0);
                    }
                }
            }
            "touch" => {
                if let Some(p) = args.first() {
                    if let Err(e) = fs::write_file(p, b"") {
                        self.push_color(&format!("touch: {}", e), 0xFF7B8A);
                    }
                }
            }
            "mkdir" => {
                if let Some(p) = args.first() {
                    if let Err(e) = fs::mkdir(p) {
                        self.push_color(&format!("mkdir: {}", e), 0xFF7B8A);
                    }
                }
            }
            "rm" => {
                if let Some(p) = args.first() {
                    if let Err(e) = fs::remove(p) {
                        self.push_color(&format!("rm: {}", e), 0xFF7B8A);
                    }
                }
            }
            "ps" => {
                self.push_color("  PID  PPID  USER   STAT  MEM(KB)  CPU%  COMMAND", 0x5CE1E6);
                for t in task::list() {
                    self.push(&format!(
                        "{:>5} {:>5}  {:<5}  {:<4}  {:>7}  {:>3}%  {}",
                        t.pid,
                        t.ppid,
                        t.user,
                        t.state.as_str(),
                        t.mem_kb,
                        t.cpu_pct,
                        t.name
                    ));
                }
            }
            "free" => {
                let total_mb = fs::total_ram_bytes() / (1024 * 1024);
                let (used_b, heap_b, _) = crate::alloc::stats();
                let used_mb = (used_b / (1024 * 1024)).max(1);
                let heap_mb = heap_b / (1024 * 1024);
                self.push_color("              total     used     free     heap", 0x5CE1E6);
                self.push(&format!(
                    "Mem (MiB):   {:>6}   {:>6}   {:>6}   {:>6}",
                    total_mb,
                    used_mb,
                    total_mb.saturating_sub(used_mb as u64),
                    heap_mb
                ));
            }
            "uptime" => {
                let s = crate::arch::now_ms() / 1000;
                self.push(&format!("up {}m {:02}s  (EL{} ARM64)", s / 60, s % 60, crate::arch::current_el()));
            }
            "date" => {
                let s = crate::arch::now_ms() / 1000;
                let hh = (18 + s / 3600) % 24;
                let mm = (30 + (s / 60)) % 60;
                let ss = s % 60;
                self.push(&format!("Cmt 19 Ara 2026 {:02}:{:02}:{:02} +03", hh, mm, ss));
            }
            "dmesg" => {
                let s = String::from_utf8_lossy(crate::arch::dmesg_bytes()).into_owned();
                let lines: Vec<&str> = s.lines().collect();
                let start = lines.len().saturating_sub(18);
                for l in &lines[start..] {
                    self.push_color(l, 0xA8C4DC);
                }
            }
            "syscall" => {
                let pid = crate::arch::syscall6(crate::syscall::SYS_GETPID, 0, 0, 0, 0, 0, 0);
                let uid = crate::arch::syscall6(crate::syscall::SYS_GETUID, 0, 0, 0, 0, 0, 0);
                let up = crate::arch::syscall6(crate::syscall::SYS_SYSINFO, 0, 0, 0, 0, 0, 0);
                self.push_color("ARM64 SVC #0 syscall testi basarili!", 0x5CE6A0);
                self.push(&format!(
                    "  getpid()={}  getuid()={}  sysinfo_uptime={}s  toplam={}",
                    pid,
                    uid,
                    up,
                    crate::syscall::count()
                ));
            }
            "neofetch" | "fetch" => {
                let total_mb = fs::total_ram_bytes() / (1024 * 1024);
                let (used_b, _, _) = crate::alloc::stats();
                let used_mb = (used_b / (1024 * 1024)).max(1);
                let s = crate::arch::now_ms() / 1000;
                self.push_color("   _  _ _          ___  ___  ", 0x5CE1E6);
                self.push_color("  | \\| (_)_ ____ _/ _ \\/ __|  nixa@nixa-arm64", 0x6BD5FF);
                self.push_color("  | .` | \\ \\ / _` | (_) \\__ \\  ---------------", 0x8D9BFF);
                self.push(&format!("  |_|\\_|_/_\\_\\__,_|\\___/|___/  OS: NixaOS 1.0 Aurora"));
                self.push(&format!("                               Kernel: Rust+C EL{} aarch64", crate::arch::current_el()));
                self.push(&format!("  UI: Frosted Glass Blur       Res: {}x{} GOP", self.screen_w, self.screen_h));
                self.push(&format!("  Shell: nixa-sh (Linux-like)  Up: {}m {:02}s", s / 60, s % 60));
                self.push(&format!("  Syscall: ARM64 SVC #0        Mem: {} / {} MiB", used_mb, total_mb));
            }
            "wallpaper" | "theme" => {
                if let Some(id_s) = args.first() {
                    if let Ok(id) = id_s.parse::<i32>() {
                        let clamped = id.rem_euclid(4);
                        self.push_color(&format!("Duvar kagidi degistirildi: #{}", clamped), 0x5CE6A0);
                        return ShellAction::SetWallpaper(clamped);
                    }
                }
                self.push("0=Aurora  1=Midnight Wave  2=Cyber Sunset  3=Emerald Mist");
            }
            "blur" => return ShellAction::ToggleBlur,
            "open" => {
                if let Some(app) = args.first() {
                    match *app {
                        "files" => return ShellAction::OpenApp("files"),
                        "edit" | "notes" => return ShellAction::OpenApp("edit"),
                        "monitor" => return ShellAction::OpenApp("monitor"),
                        "settings" => return ShellAction::OpenApp("settings"),
                        "about" => return ShellAction::OpenApp("about"),
                        _ => self.push_color("uygulamalar: files, edit, monitor, settings, about", 0xFFC86B),
                    }
                }
            }
            "reboot" => return ShellAction::Reboot,
            "poweroff" | "shutdown" => return ShellAction::Poweroff,
            _ => {
                self.push_color(
                    &format!("nixa-sh: {}: komut bulunamadi ('help' yazin)", cmd),
                    0xFF7B8A,
                );
            }
        }
        ShellAction::None
    }
}
