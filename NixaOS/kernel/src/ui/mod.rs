pub mod apps;

extern crate alloc;

use alloc::format;
use alloc::vec::Vec;

use crate::drivers::input::{InputState, Key};
use crate::gfx::draw::{
    draw_app_icon, draw_circle, draw_cursor, draw_line, draw_nixa_logo, draw_ring, draw_text,
    draw_text_centered, text_width,
};
use crate::gfx::wallpaper::{theme_accent, WallpaperFx};
use crate::gfx::{nixa_smoothstep, Canvas};
use crate::shell::Shell;
use crate::task;
use crate::ui::apps::{
    handle_editor_key, handle_terminal_key, render_about, render_editor, render_files,
    render_monitor, render_settings, render_terminal, AppId, DesktopPrefs, EditorState,
    FilesState, MonitorState, UiEffect,
};

#[derive(Clone, Copy)]
struct Ripple {
    x: i32,
    y: i32,
    age: f32,
    max_age: f32,
}

pub struct Window {
    pub app: AppId,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub saved_rect: (i32, i32, i32, i32),
    pub open: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub anim: f32,
}

impl Window {
    fn new(app: AppId, x: i32, y: i32, w: i32, h: i32, open: bool) -> Self {
        Self {
            app,
            x,
            y,
            w,
            h,
            saved_rect: (x, y, w, h),
            open,
            minimized: false,
            maximized: false,
            anim: if open { 0.01 } else { 0.0 },
        }
    }
}

pub struct Desktop {
    pub width: i32,
    pub height: i32,
    pub splash_t: f32,
    pub wallpaper_fx: WallpaperFx,
    pub prefs: DesktopPrefs,
    pub windows: Vec<Window>,
    pub z_order: Vec<usize>,
    pub dragging: Option<(usize, i32, i32)>,
    pub resizing: Option<(usize, i32, i32, i32, i32)>,
    pub launcher_open: bool,
    pub launcher_anim: f32,
    pub context_menu: Option<(i32, i32)>,
    pub panel_hover: [f32; 6],
    pub ripples: Vec<Ripple>,
    pub shell: Shell,
    pub files: FilesState,
    pub editor: EditorState,
    pub monitor: MonitorState,
    pub fps: u32,
    pub fps_accum: f32,
    pub fps_frames: u32,
    pub time_s: f32,
    pub last_ms: u64,
}

const PANEL_H: i32 = 46;
const PANEL_MARGIN_X: i32 = 10;
const PANEL_MARGIN_B: i32 = 8;

impl Desktop {
    pub fn new(w: u32, h: u32) -> Self {
        let wi = w as i32;
        let hi = h as i32;

        // Clean KDE Plasma layout: centered Terminal on boot, everything else on the bottom panel
        let mut windows = Vec::new();
        let term_w = ((wi * 64) / 100).clamp(560, 740);
        let term_h = (hi - 160).clamp(390, 490);
        let term_x = (wi - term_w) / 2;
        let term_y = ((hi - PANEL_H - PANEL_MARGIN_B) - term_h) / 2;
        windows.push(Window::new(AppId::Terminal, term_x, term_y.max(24), term_w, term_h, true));
        windows.push(Window::new(AppId::Monitor, ((wi - 440) / 2).max(40), 80, 440.min(wi - 40), 440.min(hi - 120), false));
        windows.push(Window::new(AppId::Files, ((wi - 740) / 2).max(40), 70, 740.min(wi - 60), 470.min(hi - 120), false));
        windows.push(Window::new(AppId::Editor, ((wi - 640) / 2).max(40), 82, 640.min(wi - 60), 430.min(hi - 120), false));
        windows.push(Window::new(AppId::Settings, ((wi - 600) / 2).max(40), 78, 600.min(wi - 60), 420.min(hi - 120), false));
        windows.push(Window::new(AppId::About, (wi - 500) / 2, 110, 500.min(wi - 40), 355, false));

        // z_order: back -> front (Terminal focused on top)
        let z_order = alloc::vec![1, 2, 3, 4, 5, 0];

        Self {
            width: wi,
            height: hi,
            splash_t: 0.0,
            wallpaper_fx: WallpaperFx::new(),
            prefs: DesktopPrefs::new(),
            windows,
            z_order,
            dragging: None,
            resizing: None,
            launcher_open: false,
            launcher_anim: 0.0,
            context_menu: None,
            panel_hover: [0.0; 6],
            ripples: Vec::new(),
            shell: Shell::new(w, h),
            files: FilesState::new(),
            editor: EditorState::new(),
            monitor: MonitorState::new(),
            fps: 60,
            fps_accum: 0.0,
            fps_frames: 0,
            time_s: 0.0,
            last_ms: crate::arch::now_ms(),
        }
    }

