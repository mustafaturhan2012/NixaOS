use crate::gfx::draw::draw_circle;
use crate::gfx::{nixa_cosf, nixa_sinf, Canvas};

#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    radius: i32,
    phase: f32,
    bright: u8,
}

const PARTICLE_COUNT: usize = 16;

pub struct WallpaperFx {
    particles: [Particle; PARTICLE_COUNT],
}

impl WallpaperFx {
    pub fn new() -> Self {
        let mut p = [Particle {
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            radius: 1,
            phase: 0.0,
            bright: 120,
        }; PARTICLE_COUNT];

        // Deterministic pseudo-random stars & soft floating bokeh orbs
        let mut seed: u32 = 0x9E37_79B9;
        let mut next_u32 = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };

        for i in 0..PARTICLE_COUNT {
            let rx = (next_u32() % 1000) as f32 / 1000.0;
            let ry = (next_u32() % 1000) as f32 / 1000.0;
            let vx = ((next_u32() % 100) as f32 - 50.0) * 0.00018;
            let vy = -((next_u32() % 80) as f32 + 12.0) * 0.00022;
            let radius = if i < 6 { 3 } else if i < 16 { 2 } else { 1 };
            let phase = (next_u32() % 628) as f32 * 0.01;
            let bright = (85 + (next_u32() % 140)) as u8;
            p[i] = Particle {
                x: rx,
                y: ry,
                vx,
                vy,
                radius,
                phase,
                bright,
            };
        }

        Self { particles: p }
    }

    pub fn draw_particles(&mut self, c: &mut Canvas, t: f32, dt: f32, accent: u32) {
        let w = c.width as f32;
        let h = c.height as f32;
        for i in 0..PARTICLE_COUNT {
            let pt = &mut self.particles[i];
            pt.x += pt.vx * dt * 60.0;
            pt.y += pt.vy * dt * 60.0;
            if pt.x < -0.02 {
                pt.x = 1.02;
            } else if pt.x > 1.02 {
                pt.x = -0.02;
            }
            if pt.y < -0.02 {
                pt.y = 1.02;
            }
            let twinkle = 0.55 + 0.45 * unsafe { nixa_sinf(t * 1.9 + pt.phase) };
            let alpha = (pt.bright as f32 * twinkle) as i32;
            let px = (pt.x * w + unsafe { nixa_cosf(t * 0.7 + pt.phase) } * 4.0) as i32;
            let py = (pt.y * h) as i32;
            let col = if i % 3 == 0 { accent } else { 0xFFFFFF };
            if pt.radius >= 3 {
                // Soft bokeh halo
                draw_circle(c, px, py, pt.radius + 4, col, alpha / 6);
                draw_circle(c, px, py, pt.radius, col, alpha / 3);
            } else {
                draw_circle(c, px, py, pt.radius, col, alpha);
            }
        }
    }
}

pub fn theme_accent(theme: i32) -> u32 {
    match theme {
        1 => 0x60A5FA, // Midnight Wave
        2 => 0xF472B6, // Cyber Sunset
        3 => 0x34D399, // Emerald Mist
        _ => 0x3DAEE9, // KDE Breeze Blue (default)
    }
}

pub fn theme_name(theme: i32) -> &'static str {
    match theme {
        1 => "Midnight Wave",
        2 => "Cyber Sunset",
        3 => "Emerald Mist",
        _ => "Aurora Cyan",
    }
}
