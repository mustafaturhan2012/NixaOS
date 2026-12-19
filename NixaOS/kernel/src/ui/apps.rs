extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::fs;
use crate::gfx::draw::{
    draw_circle, draw_file_mini, draw_folder_mini, draw_line, draw_nixa_logo, draw_text,
    draw_text_centered, draw_text_scaled, text_width,
};
use crate::gfx::wallpaper::{theme_accent, theme_name};
use crate::gfx::Canvas;
use crate::shell::{Shell, ShellAction};
use crate::task;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AppId {
    Terminal,
    Files,
    Editor,
    Monitor,
    Settings,
    About,
}

impl AppId {
    pub fn title(&self) -> &'static str {
        match self {
            AppId::Terminal => "nixa-sh  —  Terminal",
            AppId::Files => "Nixa Files  —  Dosya Yöneticisi",
            AppId::Editor => "Nixa Edit  —  Not Defteri",
            AppId::Monitor => "Nixa Monitor  —  Sistem İzleyici",
            AppId::Settings => "Nixa Settings  —  Ayarlar",
            AppId::About => "NixaOS Hakkında",
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            AppId::Terminal => "Terminal",
            AppId::Files => "Dosyalar",
            AppId::Editor => "Notlar",
            AppId::Monitor => "İzleyici",
            AppId::Settings => "Ayarlar",
            AppId::About => "Hakkında",
        }
    }
}

pub struct FilesState {
    pub current_dir: String,
    pub preview_path: String,
    pub preview_text: String,
    pub scroll: usize,
}

impl FilesState {
    pub fn new() -> Self {
        let mut s = Self {
            current_dir: String::from("/home/nixa"),
            preview_path: String::from("/home/nixa/README.txt"),
            preview_text: String::new(),
            scroll: 0,
        };
        s.load_preview("/home/nixa/README.txt");
        s
    }

    pub fn load_preview(&mut self, path: &str) {
        self.preview_path = String::from(path);
        match fs::read_file(path) {
            Ok(bytes) => {
                self.preview_text = String::from_utf8_lossy(&bytes).into_owned();
            }
            Err(e) => {
                self.preview_text = format!("Okunamadi: {}", e);
            }
        }
    }
}

pub struct EditorState {
    pub file_path: String,
    pub text: String,
    pub saved_flash: f32,
}

impl EditorState {
    pub fn new() -> Self {
        let initial = fs::read_file("/home/nixa/notes.txt")
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_else(|_| String::from("NixaOS Notlarim\n"));
        Self {
            file_path: String::from("/home/nixa/notes.txt"),
            text: initial,
            saved_flash: 0.0,
        }
    }

    pub fn save(&mut self) {
        let _ = fs::write_file(&self.file_path, self.text.as_bytes());
        self.saved_flash = 1.6;
    }
}

pub struct MonitorState {
    pub cpu_hist: [u8; 48],
    pub fps_hist: [u8; 48],
    pub cursor: usize,
    pub accum: f32,
}

impl MonitorState {
    pub fn new() -> Self {
        Self {
            cpu_hist: [14; 48],
            fps_hist: [55; 48],
            cursor: 0,
            accum: 0.0,
        }
    }

    pub fn push_sample(&mut self, dt: f32, cpu: u32, fps: u32) {
        self.accum += dt;
        if self.accum >= 0.25 {
            self.accum = 0.0;
            self.cpu_hist[self.cursor] = cpu.min(100) as u8;
            self.fps_hist[self.cursor] = fps.min(90) as u8;
            self.cursor = (self.cursor + 1) % self.cpu_hist.len();
        }
    }
}

pub struct DesktopPrefs {
    pub wallpaper: i32,
    pub blur_on: bool,
    pub blur_radius: i32,
    pub glass_alpha: i32,
    pub anim_speed: f32,
}

impl DesktopPrefs {
    pub fn new() -> Self {
        Self {
            wallpaper: 0,
            blur_on: true,
            blur_radius: 8,
            glass_alpha: 175,
            anim_speed: 1.0,
        }
    }
}

