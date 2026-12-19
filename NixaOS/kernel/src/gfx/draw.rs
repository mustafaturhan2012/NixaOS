use crate::gfx::font::{glyph, FONT_H, FONT_W};
use crate::gfx::Canvas;

pub fn draw_text(c: &mut Canvas, x: i32, y: i32, s: &str, rgb: u32, alpha: i32) {
    draw_text_scaled(c, x, y, s, rgb, alpha, 1);
}

pub fn draw_text_shadow(c: &mut Canvas, x: i32, y: i32, s: &str, rgb: u32) {
    draw_text_scaled(c, x + 1, y + 1, s, 0x000000, 140, 1);
    draw_text_scaled(c, x, y, s, rgb, 255, 1);
}

pub fn draw_text_scaled(c: &mut Canvas, x: i32, y: i32, s: &str, rgb: u32, alpha: i32, scale: i32) {
    let sc = scale.max(1);
    let mut cx = x;
    for ch in s.chars() {
        if cx > c.width {
            break;
        }
        if cx + FONT_W * sc >= 0 {
            let rows = glyph(ch);
            for (ry, &bits) in rows.iter().enumerate() {
                if bits == 0 {
                    continue;
                }
                for rx in 0..8 {
                    if (bits & (0x80 >> rx)) != 0 {
                        if sc == 1 {
                            c.put_pixel_alpha(cx + rx, y + ry as i32, rgb, alpha);
                        } else {
                            c.fill_rect_alpha(cx + rx * sc, y + (ry as i32) * sc, sc, sc, rgb, alpha);
                        }
                    }
                }
            }
        }
        cx += FONT_W * sc;
    }
}

pub fn text_width(s: &str, scale: i32) -> i32 {
    (s.chars().count() as i32) * FONT_W * scale.max(1)
}