    pub fn focus_app(&mut self, app: AppId) {
        if let Some(idx) = self.windows.iter().position(|w| w.app == app) {
            let w = &mut self.windows[idx];
            if !w.open {
                w.open = true;
                w.minimized = false;
                w.anim = 0.08;
            } else if w.minimized {
                w.minimized = false;
            }
            self.bring_to_front(idx);
        }
        self.launcher_open = false;
        self.context_menu = None;
    }

    pub fn toggle_taskbar_app(&mut self, app: AppId) {
        if let Some(idx) = self.windows.iter().position(|w| w.app == app) {
            let is_focused = self.focused_window_idx() == Some(idx);
            let is_open = self.windows[idx].open;
            let is_min = self.windows[idx].minimized;
            if !is_open {
                self.windows[idx].open = true;
                self.windows[idx].minimized = false;
                self.windows[idx].anim = 0.08;
                self.bring_to_front(idx);
            } else if is_min {
                self.windows[idx].minimized = false;
                self.bring_to_front(idx);
            } else if is_focused {
                self.windows[idx].minimized = true;
            } else {
                self.bring_to_front(idx);
            }
        }
        self.launcher_open = false;
        self.context_menu = None;
    }

    fn bring_to_front(&mut self, idx: usize) {
        if let Some(pos) = self.z_order.iter().position(|&z| z == idx) {
            self.z_order.remove(pos);
            self.z_order.push(idx);
        }
    }

    fn focused_window_idx(&self) -> Option<usize> {
        for &idx in self.z_order.iter().rev() {
            let w = &self.windows[idx];
            if w.open && !w.minimized {
                return Some(idx);
            }
        }
        None
    }

    fn apply_effect(&mut self, eff: UiEffect) {
        match eff {
            UiEffect::None => {}
            UiEffect::OpenApp(id) => self.focus_app(id),
            UiEffect::Reboot => crate::arch::reboot(),
            UiEffect::Poweroff => crate::arch::poweroff(),
        }
    }

    fn panel_rect(&self) -> (i32, i32, i32, i32) {
        let px = PANEL_MARGIN_X;
        let pw = self.width - PANEL_MARGIN_X * 2;
        let py = self.height - PANEL_H - PANEL_MARGIN_B;
        (px, py, pw, PANEL_H)
    }

