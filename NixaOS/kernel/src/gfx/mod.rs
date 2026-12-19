pub mod draw;
pub mod font;
pub mod wallpaper;

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

extern "C" {
    pub fn nixa_downsample(
        src: *const u32,
        src_w: i32,
        src_h: i32,
        dst: *mut u32,
        dst_w: i32,
        dst_h: i32,
    );
    pub fn nixa_blur_rgba(
        buf: *mut u32,
        tmp: *mut u32,
        w: i32,
        h: i32,
        radius: i32,
        passes: i32,
    );
    pub fn nixa_upscale_bilinear(
        src: *const u32,
        src_w: i32,
        src_h: i32,
        dst: *mut u32,
        dst_w: i32,
        dst_h: i32,
    );
    pub fn nixa_draw_glass_panel(
        fb: *mut u32,
        fb_w: i32,
        fb_h: i32,
        blur_buf: *const u32,
        blur_w: i32,
        blur_h: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        tint_rgb: u32,
        tint_alpha: i32,
        border_rgb: u32,
        border_alpha: i32,
        sheen_alpha: i32,
        use_blur: i32,
    );
    pub fn nixa_draw_soft_shadow(
        fb: *mut u32,
        fb_w: i32,
        fb_h: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        spread: i32,
        max_alpha: i32,
        offset_y: i32,
    );
    pub fn nixa_fill_round_rect(
        fb: *mut u32,
        fb_w: i32,
        fb_h: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        rgb: u32,
        alpha: i32,
    );
    pub fn nixa_fill_round_rect_vgrad(
        fb: *mut u32,
        fb_w: i32,
        fb_h: i32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        top_rgb: u32,
        bot_rgb: u32,
        alpha: i32,
    );
    pub fn nixa_blit_fb(
        src: *const u32,
        dst: *mut u32,
        width: i32,
        height: i32,
        dst_stride: i32,
        is_bgr: i32,
    );
    pub fn nixa_render_wallpaper(dst: *mut u32, w: i32, h: i32, time_s: f32, theme: i32);
    pub fn nixa_sinf(x: f32) -> f32;
    pub fn nixa_cosf(x: f32) -> f32;
    pub fn nixa_sqrtf(x: f32) -> f32;
    pub fn nixa_smoothstep(edge0: f32, edge1: f32, x: f32) -> f32;
}

pub const WP_W: usize = 240;
pub const WP_H: usize = 135;
pub const BLUR_W: usize = 96;
pub const BLUR_H: usize = 54;

pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub stride: i32,
    pub is_bgr: bool,
    pub hw_fb: *mut u32,
    pub back: Vec<u32>,
    pub wp_full: Vec<u32>,
    pub wp_buf: Vec<u32>,
    pub blur_buf: Vec<u32>,
    pub blur_tmp: Vec<u32>,
    last_wp_ms: u64,
    last_theme: i32,
    last_blur_r: i32,
    last_blur_on: bool,
}

impl Canvas {
    pub fn new(hw_fb: *mut u32, w: u32, h: u32, stride: u32, is_bgr: bool) -> Self {
        let pixels = (w as usize) * (h as usize);
        Self {
            width: w as i32,
            height: h as i32,
            stride: stride as i32,
            is_bgr,
            hw_fb,
            back: vec![0x1B1E20u32; pixels],
            wp_full: vec![0x1B1E20u32; pixels],
            wp_buf: vec![0u32; WP_W * WP_H],
            blur_buf: vec![0u32; BLUR_W * BLUR_H],
            blur_tmp: vec![0u32; BLUR_W * BLUR_H],
            last_wp_ms: 0,
            last_theme: -1,
            last_blur_r: -1,
            last_blur_on: false,
        }
    }

    /// Re-render animated wallpaper & blur at ~12 Hz, copy cached full-res wallpaper on every frame!
    /// Gives huge FPS boost while keeping the aurora animation silky smooth.
    pub fn update_wallpaper_and_blur(&mut self, time_s: f32, theme: i32, blur_radius: i32, blur_on: bool) {
        let now = crate::arch::now_ms();
        let need_regen = self.last_theme != theme
            || self.last_blur_r != blur_radius
            || self.last_blur_on != blur_on
            || now.saturating_sub(self.last_wp_ms) >= 90;

        if need_regen {
            self.last_wp_ms = now;
            self.last_theme = theme;
            self.last_blur_r = blur_radius;
            self.last_blur_on = blur_on;
            unsafe {
                nixa_render_wallpaper(self.wp_buf.as_mut_ptr(), WP_W as i32, WP_H as i32, time_s, theme);
                nixa_upscale_bilinear(
                    self.wp_buf.as_ptr(),
                    WP_W as i32,
                    WP_H as i32,
                    self.wp_full.as_mut_ptr(),
                    self.width,
                    self.height,
                );
                if blur_on {
                    nixa_downsample(
                        self.wp_buf.as_ptr(),
                        WP_W as i32,
                        WP_H as i32,
                        self.blur_buf.as_mut_ptr(),
                        BLUR_W as i32,
                        BLUR_H as i32,
                    );
                    let r = (blur_radius / 2).clamp(2, 8);
                    nixa_blur_rgba(
                        self.blur_buf.as_mut_ptr(),
                        self.blur_tmp.as_mut_ptr(),
                        BLUR_W as i32,
                        BLUR_H as i32,
                        r,
                        2,
                    );
                }
            }
        }

        // Ultra-fast copy cached wallpaper into backbuffer (word-aligned copy!)
        self.back.copy_from_slice(&self.wp_full);
    }