pub fn draw_circle(c: &mut Canvas, cx: i32, cy: i32, r: i32, rgb: u32, alpha: i32) {
    if r <= 0 || alpha <= 0 {
        return;
    }
    let rf = r as f32;
    for dy in -(r + 1)..=(r + 1) {
        let py = cy + dy;
        if py < 0 || py >= c.height {
            continue;
        }
        for dx in -(r + 1)..=(r + 1) {
            let px = cx + dx;
            if px < 0 || px >= c.width {
                continue;
            }
            let dist = unsafe { crate::gfx::nixa_sqrtf((dx * dx + dy * dy) as f32) };
            let cov = (rf + 0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.01 {
                c.put_pixel_alpha(px, py, rgb, (alpha as f32 * cov) as i32);
            }
        }
    }
}

pub fn draw_ring(c: &mut Canvas, cx: i32, cy: i32, r: f32, thickness: f32, rgb: u32, alpha: i32) {
    if r <= 0.0 || alpha <= 0 {
        return;
    }
    let ri = (r + thickness + 2.0) as i32;
    for dy in -ri..=ri {
        let py = cy + dy;
        if py < 0 || py >= c.height {
            continue;
        }
        for dx in -ri..=ri {
            let px = cx + dx;
            if px < 0 || px >= c.width {
                continue;
            }
            let dist = unsafe { crate::gfx::nixa_sqrtf((dx * dx + dy * dy) as f32) };
            let d = (dist - r).abs() - thickness * 0.5;
            let cov = (0.75 - d).clamp(0.0, 1.0);
            if cov > 0.01 {
                c.put_pixel_alpha(px, py, rgb, (alpha as f32 * cov) as i32);
            }
        }
    }
}

pub fn draw_line(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, rgb: u32, alpha: i32) {
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        c.put_pixel_alpha(x, y, rgb, alpha);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

pub fn draw_thick_line(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, rgb: u32, alpha: i32) {
    draw_line(c, x0, y0, x1, y1, rgb, alpha);
    draw_line(c, x0, y0 + 1, x1, y1 + 1, rgb, alpha / 2);
    draw_line(c, x0 + 1, y0, x1 + 1, y1, rgb, alpha / 2);
}

/// Draw the sleek NixaOS geometric diamond-aurora logo emblem.
pub fn draw_nixa_logo(c: &mut Canvas, cx: i32, cy: i32, size: i32, accent: u32, alpha: i32) {
    let half = size / 2;
    // Outer luminous glow ring
    draw_ring(c, cx, cy, half as f32 + 2.0, 2.0, accent, alpha / 3);
    // Gradient squircle badge
    c.round_rect_vgrad(cx - half, cy - half, size, size, size / 3, accent, 0x6F3BF5, alpha);
    // Inner stylized 'N'
    let s = size / 5;
    let lx = cx - s;
    let rx = cx + s;
    let ty = cy - s - s / 4;
    let by = cy + s + s / 4;
    for i in -1..=1 {
        draw_line(c, lx + i, ty, lx + i, by, 0xFFFFFF, alpha);
        draw_line(c, rx + i, ty, rx + i, by, 0xFFFFFF, alpha);
        draw_line(c, lx + i, ty, rx + i, by, 0xFFFFFF, alpha);
    }
}

/// Draw modern rounded squircle dock icons (pure vector procedural graphics).
pub fn draw_app_icon(c: &mut Canvas, x: i32, y: i32, size: i32, kind: usize, accent: u32) {
    let r = size / 4 + 2;
    // Subtle icon drop shadow
    c.shadow(x, y, size, size, r, 6, 90, 3);
    match kind {
        0 => {
            // Launcher: luminous aurora grid
            c.round_rect_vgrad(x, y, size, size, r, accent, 0x5B3BF5, 245);
            let gs = size / 6;
            let gap = size / 10;
            let ox = x + size / 2 - gs - gap / 2;
            let oy = y + size / 2 - gs - gap / 2;
            c.round_rect(ox, oy, gs, gs, 2, 0xFFFFFF, 240);
            c.round_rect(ox + gs + gap, oy, gs, gs, 2, 0xFFFFFF, 200);
            c.round_rect(ox, oy + gs + gap, gs, gs, 2, 0xFFFFFF, 200);
            c.round_rect(ox + gs + gap, oy + gs + gap, gs, gs, 2, 0xFFFFFF, 240);
        }
        1 => {
            // Terminal: dark obsidian glass + cyan prompt `>_`
            c.round_rect_vgrad(x, y, size, size, r, 0x1E293B, 0x0B1020, 250);
            c.round_rect(x + 2, y + 2, size - 4, size - 4, r - 2, 0x38BDF8, 35);
            let px = x + size / 4;
            let py = y + size / 2;
            draw_thick_line(c, px, py - size / 7, px + size / 6, py, accent, 255);
            draw_thick_line(c, px + size / 6, py, px, py + size / 7, accent, 255);
            c.fill_rect_alpha(px + size / 4, py + size / 8, size / 4, 3, 0xFFFFFF, 235);
        }
        2 => {
            // Files: sleek sky-blue folder
            c.round_rect_vgrad(x, y, size, size, r, 0x2563EB, 0x1D4ED8, 245);
            let fw = (size * 58) / 100;
            let fh = (size * 42) / 100;
            let fx = x + (size - fw) / 2;
            let fy = y + (size - fh) / 2 + 2;
            c.round_rect(fx, fy - 5, fw / 2, 8, 3, 0xBAE6FD, 245);
            c.round_rect_vgrad(fx, fy, fw, fh, 5, 0xE0F2FE, 0x93C5FD, 250);
        }
        3 => {
            // Editor / Notes: warm amber/white sheet with lines
            c.round_rect_vgrad(x, y, size, size, r, 0xF59E0B, 0xD97706, 245);
            let pw = (size * 52) / 100;
            let ph = (size * 60) / 100;
            let px = x + (size - pw) / 2;
            let py = y + (size - ph) / 2;
            c.round_rect(px, py, pw, ph, 4, 0xFFFFFF, 245);
            for i in 0..3 {
                c.fill_rect_alpha(px + 4, py + 6 + i * 6, pw - 8 - (if i == 2 { 5 } else { 0 }), 2, 0x94A3B8, 220);
            }
        }
        4 => {
            // Monitor: emerald/teal pulse graph
            c.round_rect_vgrad(x, y, size, size, r, 0x10B981, 0x0F766E, 245);
            let y0 = y + size / 2 + 3;
            let pts = [
                (x + 7, y0),
                (x + size / 3 - 2, y0),
                (x + size / 2 - 4, y + size / 4 + 2),
                (x + size / 2 + 3, y + (size * 3) / 4 - 4),
                (x + (size * 2) / 3 + 2, y0),
                (x + size - 7, y0),
            ];
            for w in pts.windows(2) {
                draw_thick_line(c, w[0].0, w[0].1, w[1].0, w[1].1, 0xFFFFFF, 250);
            }
        }
        _ => {
            // Settings: slate metallic glass gear
            c.round_rect_vgrad(x, y, size, size, r, 0x64748B, 0x334155, 245);
            let cx = x + size / 2;
            let cy = y + size / 2;
            draw_ring(c, cx, cy, (size as f32) * 0.22, 4.5, 0xF8FAFC, 245);
            draw_circle(c, cx, cy, 4, 0x334155, 255);
            for k in 0..8 {
                let ang = (k as f32) * 0.78539816;
                let tx = cx + (unsafe { crate::gfx::nixa_cosf(ang) } * (size as f32) * 0.28) as i32;
                let ty = cy + (unsafe { crate::gfx::nixa_sinf(ang) } * (size as f32) * 0.28) as i32;
                draw_circle(c, tx, ty, 3, 0xF8FAFC, 240);
            }
        }
    }
    // Glossy top specular sheen on every icon
    c.round_rect(x + 2, y + 2, size - 4, size / 3, r - 2, 0xFFFFFF, 34);
}

/// Crisp modern pointer cursor (macOS/Linux style) with soft drop shadow.
pub fn draw_cursor(c: &mut Canvas, mx: i32, my: i32, clicking: bool, accent: u32) {
    // 13x19 pixel arrow bitmap: 0=empty, 1=outline(dark), 2=fill(white), 3=shadow
    const CURSOR: [&[u8; 13]; 19] = [
        b"1000000000000",
        b"1100000000000",
        b"1210000000000",
        b"1221000000000",
        b"1222100000000",
        b"1222210000000",
        b"1222221000000",
        b"1222222100000",
        b"1222222210000",
        b"1222222221000",
        b"1222222222100",
        b"1222222111110",
        b"1222122100000",
        b"1221012210000",
        b"1210012210000",
        b"1100001221000",
        b"1000001221000",
        b"0000000110000",
        b"0000000000000",
    ];

    if clicking {
        draw_ring(c, mx + 2, my + 2, 10.0, 1.8, accent, 140);
    }

    // Soft drop shadow offset
    for (ry, row) in CURSOR.iter().enumerate() {
        for (rx, &cell) in row.iter().enumerate() {
            if cell != b'0' {
                c.put_pixel_alpha(mx + rx as i32 + 2, my + ry as i32 + 3, 0x000000, 90);
            }
        }
    }

    // Main cursor body
    let outline = if clicking { accent } else { 0x0F172A };
    for (ry, row) in CURSOR.iter().enumerate() {
        for (rx, &cell) in row.iter().enumerate() {
            match cell {
                b'1' => c.put_pixel_alpha(mx + rx as i32, my + ry as i32, outline, 255),
                b'2' => c.put_pixel_alpha(mx + rx as i32, my + ry as i32, 0xFFFFFF, 255),
                _ => {}
            }
        }
    }
}

pub fn draw_text_centered(c: &mut Canvas, cx: i32, y: i32, s: &str, rgb: u32, alpha: i32, scale: i32) {
    let tw = text_width(s, scale);
    draw_text_scaled(c, cx - tw / 2, y, s, rgb, alpha, scale);
}

pub fn draw_folder_mini(c: &mut Canvas, x: i32, y: i32, color: u32) {
    c.round_rect(x, y, 8, 4, 1, color, 240);
    c.round_rect(x, y + 3, 18, 11, 2, color, 235);
    c.round_rect(x + 1, y + 4, 16, 4, 1, 0xFFFFFF, 55);
}

pub fn draw_file_mini(c: &mut Canvas, x: i32, y: i32, color: u32) {
    c.round_rect(x + 2, y, 13, 15, 2, color, 210);
    c.fill_rect_alpha(x + 5, y + 4, 7, 1, 0x0F172A, 190);
    c.fill_rect_alpha(x + 5, y + 7, 7, 1, 0x0F172A, 190);
    c.fill_rect_alpha(x + 5, y + 10, 5, 1, 0x0F172A, 190);
}

pub fn font_height() -> i32 {
    FONT_H
}