    pub fn tick_and_render(&mut self, canvas: &mut Canvas, input: &mut InputState) {
        let now_ms = crate::arch::now_ms();
        let dt = ((now_ms.saturating_sub(self.last_ms)) as f32 * 0.001).clamp(0.001, 0.08);
        self.last_ms = now_ms;
        self.time_s += dt * self.prefs.anim_speed;

        self.fps_accum += dt;
        self.fps_frames += 1;
        if self.fps_accum >= 0.45 {
            self.fps = ((self.fps_frames as f32) / self.fps_accum + 0.5) as u32;
            self.fps_accum = 0.0;
            self.fps_frames = 0;
        }

        if self.editor.saved_flash > 0.0 {
            self.editor.saved_flash = (self.editor.saved_flash - dt).max(0.0);
        }

        let open_count = self.windows.iter().filter(|w| w.open && !w.minimized).count();
        task::set_app_metrics(self.fps, self.prefs.blur_on, open_count);
        self.monitor.push_sample(dt, task::total_cpu_pct(), self.fps);

        let accent = theme_accent(self.prefs.wallpaper);

        // Cached animated wallpaper + fast blur
        canvas.update_wallpaper_and_blur(
            self.time_s,
            self.prefs.wallpaper,
            self.prefs.blur_radius,
            self.prefs.blur_on,
        );
        self.wallpaper_fx.draw_particles(canvas, self.time_s, dt, accent);

        // Clean minimal boot splash (0.0 -> 1.4s)
        if self.splash_t < 1.4 {
            self.splash_t += dt;
            self.render_splash(canvas, accent);
            canvas.present();
            return;
        }

        // Smooth snappy window animations
        for w in self.windows.iter_mut() {
            let target = if w.open && !w.minimized { 1.0 } else { 0.0 };
            let speed = 13.5 * dt;
            w.anim += (target - w.anim) * speed.min(1.0);
            if (target - w.anim).abs() < 0.01 {
                w.anim = target;
            }
        }
        let l_target = if self.launcher_open { 1.0 } else { 0.0 };
        self.launcher_anim += (l_target - self.launcher_anim) * (15.0 * dt).min(1.0);

        // Subtle click ripples
        if input.left_pressed {
            self.ripples.push(Ripple {
                x: input.mouse_x,
                y: input.mouse_y,
                age: 0.0,
                max_age: 0.30,
            });
        }
        for r in self.ripples.iter_mut() {
            r.age += dt;
        }
        self.ripples.retain(|r| r.age < r.max_age);

        // Keyboard shortcuts
        while let Some(ev) = input.pop_key() {
            match ev.key {
                Key::Super | Key::F1 => {
                    self.launcher_open = !self.launcher_open;
                    self.context_menu = None;
                    continue;
                }
                Key::Space if ev.alt => {
                    self.launcher_open = !self.launcher_open;
                    self.context_menu = None;
                    continue;
                }
                Key::Escape => {
                    if self.launcher_open {
                        self.launcher_open = false;
                        continue;
                    }
                    if self.context_menu.is_some() {
                        self.context_menu = None;
                        continue;
                    }
                }
                Key::F2 => {
                    self.prefs.wallpaper = (self.prefs.wallpaper + 1) % 4;
                    continue;
                }
                Key::F3 => {
                    self.prefs.blur_on = !self.prefs.blur_on;
                    continue;
                }
                _ => {}
            }

            if let Some(fidx) = self.focused_window_idx() {
                let app = self.windows[fidx].app;
                match app {
                    AppId::Terminal => {
                        let eff = handle_terminal_key(&mut self.shell, ev, &mut self.prefs);
                        self.apply_effect(eff);
                    }
                    AppId::Editor => {
                        handle_editor_key(&mut self.editor, ev);
                    }
                    _ => {}
                }
            }
        }

        let mx = input.mouse_x;
        let my = input.mouse_y;
        let left_pressed = input.left_pressed;
        let right_pressed = input.right_pressed;
        let mut click_consumed = false;

        if !input.left_down {
            self.dragging = None;
            self.resizing = None;
        }

        // Active drag / resize
        let max_win_bottom = self.height - PANEL_H - PANEL_MARGIN_B - 6;
        if let Some((idx, ox, oy)) = self.dragging {
            let w = &mut self.windows[idx];
            if !w.maximized {
                w.x = (mx - ox).clamp(-w.w + 80, self.width - 80);
                w.y = (my - oy).clamp(4, max_win_bottom - 36);
            }
            click_consumed = true;
        } else if let Some((idx, sx, sy, sw, sh)) = self.resizing {
            let w = &mut self.windows[idx];
            w.w = (sw + (mx - sx)).clamp(320, self.width - 20);
            w.h = (sh + (my - sy)).clamp(220, max_win_bottom - w.y);
            click_consumed = true;
        }

        // Handle clicks on KDE Plasma bottom panel first
        if left_pressed {
            let (px, py, pw, ph) = self.panel_rect();
            if mx >= px && mx <= px + pw && my >= py && my <= py + ph {
                self.handle_panel_click(mx, px, pw, &mut click_consumed);
            }
        }

        // Handle window hit-testing (top -> bottom)
        if left_pressed && !click_consumed && !self.launcher_open && self.context_menu.is_none() {
            let z_rev: Vec<usize> = self.z_order.iter().rev().copied().collect();
            for idx in z_rev {
                let win = &self.windows[idx];
                if !win.open || win.minimized || win.anim < 0.2 {
                    continue;
                }
                let (wx, wy, ww, wh) = (win.x, win.y, win.w, win.h);
                if mx >= wx && mx <= wx + ww && my >= wy && my <= wy + wh {
                    self.bring_to_front(idx);

                    // Classic KDE Breeze right-aligned titlebar buttons: [—] [□] [×]
                    if my >= wy && my <= wy + 34 {
                        let btn_close_x = wx + ww - 28;
                        let btn_max_x = wx + ww - 54;
                        let btn_min_x = wx + ww - 80;
                        if mx >= btn_close_x && mx <= btn_close_x + 22 {
                            self.windows[idx].open = false;
                            self.windows[idx].maximized = false;
                        } else if mx >= btn_max_x && mx <= btn_max_x + 22 {
                            let w = &mut self.windows[idx];
                            if w.maximized {
                                w.x = w.saved_rect.0;
                                w.y = w.saved_rect.1;
                                w.w = w.saved_rect.2;
                                w.h = w.saved_rect.3;
                                w.maximized = false;
                            } else {
                                w.saved_rect = (w.x, w.y, w.w, w.h);
                                w.x = 8;
                                w.y = 8;
                                w.w = self.width - 16;
                                w.h = max_win_bottom - 10;
                                w.maximized = true;
                            }
                        } else if mx >= btn_min_x && mx <= btn_min_x + 22 {
                            self.windows[idx].minimized = true;
                        } else {
                            self.dragging = Some((idx, mx - wx, my - wy));
                        }
                        click_consumed = true;
                    } else if mx >= wx + ww - 18 && my >= wy + wh - 18 {
                        self.resizing = Some((idx, mx, my, ww, wh));
                        click_consumed = true;
                    }
                    break;
                }
            }
        }

        // Right-click desktop context menu
        if right_pressed && !self.launcher_open {
            self.context_menu = Some((
                mx.clamp(12, self.width - 210),
                my.clamp(12, self.height - PANEL_H - 250),
            ));
        }

        // Render KDE Breeze Dark windows (back -> front)
        let focused_idx = self.focused_window_idx();
        let z_copy = self.z_order.clone();
        let mut pending_effect = UiEffect::None;

        for idx in z_copy {
            let (app, base_x, base_y, base_w, base_h, anim, is_open, is_min) = {
                let w = &self.windows[idx];
                (w.app, w.x, w.y, w.w, w.h, w.anim, w.open, w.minimized)
            };
            if anim <= 0.03 || (!is_open && anim < 0.06) || (is_min && anim < 0.06) {
                continue;
            }
            let ease = unsafe { nixa_smoothstep(0.0, 1.0, anim) };
            let scale = 0.89 + 0.11 * ease;
            let ww = ((base_w as f32) * scale) as i32;
            let wh = ((base_h as f32) * scale) as i32;
            let wx = base_x + (base_w - ww) / 2;
            let wy = base_y + (base_h - wh) / 2 + ((1.0 - ease) * 26.0) as i32;
            let focused = focused_idx == Some(idx);

            // Fast compact drop shadow
            canvas.shadow(wx, wy, ww, wh, 10, if focused { 12 } else { 7 }, if focused { 88 } else { 52 }, 5);

            // Frosted Breeze Dark window surface (#1B1E20 / #232629 tinted glass)
            let tint_a = if focused { self.prefs.glass_alpha } else { (self.prefs.glass_alpha + 24).min(210) };
            let border_col = if focused { accent } else { 0x4D5258 };
            let border_a = if focused { 95 } else { 70 };
            canvas.glass_panel(
                wx,
                wy,
                ww,
                wh,
                10,
                0x1B1E20,
                tint_a,
                border_col,
                border_a,
                0,
                self.prefs.blur_on,
            );

            // Clean Breeze Dark titlebar
            canvas.round_rect(wx + 1, wy + 1, ww - 2, 32, 9, if focused { 0x2A2E32 } else { 0x232629 }, 225);
            // Flatten bottom corners of titlebar band
            canvas.fill_rect_alpha(wx + 1, wy + 22, ww - 2, 12, if focused { 0x2A2E32 } else { 0x232629 }, 225);
            // Signature KDE Plasma Breeze bottom accent line on active window
            canvas.fill_rect_alpha(wx + 1, wy + 34, ww - 2, if focused { 2 } else { 1 }, if focused { accent } else { 0x3B4045 }, if focused { 190 } else { 120 });

            // Left titlebar dot & clean title
            draw_circle(canvas, wx + 16, wy + 17, 4, if focused { accent } else { 0x64748B }, 240);
            draw_text(
                canvas,
                wx + 28,
                wy + 9,
                app.title(),
                if focused { 0xEFF0F1 } else { 0x9DA3A8 },
                245,
            );

            // Right KDE Breeze controls: [—] [□] [×]
            let btn_y = wy + 6;
            let btn_min_x = wx + ww - 80;
            let btn_max_x = wx + ww - 54;
            let btn_close_x = wx + ww - 28;

            let min_h = mx >= btn_min_x && mx <= btn_min_x + 22 && my >= btn_y && my <= btn_y + 22;
            let max_h = mx >= btn_max_x && mx <= btn_max_x + 22 && my >= btn_y && my <= btn_y + 22;
            let cls_h = mx >= btn_close_x && mx <= btn_close_x + 22 && my >= btn_y && my <= btn_y + 22;

            if min_h { canvas.round_rect(btn_min_x, btn_y, 22, 22, 5, 0xFFFFFF, 32); }
            if max_h { canvas.round_rect(btn_max_x, btn_y, 22, 22, 5, 0xFFFFFF, 32); }
            if cls_h { canvas.round_rect(btn_close_x, btn_y, 22, 22, 5, 0xDA4453, 225); }

            // Minimize dash
            canvas.fill_rect_alpha(btn_min_x + 6, btn_y + 12, 10, 2, 0xEFF0F1, 225);
            // Maximize square outline
            canvas.fill_rect_alpha(btn_max_x + 6, btn_y + 6, 10, 2, 0xEFF0F1, 225);
            canvas.fill_rect_alpha(btn_max_x + 6, btn_y + 14, 10, 2, 0xEFF0F1, 225);
            canvas.fill_rect_alpha(btn_max_x + 6, btn_y + 6, 2, 10, 0xEFF0F1, 225);
            canvas.fill_rect_alpha(btn_max_x + 14, btn_y + 6, 2, 10, 0xEFF0F1, 225);
            // Close X
            draw_line(canvas, btn_close_x + 7, btn_y + 7, btn_close_x + 15, btn_y + 15, 0xEFF0F1, 240);
            draw_line(canvas, btn_close_x + 15, btn_y + 7, btn_close_x + 7, btn_y + 15, 0xEFF0F1, 240);

            if anim > 0.55 {
                let cx = wx;
                let cy_body = wy + 36;
                let cw = ww;
                let ch = wh - 38;
                let app_click = left_pressed && !click_consumed && focused && !self.launcher_open && self.context_menu.is_none()
                    && mx >= cx && mx <= cx + cw && my >= cy_body && my <= cy_body + ch;

                match app {
                    AppId::Terminal => {
                        render_terminal(canvas, cx, cy_body, cw, ch, &self.shell, accent, focused, self.time_s);
                    }
                    AppId::Files => {
                        let mut updated = FilesState {
                            current_dir: self.files.current_dir.clone(),
                            preview_path: self.files.preview_path.clone(),
                            preview_text: self.files.preview_text.clone(),
                            scroll: self.files.scroll,
                        };
                        render_files(canvas, cx, cy_body, cw, ch, &self.files, accent, mx, my, app_click, &mut updated);
                        self.files = updated;
                    }
                    AppId::Editor => {
                        render_editor(canvas, cx, cy_body, cw, ch, &mut self.editor, accent, mx, my, app_click, focused, self.time_s);
                    }
                    AppId::Monitor => {
                        render_monitor(canvas, cx, cy_body, cw, ch, &self.monitor, accent, self.fps);
                    }
                    AppId::Settings => {
                        let eff = render_settings(canvas, cx, cy_body, cw, ch, &mut self.prefs, mx, my, app_click);
                        if !matches!(eff, UiEffect::None) {
                            pending_effect = eff;
                        }
                    }
                    AppId::About => {
                        render_about(canvas, cx, cy_body, cw, ch, accent);
                    }
                }
            }
        }
        self.apply_effect(pending_effect);

        // KDE Plasma Floating Bottom Panel (Taskbar + System Tray)
        self.render_plasma_panel(canvas, mx, my, dt, accent);

        // Right-click desktop menu
        if let Some((cx, cy)) = self.context_menu {
            self.render_context_menu(canvas, cx, cy, mx, my, left_pressed, accent, &mut click_consumed);
        }

        // KDE Plasma Kickoff Application Launcher (anchored above bottom-left logo!)
        if self.launcher_anim > 0.03 {
            self.render_kickoff_menu(canvas, mx, my, left_pressed, accent);
        }

        // Subtle click ripples
        for r in &self.ripples {
            let p = r.age / r.max_age;
            let rad = 3.0 + p * 18.0;
            let alpha = ((1.0 - p) * 130.0) as i32;
            draw_ring(canvas, r.x, r.y, rad, 1.5, accent, alpha);
        }

        draw_cursor(canvas, mx, my, input.left_down, accent);
        canvas.present();
    }