pub enum UiEffect {
    None,
    OpenApp(AppId),
    Reboot,
    Poweroff,
}

pub fn render_terminal(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    shell: &Shell,
    accent: u32,
    focused: bool,
    t: f32,
) {
    // Clean KDE Konsole dark translucent surface
    c.fill_rect_alpha(x + 6, y + 4, w - 12, h - 10, 0x16191D, 155);

    let inner_x = x + 18;
    let inner_y = y + 14;
    let line_h = 19;
    let max_lines = ((h - 52) / line_h).max(1) as usize;
    let max_cols = ((w - 40) / 8).max(12) as usize;

    let total = shell.lines.len();
    let start = total.saturating_sub(max_lines);
    let mut cy = inner_y;

    for line in &shell.lines[start..] {
        let shown: String = line.text.chars().take(max_cols).collect();
        draw_text(c, inner_x, cy, &shown, line.color, 245);
        cy += line_h;
    }

    // Active prompt line
    let prompt = shell.prompt();
    draw_text(c, inner_x, cy, &prompt, accent, 255);
    let px = inner_x + text_width(&prompt, 1);
    let avail = max_cols.saturating_sub(prompt.chars().count());
    let inp: String = shell.input.chars().rev().take(avail).collect::<Vec<_>>().into_iter().rev().collect();
    draw_text(c, px, cy, &inp, 0xFFFFFF, 255);

    // Smooth blinking cursor block
    let blink = focused && ((t * 2.2) as i32 % 2 == 0);
    if blink {
        let cur_x = px + text_width(&inp, 1) + 1;
        c.round_rect(cur_x, cy + 1, 8, 13, 2, accent, 230);
    }
}

