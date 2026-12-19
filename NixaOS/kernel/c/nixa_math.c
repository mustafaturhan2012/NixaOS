#include "nixa_gfx.h"

/* Fast range-reduced sine approximation (accurate & zero libm dependency). */
static inline float wrap_pi(float x) {
    const float TWO_PI = 6.28318530718f;
    const float PI = 3.14159265359f;
    const float INV_TWO_PI = 0.15915494309f;
    float k = (float)((int)(x * INV_TWO_PI + (x >= 0.0f ? 0.5f : -0.5f)));
    x -= k * TWO_PI;
    if (x > PI) x -= TWO_PI;
    if (x < -PI) x += TWO_PI;
    return x;
}

float nixa_sinf(float x) {
    x = wrap_pi(x);
    const float B = 1.27323954474f;   /* 4 / pi */
    const float C = -0.40528473456f;  /* -4 / pi^2 */
    float ax = x < 0.0f ? -x : x;
    float y = B * x + C * x * ax;
    float ay = y < 0.0f ? -y : y;
    y = 0.225f * (y * ay - y) + y;
    return y;
}

float nixa_cosf(float x) {
    return nixa_sinf(x + 1.57079632679f);
}

float nixa_sqrtf(float x) {
    if (x <= 0.0f) return 0.0f;
    float guess = x;
    /* Fast IEEE-754 initial reciprocal sqrt approximation */
    union { float f; uint32_t i; } u;
    u.f = x;
    u.i = 0x5f3759dfu - (u.i >> 1);
    float inv = u.f;
    inv = inv * (1.5f - 0.5f * x * inv * inv);
    inv = inv * (1.5f - 0.5f * x * inv * inv);
    guess = x * inv;
    return guess;
}

float nixa_smoothstep(float edge0, float edge1, float x) {
    float t = (x - edge0) / (edge1 - edge0);
    if (t < 0.0f) t = 0.0f;
    if (t > 1.0f) t = 1.0f;
    return t * t * (3.0f - 2.0f * t);
}

static inline float clamp01(float v) {
    return v < 0.0f ? 0.0f : (v > 1.0f ? 1.0f : v);
}

static inline float gauss(float x, float inv_w) {
    float d = x * inv_w;
    float d2 = d * d;
    if (d2 > 9.0f) return 0.0f;
    /* Fast smooth bell curve approximation of exp(-d^2) */
    float t = 1.0f / (1.0f + d2 + 0.48f * d2 * d2 + 0.12f * d2 * d2 * d2);
    return t;
}

static inline uint32_t pack_rgb_f(float r, float g, float b) {
    int ri = (int)(clamp01(r) * 255.0f + 0.5f);
    int gi = (int)(clamp01(g) * 255.0f + 0.5f);
    int bi = (int)(clamp01(b) * 255.0f + 0.5f);
    return ((uint32_t)ri << 16) | ((uint32_t)gi << 8) | (uint32_t)bi;
}