    fn render_splash(&self, c: &mut Canvas, accent: u32) {
        let cx = c.width / 2;
        let cy = c.height / 2;
        let p = (self.splash_t / 1.4).clamp(0.0, 1.0);
        let fade_out = if p > 0.72 { 1.0 - (p - 0.72) / 0.28 } else { 1.0 };
        let alpha = (fade_out * 255.0) as i32;

        c.fill_rect_alpha(0, 0, c.width, c.height, 0x0C0F14, (fade_out * 140.0) as i32);
        // Subtle breathing glow ring around the splash emblem
        let pulse = 36.0 + (self.splash_t * 28.0) % 30.0;
        let pulse_a = (((1.0 - ((pulse - 36.0) / 30.0)) * 0.55) * alpha as f32) as i32;
        draw_ring(c, cx, cy - 38, pulse, 1.8, accent, pulse_a);
        draw_ring(c, cx, cy - 38, 42.0, 1.2, 0x8B5CF6, alpha / 4);
        draw_nixa_logo(c, cx, cy - 38, 56, accent, alpha);
        draw_text_centered(c, cx, cy + 12, "NixaOS", 0xEFF0F1, alpha, 3);
        draw_text_centered(c, cx, cy + 56, "Plasma Aurora", 0x9DA3A8, alpha, 1);

        let bw = 180;
        let bx = cx - bw / 2;
        let by = cy + 84;
        c.round_rect(bx, by, bw, 4, 2, 0xFFFFFF, alpha / 6);
        let fill_w = (bw as f32 * (p / 0.72).min(1.0)) as i32;
        c.round_rect(bx, by, fill_w.max(6), 4, 2, accent, alpha);
    }