pub fn render_files(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    st: &FilesState,
    accent: u32,
    mx: i32,
    my: i32,
    clicked: bool,
    out: &mut FilesState,
) {
    // Top breadcrumb bar
    c.round_rect(x + 10, y + 6, w - 20, 32, 9, 0x0B1224, 150);
    let up_hover = mx >= x + 16 && mx <= x + 80 && my >= y + 10 && my <= y + 34;
    c.round_rect(x + 16, y + 10, 64, 24, 7, if up_hover { accent } else { 0x1E293B }, if up_hover { 170 } else { 200 });
    draw_text_centered(c, x + 48, y + 14, "← Üst", 0xFFFFFF, 250, 1);
    if clicked && up_hover {
        let parent = fs::parent_of(&st.current_dir);
        out.current_dir = parent;
    }

    draw_text(c, x + 94, y + 14, &st.current_dir, accent, 255);

    // Quick sidebar places
    let side_w = 132;
    c.round_rect(x + 10, y + 46, side_w, h - 56, 10, 0x090F20, 125);
    let places = [
        ("Ev (~)", "/home/nixa"),
        ("Belgeler", "/home/nixa/Documents"),
        ("Sistem /etc", "/etc"),
        ("Süreç /proc", "/proc"),
        ("Çekirdek /sys", "/sys"),
        ("Log /var/log", "/var/log"),
        ("Kök (/)", "/"),
    ];
    for (i, (label, path)) in places.iter().enumerate() {
        let py = y + 54 + (i as i32) * 30;
        let active = st.current_dir == *path;
        let hov = mx >= x + 16 && mx <= x + side_w && my >= py && my <= py + 24;
        if active || hov {
            c.round_rect(
                x + 16,
                py,
                side_w - 12,
                24,
                7,
                if active { accent } else { 0xFFFFFF },
                if active { 65 } else { 26 },
            );
        }
        draw_text(c, x + 26, py + 4, label, if active { 0xFFFFFF } else { 0xC8D8EA }, 250);
        if clicked && hov {
            out.current_dir = String::from(*path);
        }
    }

    // Center list pane
    let list_x = x + side_w + 20;
    let list_w = ((w - side_w - 40) * 52) / 100;
    c.round_rect(list_x, y + 46, list_w, h - 56, 10, 0x090F20, 125);
    let entries = fs::list_dir(&st.current_dir).unwrap_or_default();
    let max_rows = ((h - 76) / 26).max(1) as usize;
    for (i, entry) in entries.iter().take(max_rows).enumerate() {
        let ry = y + 54 + (i as i32) * 26;
        let hov = mx >= list_x + 6 && mx <= list_x + list_w - 6 && my >= ry && my <= ry + 22;
        let sel = st.preview_path == entry.path;
        if hov || sel {
            c.round_rect(
                list_x + 6,
                ry,
                list_w - 12,
                22,
                6,
                if sel { accent } else { 0xFFFFFF },
                if sel { 55 } else { 24 },
            );
        }
        if entry.is_dir {
            draw_folder_mini(c, list_x + 12, ry + 4, accent);
        } else {
            draw_file_mini(c, list_x + 12, ry + 3, 0xD0E4F7);
        }
        let name: String = entry.name.chars().take(18).collect();
        draw_text(c, list_x + 36, ry + 3, &name, if entry.is_dir { 0xB8F0FF } else { 0xE6EEF8 }, 250);
        if clicked && hov {
            if entry.is_dir {
                out.current_dir = entry.path.clone();
            } else {
                out.load_preview(&entry.path);
            }
        }
    }

    // Right preview pane
    let prev_x = list_x + list_w + 10;
    let prev_w = (x + w - 10) - prev_x;
    if prev_w > 80 {
        c.round_rect(prev_x, y + 46, prev_w, h - 56, 10, 0x070C1A, 145);
        let bname = fs::basename_of(&st.preview_path);
        draw_text(c, prev_x + 12, y + 54, bname, accent, 255);
        c.fill_rect_alpha(prev_x + 10, y + 74, prev_w - 20, 1, 0xFFFFFF, 40);
        let pcols = ((prev_w - 24) / 8).max(8) as usize;
        let prows = ((h - 94) / 17).max(1) as usize;
        let mut row_i = 0usize;
        for line in st.preview_text.lines() {
            if row_i >= prows {
                break;
            }
            if line.is_empty() {
                row_i += 1;
                continue;
            }
            let chars: Vec<char> = line.chars().collect();
            let mut pos = 0usize;
            while pos < chars.len() && row_i < prows {
                let end = (pos + pcols).min(chars.len());
                let chunk: String = chars[pos..end].iter().collect();
                draw_text(c, prev_x + 12, y + 82 + (row_i as i32) * 17, &chunk, 0xD8E6F4, 240);
                pos = end;
                row_i += 1;
            }
        }
    }
}

pub fn render_editor(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    ed: &mut EditorState,
    accent: u32,
    mx: i32,
    my: i32,
    clicked: bool,
    focused: bool,
    t: f32,
) {
    // Toolbar
    c.round_rect(x + 10, y + 6, w - 20, 32, 7, 0x232629, 210);
    draw_text(c, x + 20, y + 14, &ed.file_path, 0xEFF0F1, 245);

    let save_x = x + w - 96;
    let save_hov = mx >= save_x && mx <= save_x + 76 && my >= y + 10 && my <= y + 34;
    let btn_col = if ed.saved_flash > 0.0 { 0x27AE60 } else if save_hov { accent } else { 0x31363B };
    c.round_rect(save_x, y + 10, 76, 24, 5, btn_col, 235);
    let label = if ed.saved_flash > 0.0 { "Kaydedildi" } else { "Kaydet" };
    draw_text_centered(c, save_x + 38, y + 14, label, 0xEFF0F1, 255, 1);
    if clicked && save_hov {
        ed.save();
    }

    // Text surface
    c.fill_rect_alpha(x + 10, y + 46, w - 20, h - 56, 0x16191D, 175);
    let cols = ((w - 44) / 8).max(16) as usize;
    let max_rows = ((h - 80) / 19).max(1) as usize;

    let mut cy = y + 58;
    let mut lines: Vec<&str> = ed.text.split('\n').collect();
    if lines.is_empty() {
        lines.push("");
    }
    let start = lines.len().saturating_sub(max_rows);
    for (idx, line) in lines[start..].iter().enumerate() {
        let ln = format!("{:>2}", start + idx + 1);
        draw_text(c, x + 18, cy, &ln, 0x5C728F, 210);
        let shown: String = line.chars().take(cols).collect();
        draw_text(c, x + 44, cy, &shown, 0xF0F6FF, 250);
        if focused && start + idx == lines.len() - 1 && ((t * 2.2) as i32 % 2 == 0) {
            let cx = x + 44 + text_width(&shown, 1) + 1;
            c.fill_rect_alpha(cx, cy + 1, 2, 14, accent, 255);
        }
        cy += 19;
    }
}