/* Render a stunning animated liquid-aurora / mesh-gradient wallpaper in C! */
void nixa_render_wallpaper(uint32_t *dst, int w, int h, float t, int theme) {
    if (!dst || w <= 0 || h <= 0) return;
    float inv_w = 1.0f / (float)w;
    float inv_h = 1.0f / (float)h;

    /* Per-theme color palette: base sky + 3 flowing aurora/glow ribbons */
    float br0, bg0, bb0, br1, bg1, bb1;
    float c1r, c1g, c1b;
    float c2r, c2g, c2b;
    float c3r, c3g, c3b;

    if (theme == 1) {
        /* Midnight Wave: Deep Indigo / Electric Blue / Violet */
        br0 = 0.025f; bg0 = 0.032f; bb0 = 0.095f;
        br1 = 0.055f; bg1 = 0.045f; bb1 = 0.165f;
        c1r = 0.14f; c1g = 0.55f; c1b = 1.00f;
        c2r = 0.52f; c2g = 0.24f; c2b = 0.98f;
        c3r = 0.08f; c3g = 0.85f; c3b = 0.95f;
    } else if (theme == 2) {
        /* Cyber Sunset: Obsidian Plum / Coral / Magenta / Amber */
        br0 = 0.055f; bg0 = 0.022f; bb0 = 0.085f;
        br1 = 0.145f; bg1 = 0.038f; bb1 = 0.120f;
        c1r = 1.00f; c1g = 0.36f; c1b = 0.42f;
        c2r = 0.78f; c2g = 0.18f; c2b = 0.95f;
        c3r = 1.00f; c3g = 0.68f; c3b = 0.22f;
    } else if (theme == 3) {
        /* Emerald Mist: Deep Pine / Teal / Aurora Mint */
        br0 = 0.015f; bg0 = 0.048f; bb0 = 0.062f;
        br1 = 0.025f; bg1 = 0.095f; bb1 = 0.105f;
        c1r = 0.10f; c1g = 0.92f; c1b = 0.64f;
        c2r = 0.06f; c2g = 0.72f; c2b = 0.92f;
        c3r = 0.45f; c3g = 0.98f; c3b = 0.72f;
    } else {
        /* Aurora (default): Deep Space Obsidian / Cyan / Violet / Rose */
        br0 = 0.022f; bg0 = 0.032f; bb0 = 0.078f;
        br1 = 0.048f; bg1 = 0.038f; bb1 = 0.135f;
        c1r = 0.06f; c1g = 0.86f; c1b = 0.96f;
        c2r = 0.56f; c2g = 0.24f; c2b = 0.98f;
        c3r = 0.96f; c3g = 0.28f; c3b = 0.68f;
    }

    /* Animated floating orb centers */
    float o1x = 0.26f + 0.16f * nixa_sinf(t * 0.41f);
    float o1y = 0.34f + 0.14f * nixa_cosf(t * 0.33f);
    float o2x = 0.74f + 0.14f * nixa_cosf(t * 0.29f);
    float o2y = 0.30f + 0.15f * nixa_sinf(t * 0.37f);
    float o3x = 0.52f + 0.18f * nixa_sinf(t * 0.23f + 1.4f);
    float o3y = 0.76f + 0.10f * nixa_cosf(t * 0.47f);

    float t1 = t * 0.55f;
    float t2 = t * 0.38f;
    float t3 = t * 0.65f;

    /* Precompute wave curves across X for speed */
    float wave1[512];
    float wave2[512];
    float wave3[512];
    int n_x = w < 512 ? w : 512;
    for (int x = 0; x < n_x; x++) {
        float u = (float)x * inv_w;
        wave1[x] = 0.36f + 0.12f * nixa_sinf(u * 5.2f + t1) + 0.06f * nixa_cosf(u * 9.8f - t2 * 1.4f);
        wave2[x] = 0.52f + 0.14f * nixa_cosf(u * 4.1f - t2) + 0.07f * nixa_sinf(u * 8.4f + t1 * 0.8f);
        wave3[x] = 0.68f + 0.11f * nixa_sinf(u * 6.3f + t3 * 0.7f + 2.1f) + 0.05f * nixa_cosf(u * 11.2f + t1);
    }

    for (int y = 0; y < h; y++) {
        float v = (float)y * inv_h;
        float base_r = br0 + (br1 - br0) * v;
        float base_g = bg0 + (bg1 - bg0) * v;
        float base_b = bb0 + (bb1 - bb0) * v;

        /* Subtle vignette factor vertically */
        float vy = (v - 0.5f) * 2.0f;
        float vy2 = vy * vy;

        uint32_t *row = dst + y * w;
        for (int x = 0; x < w; x++) {
            float u = (float)x * inv_w;
            int xi = x < 512 ? x : 511;

            /* 3 silky aurora light ribbons */
            float a1 = gauss(v - wave1[xi], 5.6f) * (0.48f + 0.18f * nixa_sinf(u * 4.0f - t1));
            float a2 = gauss(v - wave2[xi], 4.8f) * (0.44f + 0.18f * nixa_cosf(u * 3.5f + t2));
            float a3 = gauss(v - wave3[xi], 5.2f) * (0.36f + 0.14f * nixa_sinf(u * 5.0f + t3));

            /* 3 soft drifting mesh gradient glow orbs */
            float dx1 = (u - o1x) * 1.45f, dy1 = v - o1y;
            float dx2 = (u - o2x) * 1.45f, dy2 = v - o2y;
            float dx3 = (u - o3x) * 1.45f, dy3 = v - o3y;
            float g1 = 1.0f / (1.0f + (dx1 * dx1 + dy1 * dy1) * 9.5f);
            float g2 = 1.0f / (1.0f + (dx2 * dx2 + dy2 * dy2) * 8.5f);
            float g3 = 1.0f / (1.0f + (dx3 * dx3 + dy3 * dy3) * 9.0f);

            float r = base_r + c1r * (a1 * 0.72f + g1 * 0.42f)
                             + c2r * (a2 * 0.68f + g2 * 0.40f)
                             + c3r * (a3 * 0.62f + g3 * 0.36f);
            float g = base_g + c1g * (a1 * 0.72f + g1 * 0.42f)
                             + c2g * (a2 * 0.68f + g2 * 0.40f)
                             + c3g * (a3 * 0.62f + g3 * 0.36f);
            float b = base_b + c1b * (a1 * 0.72f + g1 * 0.42f)
                             + c2b * (a2 * 0.68f + g2 * 0.40f)
                             + c3b * (a3 * 0.62f + g3 * 0.36f);

            /* Gentle filmic vignette around edges */
            float vx = (u - 0.5f) * 2.0f;
            float vig = 1.0f - 0.22f * (vx * vx * 0.75f + vy2 * 0.75f);
            if (vig < 0.68f) vig = 0.68f;
            r *= vig;
            g *= vig;
            b *= vig;

            /* Subtle soft tone-mapping curve to prevent harsh clipping */
            r = r / (1.0f + r * 0.42f);
            g = g / (1.0f + g * 0.42f);
            b = b / (1.0f + b * 0.42f);

            row[x] = pack_rgb_f(r, g, b);
        }
    }
}