    fn handle_panel_click(&mut self, mx: i32, px: i32, pw: i32, consumed: &mut bool) {
        // 1. Kickoff menu button (left)
        if mx >= px + 6 && mx <= px + 44 {
            self.launcher_open = !self.launcher_open;
            self.context_menu = None;
            *consumed = true;
            return;
        }

        // 2. Taskbar app slots
        let apps = [
            AppId::Terminal,
            AppId::Files,
            AppId::Editor,
            AppId::Monitor,
            AppId::Settings,
        ];
        let start_x = px + 56;
        for (i, app) in apps.iter().enumerate() {
            let sx = start_x + (i as i32) * 44;
            if mx >= sx && mx <= sx + 38 {
                self.toggle_taskbar_app(*app);
                *consumed = true;
                return;
            }
        }

        // 3. System tray (right)
        let pwr_x = px + pw - 34;
        let clock_x = pwr_x - 74;
        let blur_x = clock_x - 58;
        let wp_x = blur_x - 30;
        if mx >= wp_x && mx <= wp_x + 24 {
            self.prefs.wallpaper = (self.prefs.wallpaper + 1) % 4;
            *consumed = true;
        } else if mx >= blur_x && mx <= blur_x + 50 {
            self.prefs.blur_on = !self.prefs.blur_on;
            *consumed = true;
        } else if mx >= pwr_x && mx <= pwr_x + 26 {
            self.focus_app(AppId::Settings);
            *consumed = true;
        }
    }