pub fn render_monitor(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    mon: &MonitorState,
    accent: u32,
    fps: u32,
) {
    let cpu = task::total_cpu_pct();
    let total_mb = fs::total_ram_bytes() / (1024 * 1024);
    let (used_b, heap_b, _) = crate::alloc::stats();
    let used_mb = (used_b / (1024 * 1024)).max(1) as u64;
    let heap_mb = (heap_b / (1024 * 1024)).max(1) as u64;

    // Top 3 stat cards
    let gap = 10;
    let card_w = (w - 20 - gap * 2) / 3;
    let cards = [
        ("CPU", format!("{}%", cpu), accent),
        ("BELLEK", format!("{}/{}M", used_mb, total_mb), 0xA855F7),
        ("KARE HIZI", format!("{} FPS", fps), 0x34D399),
    ];
    for (i, (lbl, val, col)) in cards.iter().enumerate() {
        let cx = x + 10 + (i as i32) * (card_w + gap);
        c.round_rect(cx, y + 6, card_w, 56, 10, 0x0A1122, 145);
        draw_text(c, cx + 12, y + 13, lbl, 0x8CA4BE, 230);
        draw_text_scaled(c, cx + 12, y + 32, val, *col, 255, 1);
    }

    // Live animated CPU sparkline chart
    let gx = x + 10;
    let gy = y + 72;
    let gw = w - 20;
    let gh = 92;
    c.round_rect(gx, gy, gw, gh, 10, 0x070C1A, 150);
    draw_text(c, gx + 12, gy + 8, "Canlı CPU & Kompozitör Yükü", 0x9BB4C8, 235);
    // Horizontal grid lines
    for i in 1..4 {
        let ly = gy + 26 + i * 16;
        c.fill_rect_alpha(gx + 10, ly, gw - 20, 1, 0xFFFFFF, 18);
    }
    let n = mon.cpu_hist.len();
    let plot_x = gx + 12;
    let plot_w = gw - 24;
    let plot_b = gy + gh - 12;
    let plot_h = 52;
    for i in 0..(n - 1) {
        let idx0 = (mon.cursor + i) % n;
        let idx1 = (mon.cursor + i + 1) % n;
        let x0 = plot_x + ((i as i32) * plot_w) / (n as i32 - 1);
        let x1 = plot_x + (((i + 1) as i32) * plot_w) / (n as i32 - 1);
        let y0 = plot_b - ((mon.cpu_hist[idx0] as i32) * plot_h) / 100;
        let y1 = plot_b - ((mon.cpu_hist[idx1] as i32) * plot_h) / 100;
        draw_line(c, x0, y0, x1, y1, accent, 240);
        draw_line(c, x0, y0 + 1, x1, y1 + 1, accent, 120);
        // Subtle vertical fill bar
        c.fill_rect_alpha(x0, y0 + 2, 2, (plot_b - y0).max(0), accent, 32);
    }

    // Memory usage bar
    let bar_y = gy + gh + 10;
    c.round_rect(gx, bar_y, gw, 26, 8, 0x0A1122, 145);
    let fill_pct = ((used_mb * 100) / heap_mb).clamp(8, 100) as i32;
    c.round_rect(gx + 4, bar_y + 4, ((gw - 8) * fill_pct) / 100, 18, 6, 0x8B5CF6, 175);
    draw_text(
        c,
        gx + 12,
        bar_y + 6,
        &format!("Heap: {}/{} MiB  •  Syscall: {}", used_mb, heap_mb, crate::syscall::count()),
        0xFFFFFF,
        245,
    );

    // Process list
    let py = bar_y + 36;
    let ph = (y + h - 10) - py;
    if ph > 50 {
        c.round_rect(gx, py, gw, ph, 10, 0x070C1A, 145);
        let max_cols = ((gw - 24) / 8).max(20) as usize;
        let hdr: String = "PID  SÜREÇ           ST    MEM   CPU".chars().take(max_cols).collect();
        draw_text(c, gx + 12, py + 8, &hdr, accent, 250);
        c.fill_rect_alpha(gx + 10, py + 26, gw - 20, 1, 0xFFFFFF, 35);
        let max_p = ((ph - 34) / 20).max(1) as usize;
        for (i, t) in task::list().iter().take(max_p).enumerate() {
            let short_name: String = t.name.chars().take(15).collect();
            let row: String = format!(
                "{:>3}  {:<15}  {}  {:>5}K  {:>2}%",
                t.pid,
                short_name,
                t.state.as_str(),
                t.mem_kb,
                t.cpu_pct
            )
            .chars()
            .take(max_cols)
            .collect();
            draw_text(c, gx + 12, py + 32 + (i as i32) * 20, &row, 0xDCE8F6, 240);
        }
    }
}