    pub fn present(&self) {
        unsafe {
            nixa_blit_fb(
                self.back.as_ptr(),
                self.hw_fb,
                self.width,
                self.height,
                self.stride,
                if self.is_bgr { 1 } else { 0 },
            );
        }
    }

    #[inline(always)]
    pub fn put_pixel_alpha(&mut self, x: i32, y: i32, rgb: u32, alpha: i32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height || alpha <= 0 {
            return;
        }
        let idx = (y * self.width + x) as usize;
        if alpha >= 254 {
            self.back[idx] = rgb & 0x00FF_FFFF;
            return;
        }
        let dst = self.back[idx];
        let a = alpha as u32;
        let inv = 256u32 - a;
        let rb = ((((rgb & 0x00FF_00FF) * a) + ((dst & 0x00FF_00FF) * inv)) >> 8) & 0x00FF_00FF;
        let g = ((((rgb & 0x0000_FF00) * a) + ((dst & 0x0000_FF00) * inv)) >> 8) & 0x0000_FF00;
        self.back[idx] = rb | g;
    }

    #[inline]
    pub fn fill_rect_alpha(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32, alpha: i32) {
        if w <= 0 || h <= 0 || alpha <= 0 {
            return;
        }
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + w).min(self.width) as usize;
        let y1 = (y + h).min(self.height) as usize;
        let stride = self.width as usize;
        if alpha >= 254 {
            let col = rgb & 0x00FF_FFFF;
            for py in y0..y1 {
                let row = &mut self.back[py * stride + x0..py * stride + x1];
                row.fill(col);
            }
            return;
        }
        let a = alpha as u32;
        let inv = 256u32 - a;
        let srb = (rgb & 0x00FF_00FF) * a;
        let sg = (rgb & 0x0000_FF00) * a;
        for py in y0..y1 {
            let row = &mut self.back[py * stride + x0..py * stride + x1];
            for px in row.iter_mut() {
                let dst = *px;
                let rb = ((srb + (dst & 0x00FF_00FF) * inv) >> 8) & 0x00FF_00FF;
                let g = ((sg + (dst & 0x0000_FF00) * inv) >> 8) & 0x0000_FF00;
                *px = rb | g;
            }
        }
    }

    pub fn glass_panel(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        radius: i32,
        tint_rgb: u32,
        tint_alpha: i32,
        border_rgb: u32,
        border_alpha: i32,
        sheen_alpha: i32,
        use_blur: bool,
    ) {
        unsafe {
            nixa_draw_glass_panel(
                self.back.as_mut_ptr(),
                self.width,
                self.height,
                self.blur_buf.as_ptr(),
                BLUR_W as i32,
                BLUR_H as i32,
                x,
                y,
                w,
                h,
                radius,
                tint_rgb,
                tint_alpha,
                border_rgb,
                border_alpha,
                sheen_alpha,
                if use_blur { 1 } else { 0 },
            );
        }
    }

    pub fn shadow(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, spread: i32, max_alpha: i32, offset_y: i32) {
        unsafe {
            nixa_draw_soft_shadow(
                self.back.as_mut_ptr(),
                self.width,
                self.height,
                x,
                y,
                w,
                h,
                radius,
                spread,
                max_alpha,
                offset_y,
            );
        }
    }

    pub fn round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, rgb: u32, alpha: i32) {
        unsafe {
            nixa_fill_round_rect(
                self.back.as_mut_ptr(),
                self.width,
                self.height,
                x,
                y,
                w,
                h,
                radius,
                rgb,
                alpha,
            );
        }
    }

    pub fn round_rect_vgrad(&mut self, x: i32, y: i32, w: i32, h: i32, radius: i32, top: u32, bot: u32, alpha: i32) {
        unsafe {
            nixa_fill_round_rect_vgrad(
                self.back.as_mut_ptr(),
                self.width,
                self.height,
                x,
                y,
                w,
                h,
                radius,
                top,
                bot,
                alpha,
            );
        }
    }
}