    fn render_plasma_panel(&mut self, c: &mut Canvas, mx: i32, my: i32, dt: f32, accent: u32) {
        let (px, py, pw, ph) = self.panel_rect();
        c.shadow(px, py, pw, ph, 10, 10, 75, 4);
        c.glass_panel(px, py, pw, ph, 10, 0x1D2024, 185, 0x4D5258, 95, 0, self.prefs.blur_on);

        // Left: Kickoff Launcher Button
        let k_hov = (mx >= px + 6 && mx <= px + 44 && my >= py + 4 && my <= py + ph - 4) || self.launcher_open;
        if k_hov {
            c.round_rect(px + 6, py + 5, 36, 36, 7, 0xFFFFFF, if self.launcher_open { 38 } else { 22 });
        }
        draw_nixa_logo(c, px + 24, py + ph / 2, 24, accent, 255);

        // Thin vertical separator
        c.fill_rect_alpha(px + 48, py + 10, 1, ph - 20, 0xFFFFFF, 28);

        // Taskbar pinned + active apps (KDE Plasma Icon-Only Task Manager style)
        let apps = [
            (1usize, AppId::Terminal, "Terminal"),
            (2, AppId::Files, "Dosyalar"),
            (3, AppId::Editor, "Notlar"),
            (4, AppId::Monitor, "İzleyici"),
            (5, AppId::Settings, "Ayarlar"),
        ];
        let focused_app = self.focused_window_idx().map(|i| self.windows[i].app);
        let start_x = px + 56;
        for (i, (icon_kind, app, label)) in apps.iter().enumerate() {
            let sx = start_x + (i as i32) * 44;
            let hov = mx >= sx && mx <= sx + 38 && my >= py + 2 && my <= py + ph - 2;
            let is_open = self.windows.iter().any(|w| w.app == *app && w.open);
            let is_active = focused_app == Some(*app);

            let target = if hov { 1.0 } else { 0.0 };
            self.panel_hover[i] += (target - self.panel_hover[i]) * (16.0 * dt).min(1.0);

            if is_active || hov {
                c.round_rect(
                    sx,
                    py + 4,
                    38,
                    38,
                    7,
                    if is_active { accent } else { 0xFFFFFF },
                    if is_active { 42 } else { 20 },
                );
            }
            // Active/running Plasma indicator line along bottom edge (gentle pulse on active)
            if is_open {
                let lw = if is_active {
                    let pulse = (unsafe { crate::gfx::nixa_sinf(self.time_s * 3.0) } * 2.5) as i32;
                    22 + pulse
                } else {
                    10
                };
                c.fill_rect_alpha(sx + (38 - lw) / 2, py + ph - 3, lw, 2, accent, if is_active { 255 } else { 155 });
            }

            let lift = (self.panel_hover[i] * 5.0) as i32;
            draw_app_icon(c, sx + 4, py + 8 - lift, 30, *icon_kind, accent);

            // Clean hover tooltip right above the taskbar slot
            if self.panel_hover[i] > 0.35 {
                let tw = text_width(label, 1) + 16;
                let tx = (sx + 19 - tw / 2).max(8);
                let ty = py - 28;
                c.round_rect(tx, ty, tw, 22, 6, 0x232629, 235);
                draw_text_centered(c, tx + tw / 2, ty + 3, label, 0xEFF0F1, 250, 1);
            }
        }

        // Right: clean minimal KDE Plasma System Tray (no FPS clutter)
        let pwr_x = px + pw - 34;
        let clock_x = pwr_x - 74;
        let blur_x = clock_x - 58;
        let wp_x = blur_x - 30;

        // Subtle separator before tray
        c.fill_rect_alpha(wp_x - 10, py + 10, 1, ph - 20, 0xFFFFFF, 22);

        // Theme color dot
        let wp_hov = mx >= wp_x && mx <= wp_x + 24 && my >= py + 10 && my <= py + 36;
        if wp_hov {
            c.round_rect(wp_x, py + 11, 24, 24, 6, 0xFFFFFF, 28);
        }
        draw_circle(c, wp_x + 12, py + ph / 2, 6, accent, 255);

        // Blur toggle pill
        let blur_hov = mx >= blur_x && mx <= blur_x + 50 && my >= py + 11 && my <= py + 35;
        c.round_rect(
            blur_x,
            py + 11,
            50,
            24,
            6,
            if self.prefs.blur_on { accent } else { 0x3B4045 },
            if blur_hov { 145 } else if self.prefs.blur_on { 75 } else { 150 },
        );
        draw_text_centered(c, blur_x + 25, py + 15, "Blur", 0xEFF0F1, 245, 1);

        // Classic KDE 2-line Digital Clock (HH:MM / 19 Ara)
        let s = crate::arch::now_ms() / 1000;
        let hh = (18 + s / 3600) % 24;
        let mm = (30 + (s / 60)) % 60;
        draw_text_centered(c, clock_x + 34, py + 7, &format!("{:02}:{:02}", hh, mm), 0xEFF0F1, 250, 1);
        draw_text_centered(c, clock_x + 34, py + 23, "19 Ara", 0x9DA3A8, 220, 1);

        // Power button
        let pwr_hov = mx >= pwr_x && mx <= pwr_x + 26 && my >= py + 10 && my <= py + 36;
        if pwr_hov {
            c.round_rect(pwr_x, py + 10, 26, 26, 6, 0xDA4453, 210);
        }
        draw_ring(c, pwr_x + 13, py + ph / 2, 5.5, 1.5, 0xEFF0F1, 240);
        c.fill_rect_alpha(pwr_x + 12, py + ph / 2 - 7, 2, 6, 0xEFF0F1, 245);
    }