pub fn render_settings(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    prefs: &mut DesktopPrefs,
    mx: i32,
    my: i32,
    clicked: bool,
) -> UiEffect {
    let accent = theme_accent(prefs.wallpaper);
    let mut eff = UiEffect::None;

    draw_text(c, x + 18, y + 10, "Canlı Duvar Kağıdı Teması", 0xFFFFFF, 250);
    let gap = 10;
    let cw = (w - 36 - gap * 3) / 4;
    let themes = [
        (0, "Aurora", 0x0CE2F5, 0x8C3DF5),
        (1, "Midnight", 0x2478FF, 0x6A38F8),
        (2, "Sunset", 0xFF5A6E, 0xC82EF0),
        (3, "Emerald", 0x18E8A0, 0x1096E0),
    ];
    for (i, (id, name, c1, c2)) in themes.iter().enumerate() {
        let cx = x + 18 + (i as i32) * (cw + gap);
        let cy = y + 32;
        let sel = prefs.wallpaper == *id;
        let hov = mx >= cx && mx <= cx + cw && my >= cy && my <= cy + 64;
        if sel || hov {
            c.round_rect(cx - 2, cy - 2, cw + 4, 68, 12, if sel { accent } else { 0xFFFFFF }, if sel { 220 } else { 100 });
        }
        c.round_rect_vgrad(cx, cy, cw, 64, 10, *c1, *c2, 235);
        c.round_rect(cx + 4, cy + 40, cw - 8, 20, 6, 0x090F20, 165);
        draw_text_centered(c, cx + cw / 2, cy + 42, name, 0xFFFFFF, 250, 1);
        if clicked && hov {
            prefs.wallpaper = *id;
        }
    }

    // Blur & Glass controls card
    let sy = y + 114;
    c.round_rect(x + 14, sy, w - 28, 126, 12, 0x090F20, 145);

    // Row 1: Blur toggle
    draw_text(c, x + 28, sy + 16, "Gerçek Zamanlı Gaussian Blur (C Motoru)", 0xE6EEF8, 250);
    let tg_x = x + w - 84;
    let tg_y = sy + 12;
    let tg_hov = mx >= tg_x && mx <= tg_x + 56 && my >= tg_y && my <= tg_y + 24;
    c.round_rect(tg_x, tg_y, 56, 24, 12, if prefs.blur_on { accent } else { 0x334155 }, 235);
    let knob_x = if prefs.blur_on { tg_x + 44 } else { tg_x + 12 };
    draw_circle(c, knob_x, tg_y + 12, 9, 0xFFFFFF, 255);
    if clicked && tg_hov {
        prefs.blur_on = !prefs.blur_on;
    }

    // Row 2: Blur radius
    draw_text(c, x + 28, sy + 54, &format!("Blur Yoğunluğu:  {} px", prefs.blur_radius), 0xE6EEF8, 245);
    let minus_hov = mx >= x + w - 102 && mx <= x + w - 68 && my >= sy + 49 && my <= sy + 73;
    let plus_hov = mx >= x + w - 60 && mx <= x + w - 26 && my >= sy + 49 && my <= sy + 73;
    c.round_rect(x + w - 102, sy + 49, 34, 24, 7, if minus_hov { accent } else { 0x1E293B }, 220);
    c.round_rect(x + w - 60, sy + 49, 34, 24, 7, if plus_hov { accent } else { 0x1E293B }, 220);
    draw_text_centered(c, x + w - 85, sy + 53, "-", 0xFFFFFF, 255, 1);
    draw_text_centered(c, x + w - 43, sy + 53, "+", 0xFFFFFF, 255, 1);
    if clicked && minus_hov {
        prefs.blur_radius = (prefs.blur_radius - 1).max(2);
    }
    if clicked && plus_hov {
        prefs.blur_radius = (prefs.blur_radius + 1).min(15);
    }

    // Row 3: Glass tint opacity
    draw_text(c, x + 28, sy + 92, &format!("Cam Opaklığı:    {}", prefs.glass_alpha), 0xE6EEF8, 245);
    let gm_hov = mx >= x + w - 102 && mx <= x + w - 68 && my >= sy + 87 && my <= sy + 111;
    let gp_hov = mx >= x + w - 60 && mx <= x + w - 26 && my >= sy + 87 && my <= sy + 111;
    c.round_rect(x + w - 102, sy + 87, 34, 24, 7, if gm_hov { accent } else { 0x1E293B }, 220);
    c.round_rect(x + w - 60, sy + 87, 34, 24, 7, if gp_hov { accent } else { 0x1E293B }, 220);
    draw_text_centered(c, x + w - 85, sy + 91, "-", 0xFFFFFF, 255, 1);
    draw_text_centered(c, x + w - 43, sy + 91, "+", 0xFFFFFF, 255, 1);
    if clicked && gm_hov {
        prefs.glass_alpha = (prefs.glass_alpha - 16).max(80);
    }
    if clicked && gp_hov {
        prefs.glass_alpha = (prefs.glass_alpha + 16).min(215);
    }

    // System info footer + power buttons
    let fy = sy + 140;
    if fy + 48 < y + h {
        c.round_rect(x + 14, fy, w - 28, 44, 10, 0x090F20, 140);
        draw_text(
            c,
            x + 28,
            fy + 14,
            &format!("Aktif Tema: {}  •  ARM64 Rust+C", theme_name(prefs.wallpaper)),
            0xB8CEE4,
            245,
        );
        let rb_x = x + w - 210;
        let po_x = x + w - 110;
        let rb_hov = mx >= rb_x && mx <= rb_x + 92 && my >= fy + 9 && my <= fy + 35;
        let po_hov = mx >= po_x && mx <= po_x + 88 && my >= fy + 9 && my <= fy + 35;
        c.round_rect(rb_x, fy + 9, 92, 26, 7, if rb_hov { 0xF59E0B } else { 0x334155 }, 225);
        c.round_rect(po_x, fy + 9, 88, 26, 7, if po_hov { 0xEF4444 } else { 0x7F1D1D }, 225);
        draw_text_centered(c, rb_x + 46, fy + 14, "Yeniden", 0xFFFFFF, 255, 1);
        draw_text_centered(c, po_x + 44, fy + 14, "Kapat", 0xFFFFFF, 255, 1);
        if clicked && rb_hov {
            eff = UiEffect::Reboot;
        }
        if clicked && po_hov {
            eff = UiEffect::Poweroff;
        }
    }
    eff
}

pub fn render_about(c: &mut Canvas, x: i32, y: i32, w: i32, _h: i32, accent: u32) {
    let cx = x + w / 2;
    draw_nixa_logo(c, cx, y + 52, 56, accent, 255);
    draw_text_centered(c, cx, y + 92, "NixaOS 1.0 Aurora", 0xFFFFFF, 255, 2);
    draw_text_centered(c, cx, y + 128, "Sıfırdan Rust ve C ile yazılmış modern ARM64 OS", accent, 240, 1);

    let info_y = y + 162;
    c.round_rect(x + 24, info_y, w - 48, 134, 12, 0x070C1A, 145);
    let rows = [
        ("Çekirdek", "Bare-metal aarch64-unknown-none (Rust)"),
        ("Grafik/Blur", "3-pass Gaussian Blur & Shader (C -O3)"),
        ("Giriş", "PCIe ECAM + VirtIO Tablet & Keyboard"),
        ("Arayüz", "Linux-like VFS + Frosted Glass Compositor"),
        ("Sistem Çağrı", "ARM64 SVC #0 Linux-uyumlu ABI"),
        ("Önyükleyici", "Saf Rust UEFI (aarch64-unknown-uefi)"),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        draw_text(c, x + 40, info_y + 12 + (i as i32) * 19, k, accent, 245);
        draw_text(c, x + 152, info_y + 12 + (i as i32) * 19, v, 0xE6EEF8, 245);
    }
}