    /// KDE Plasma Kickoff Application Launcher anchored directly above the bottom-left logo button.
    fn render_kickoff_menu(&mut self, c: &mut Canvas, mx: i32, my: i32, clicked: bool, accent: u32) {
        let ease = unsafe { nixa_smoothstep(0.0, 1.0, self.launcher_anim) };
        let mw = 340;
        let mh = 340;
        let mx0 = PANEL_MARGIN_X;
        let my0 = self.height - PANEL_H - PANEL_MARGIN_B - mh - 8 + ((1.0 - ease) * 16.0) as i32;

        c.shadow(mx0, my0, mw, mh, 12, 14, (ease * 95.0) as i32, 6);
        c.glass_panel(mx0, my0, mw, mh, 12, 0x1D2024, (ease * 215.0) as i32, 0x4D5258, 110, 0, self.prefs.blur_on);

        // Header (user)
        c.round_rect(mx0 + 1, my0 + 1, mw - 2, 46, 11, 0x2A2E32, 210);
        c.fill_rect_alpha(mx0 + 1, my0 + 47, mw - 2, 2, accent, 180);
        draw_nixa_logo(c, mx0 + 26, my0 + 24, 26, accent, 255);
        draw_text(c, mx0 + 48, my0 + 10, "nixa", 0xEFF0F1, 255);
        draw_text(c, mx0 + 48, my0 + 26, "nixa-arm64  ·  NixaOS Aurora", 0x9DA3A8, 220);

        // App list
        let apps = [
            (1usize, AppId::Terminal, "Terminal", "nixa-sh kabuğu"),
            (2, AppId::Files, "Dosya Yöneticisi", "Linux-like VFS"),
            (3, AppId::Editor, "Not Defteri", "Metin düzenleyici"),
            (4, AppId::Monitor, "Sistem İzleyici", "CPU, Bellek, Süreç"),
            (5, AppId::Settings, "Sistem Ayarları", "Tema & Blur"),
            (0, AppId::About, "Hakkında", "NixaOS 1.0 Aurora"),
        ];

        for (i, (icon_kind, app, name, desc)) in apps.iter().enumerate() {
            let ry = my0 + 58 + (i as i32) * 38;
            let hov = mx >= mx0 + 10 && mx <= mx0 + mw - 10 && my >= ry && my <= ry + 34;
            if hov {
                c.round_rect(mx0 + 10, ry, mw - 20, 34, 7, accent, 85);
            }
            draw_app_icon(c, mx0 + 18, ry + 4, 26, *icon_kind, accent);
            draw_text(c, mx0 + 54, ry + 2, name, 0xEFF0F1, 250);
            draw_text(c, mx0 + 54, ry + 17, desc, 0x9DA3A8, 210);
            if clicked && hov && self.launcher_open {
                self.focus_app(*app);
                return;
            }
        }

        // Bottom power bar
        let fy = my0 + mh - 42;
        c.fill_rect_alpha(mx0 + 10, fy, mw - 20, 1, 0xFFFFFF, 26);
        let rb_hov = mx >= mx0 + 14 && mx <= mx0 + 150 && my >= fy + 8 && my <= fy + 34;
        let po_hov = mx >= mx0 + mw - 120 && mx <= mx0 + mw - 14 && my >= fy + 8 && my <= fy + 34;
        if rb_hov { c.round_rect(mx0 + 14, fy + 8, 136, 26, 6, 0x3B4045, 220); }
        if po_hov { c.round_rect(mx0 + mw - 120, fy + 8, 106, 26, 6, 0xDA4453, 210); }
        draw_text_centered(c, mx0 + 82, fy + 13, "Yeniden Başlat", 0xEFF0F1, 240, 1);
        draw_text_centered(c, mx0 + mw - 67, fy + 13, "Kapat", 0xEFF0F1, 245, 1);
        if clicked && rb_hov {
            crate::arch::reboot();
        }
        if clicked && po_hov {
            crate::arch::poweroff();
        }

        // Close on click outside (excluding panel Kickoff button area)
        let (_, py, _, _) = self.panel_rect();
        if clicked && self.launcher_open
            && !(mx >= mx0 && mx <= mx0 + mw && my >= my0 && my <= my0 + mh)
            && !(mx <= mx0 + 48 && my >= py)
        {
            self.launcher_open = false;
        }
    }

    fn render_context_menu(
        &mut self,
        c: &mut Canvas,
        cx: i32,
        cy: i32,
        mx: i32,
        my: i32,
        clicked: bool,
        accent: u32,
        consumed: &mut bool,
    ) {
        let items = [
            "Terminal Aç",
            "Dosya Yöneticisi",
            "Not Defteri",
            "Sistem İzleyici",
            "Sonraki Tema",
            "Blur Aç / Kapat",
            "Sistem Ayarları",
            "Hakkında",
        ];
        let mw = 190;
        let mh = (items.len() as i32) * 28 + 12;
        c.shadow(cx, cy, mw, mh, 10, 10, 85, 4);
        c.glass_panel(cx, cy, mw, mh, 10, 0x1D2024, 215, 0x4D5258, 100, 0, self.prefs.blur_on);

        for (i, label) in items.iter().enumerate() {
            let iy = cy + 6 + (i as i32) * 28;
            let hov = mx >= cx + 6 && mx <= cx + mw - 6 && my >= iy && my <= iy + 24;
            if hov {
                c.round_rect(cx + 6, iy, mw - 12, 24, 5, accent, 120);
            }
            draw_text(c, cx + 14, iy + 4, label, 0xEFF0F1, 245);
            if clicked && hov {
                match i {
                    0 => self.focus_app(AppId::Terminal),
                    1 => self.focus_app(AppId::Files),
                    2 => self.focus_app(AppId::Editor),
                    3 => self.focus_app(AppId::Monitor),
                    4 => {
                        self.prefs.wallpaper = (self.prefs.wallpaper + 1) % 4;
                        self.context_menu = None;
                    }
                    5 => {
                        self.prefs.blur_on = !self.prefs.blur_on;
                        self.context_menu = None;
                    }
                    6 => self.focus_app(AppId::Settings),
                    _ => self.focus_app(AppId::About),
                }
                *consumed = true;
                return;
            }
        }
        if clicked && !(mx >= cx && mx <= cx + mw && my >= cy && my <= cy + mh) {
            self.context_menu = None;
        }
    }
}