pub fn handle_terminal_key(shell: &mut Shell, ev: crate::drivers::input::KeyEvent, prefs: &mut DesktopPrefs) -> UiEffect {
    use crate::drivers::input::Key;
    match ev.key {
        Key::Enter => match shell.submit() {
            ShellAction::SetWallpaper(id) => {
                prefs.wallpaper = id;
                UiEffect::None
            }
            ShellAction::ToggleBlur => {
                prefs.blur_on = !prefs.blur_on;
                UiEffect::None
            }
            ShellAction::OpenApp("files") => UiEffect::OpenApp(AppId::Files),
            ShellAction::OpenApp("edit") => UiEffect::OpenApp(AppId::Editor),
            ShellAction::OpenApp("monitor") => UiEffect::OpenApp(AppId::Monitor),
            ShellAction::OpenApp("settings") => UiEffect::OpenApp(AppId::Settings),
            ShellAction::OpenApp("about") => UiEffect::OpenApp(AppId::About),
            ShellAction::Reboot => UiEffect::Reboot,
            ShellAction::Poweroff => UiEffect::Poweroff,
            _ => UiEffect::None,
        },
        Key::Backspace => {
            shell.input.pop();
            UiEffect::None
        }
        Key::Space => {
            shell.input.push(' ');
            UiEffect::None
        }
        Key::Up => {
            shell.history_up();
            UiEffect::None
        }
        Key::Down => {
            shell.history_down();
            UiEffect::None
        }
        Key::Char('l') if ev.ctrl => {
            shell.lines.clear();
            UiEffect::None
        }
        Key::Char(ch) => {
            if !ev.ctrl && !ev.alt {
                shell.input.push(ch);
            }
            UiEffect::None
        }
        _ => UiEffect::None,
    }
}

pub fn handle_editor_key(ed: &mut EditorState, ev: crate::drivers::input::KeyEvent) {
    use crate::drivers::input::Key;
    match ev.key {
        Key::Char('s') if ev.ctrl => ed.save(),
        Key::Enter => ed.text.push('\n'),
        Key::Backspace => {
            ed.text.pop();
        }
        Key::Space => ed.text.push(' '),
        Key::Tab => ed.text.push_str("    "),
        Key::Char(ch) => {
            if !ev.ctrl && !ev.alt {
                ed.text.push(ch);
            }
        }
        _ => {}
    }
}
