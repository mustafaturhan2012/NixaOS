#include "nixa_gfx.h"

static inline int clamp_i(int v, int lo, int hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

/* Fast integer alpha blend using >> 8 (no division!). */
static inline uint32_t blend_pixel(uint32_t dst, uint32_t src_rgb, int alpha) {
    if (alpha <= 0) return dst;
    if (alpha >= 254) return src_rgb & 0x00FFFFFFu;
    uint32_t a = (uint32_t)alpha;
    uint32_t inv = 256u - a;
    uint32_t drb = dst & 0x00FF00FFu;
    uint32_t dg  = dst & 0x0000FF00u;
    uint32_t srb = src_rgb & 0x00FF00FFu;
    uint32_t sg  = src_rgb & 0x0000FF00u;
    uint32_t rb = ((srb * a + drb * inv) >> 8) & 0x00FF00FFu;
    uint32_t g  = ((sg  * a + dg  * inv) >> 8) & 0x0000FF00u;
    return rb | g;
}

static inline uint32_t bilerp_pixel(
    const uint32_t *buf, int bw, int bh,
    int fx, int fy /* 8.8 fixed point */
) {
    int x0 = fx >> 8;
    int y0 = fy >> 8;
    int tx = fx & 0xFF;
    int ty = fy & 0xFF;
    if (x0 < 0) { x0 = 0; tx = 0; }
    if (y0 < 0) { y0 = 0; ty = 0; }
    if (x0 >= bw) x0 = bw - 1;
    if (y0 >= bh) y0 = bh - 1;
    int x1 = (x0 + 1 < bw) ? x0 + 1 : x0;
    int y1 = (y0 + 1 < bh) ? y0 + 1 : y0;

    const uint32_t *r0 = buf + y0 * bw;
    const uint32_t *r1 = buf + y1 * bw;
    uint32_t p00 = r0[x0], p10 = r0[x1];
    uint32_t p01 = r1[x0], p11 = r1[x1];

    uint32_t itx = 256u - (uint32_t)tx;
    uint32_t ity = 256u - (uint32_t)ty;
    uint32_t w00 = (itx * ity) >> 8;
    uint32_t w10 = ((uint32_t)tx * ity) >> 8;
    uint32_t w01 = (itx * (uint32_t)ty) >> 8;
    uint32_t w11 = 256u - w00 - w10 - w01;

    uint32_t rb = (((p00 & 0x00FF00FFu) * w00 + (p10 & 0x00FF00FFu) * w10 +
                    (p01 & 0x00FF00FFu) * w01 + (p11 & 0x00FF00FFu) * w11) >> 8) & 0x00FF00FFu;
    uint32_t g  = (((p00 & 0x0000FF00u) * w00 + (p10 & 0x0000FF00u) * w10 +
                    (p01 & 0x0000FF00u) * w01 + (p11 & 0x0000FF00u) * w11) >> 8) & 0x0000FF00u;
    return rb | g;
}

static inline float rounded_rect_sdf(float px, float py, float hw, float hh, float r) {
    float qx = (px < 0.0f ? -px : px) - (hw - r);
    float qy = (py < 0.0f ? -py : py) - (hh - r);
    float ox = qx > 0.0f ? qx : 0.0f;
    float oy = qy > 0.0f ? qy : 0.0f;
    float outer = nixa_sqrtf(ox * ox + oy * oy);
    float inner = qx > qy ? qx : qy;
    if (inner > 0.0f) inner = 0.0f;
    return outer + inner - r;
}

void nixa_downsample(
    const uint32_t *src, int src_w, int src_h,
    uint32_t *dst, int dst_w, int dst_h
) {
    if (!src || !dst || src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0) return;
    int step_x = (src_w << 8) / dst_w;
    int step_y = (src_h << 8) / dst_h;
    for (int y = 0; y < dst_h; y++) {
        int sy = (y * step_y + (step_y >> 1)) >> 8;
        if (sy >= src_h) sy = src_h - 1;
        int sy1 = (sy + 1 < src_h) ? sy + 1 : sy;
        const uint32_t *r0 = src + sy * src_w;
        const uint32_t *r1 = src + sy1 * src_w;
        uint32_t *out = dst + y * dst_w;
        for (int x = 0; x < dst_w; x++) {
            int sx = (x * step_x + (step_x >> 1)) >> 8;
            if (sx >= src_w) sx = src_w - 1;
            int sx1 = (sx + 1 < src_w) ? sx + 1 : sx;
            uint32_t a = r0[sx], b = r0[sx1], c = r1[sx], d = r1[sx1];
            uint32_t rb = (((a & 0x00FF00FFu) + (b & 0x00FF00FFu) +
                            (c & 0x00FF00FFu) + (d & 0x00FF00FFu)) >> 2) & 0x00FF00FFu;
            uint32_t g  = (((a & 0x0000FF00u) + (b & 0x0000FF00u) +
                            (c & 0x0000FF00u) + (d & 0x0000FF00u)) >> 2) & 0x0000FF00u;
            out[x] = rb | g;
        }
    }
}

static void box_blur_h(const uint32_t *src, uint32_t *dst, int w, int h, int radius) {
    int div = radius * 2 + 1;
    uint32_t inv_mul = (uint32_t)((1u << 16) / (uint32_t)div);
    for (int y = 0; y < h; y++) {
        const uint32_t *row = src + y * w;
        uint32_t *out = dst + y * w;
        uint32_t first = row[0];
        uint32_t sr = ((first >> 16) & 0xFF) * (uint32_t)(radius + 1);
        uint32_t sg = ((first >> 8) & 0xFF) * (uint32_t)(radius + 1);
        uint32_t sb = (first & 0xFF) * (uint32_t)(radius + 1);

        for (int i = 1; i <= radius; i++) {
            uint32_t p = row[i < w ? i : w - 1];
            sr += (p >> 16) & 0xFF;
            sg += (p >> 8) & 0xFF;
            sb += p & 0xFF;
        }

        for (int x = 0; x < w; x++) {
            uint32_t or_ = (sr * inv_mul) >> 16;
            uint32_t og = (sg * inv_mul) >> 16;
            uint32_t ob = (sb * inv_mul) >> 16;
            out[x] = ((or_ > 255 ? 255 : or_) << 16) |
                     ((og  > 255 ? 255 : og)  << 8)  |
                      (ob  > 255 ? 255 : ob);

            int rx = x + radius + 1;
            int lx = x - radius;
            uint32_t pr = row[rx < w ? rx : w - 1];
            uint32_t pl = row[lx >= 0 ? lx : 0];
            sr += ((pr >> 16) & 0xFF) - ((pl >> 16) & 0xFF);
            sg += ((pr >> 8) & 0xFF) - ((pl >> 8) & 0xFF);
            sb += (pr & 0xFF) - (pl & 0xFF);
        }
    }
}

static void box_blur_v(const uint32_t *src, uint32_t *dst, int w, int h, int radius) {
    int div = radius * 2 + 1;
    uint32_t inv_mul = (uint32_t)((1u << 16) / (uint32_t)div);
    for (int x = 0; x < w; x++) {
        uint32_t first = src[x];
        uint32_t sr = ((first >> 16) & 0xFF) * (uint32_t)(radius + 1);
        uint32_t sg = ((first >> 8) & 0xFF) * (uint32_t)(radius + 1);
        uint32_t sb = (first & 0xFF) * (uint32_t)(radius + 1);

        for (int i = 1; i <= radius; i++) {
            uint32_t p = src[(i < h ? i : h - 1) * w + x];
            sr += (p >> 16) & 0xFF;
            sg += (p >> 8) & 0xFF;
            sb += p & 0xFF;
        }

        for (int y = 0; y < h; y++) {
            uint32_t or_ = (sr * inv_mul) >> 16;
            uint32_t og = (sg * inv_mul) >> 16;
            uint32_t ob = (sb * inv_mul) >> 16;
            dst[y * w + x] = ((or_ > 255 ? 255 : or_) << 16) |
                             ((og  > 255 ? 255 : og)  << 8)  |
                              (ob  > 255 ? 255 : ob);

            int ry = y + radius + 1;
            int ly = y - radius;
            uint32_t pr = src[(ry < h ? ry : h - 1) * w + x];
            uint32_t pl = src[(ly >= 0 ? ly : 0) * w + x];
            sr += ((pr >> 16) & 0xFF) - ((pl >> 16) & 0xFF);
            sg += ((pr >> 8) & 0xFF) - ((pl >> 8) & 0xFF);
            sb += (pr & 0xFF) - (pl & 0xFF);
        }
    }
}

void nixa_blur_rgba(
    uint32_t *buf, uint32_t *tmp,
    int w, int h, int radius, int passes
) {
    if (!buf || !tmp || w <= 2 || h <= 2 || radius <= 0 || passes <= 0) return;
    if (radius > 20) radius = 20;
    for (int p = 0; p < passes; p++) {
        box_blur_h(buf, tmp, w, h, radius);
        box_blur_v(tmp, buf, w, h, radius);
    }
}

void nixa_upscale_bilinear(
    const uint32_t *src, int src_w, int src_h,
    uint32_t *dst, int dst_w, int dst_h
) {
    if (!src || !dst || src_w <= 1 || src_h <= 1 || dst_w <= 0 || dst_h <= 0) return;
    int step_x = ((src_w - 1) << 8) / (dst_w > 1 ? dst_w - 1 : 1);
    int step_y = ((src_h - 1) << 8) / (dst_h > 1 ? dst_h - 1 : 1);
    for (int y = 0; y < dst_h; y++) {
        int fy = y * step_y;
        int y0 = fy >> 8;
        uint32_t ty = (uint32_t)(fy & 0xFF);
        uint32_t ity = 256u - ty;
        int y1 = (y0 + 1 < src_h) ? y0 + 1 : y0;
        const uint32_t *r0 = src + y0 * src_w;
        const uint32_t *r1 = src + y1 * src_w;
        uint32_t *out = dst + y * dst_w;

        int fx = 0;
        for (int x = 0; x < dst_w; x++) {
            int x0 = fx >> 8;
            uint32_t tx = (uint32_t)(fx & 0xFF);
            uint32_t itx = 256u - tx;
            int x1 = (x0 + 1 < src_w) ? x0 + 1 : x0;
            uint32_t p00 = r0[x0], p10 = r0[x1];
            uint32_t p01 = r1[x0], p11 = r1[x1];
            uint32_t w00 = (itx * ity) >> 8;
            uint32_t w10 = (tx * ity) >> 8;
            uint32_t w01 = (itx * ty) >> 8;
            uint32_t w11 = 256u - w00 - w10 - w01;
            uint32_t rb = (((p00 & 0x00FF00FFu) * w00 + (p10 & 0x00FF00FFu) * w10 +
                            (p01 & 0x00FF00FFu) * w01 + (p11 & 0x00FF00FFu) * w11) >> 8) & 0x00FF00FFu;
            uint32_t g  = (((p00 & 0x0000FF00u) * w00 + (p10 & 0x0000FF00u) * w10 +
                            (p01 & 0x0000FF00u) * w01 + (p11 & 0x0000FF00u) * w11) >> 8) & 0x0000FF00u;
            out[x] = rb | g;
            fx += step_x;
        }
    }
}

void nixa_draw_glass_panel(
    uint32_t *fb, int fb_w, int fb_h,
    const uint32_t *blur_buf, int blur_w, int blur_h,
    int x, int y, int w, int h, int radius,
    uint32_t tint_rgb, int tint_alpha,
    uint32_t border_rgb, int border_alpha,
    int sheen_alpha, int use_blur
) {
    if (w <= 0 || h <= 0) return;
    if (radius * 2 > w) radius = w / 2;
    if (radius * 2 > h) radius = h / 2;

    int x0 = clamp_i(x, 0, fb_w);
    int y0 = clamp_i(y, 0, fb_h);
    int x1 = clamp_i(x + w, 0, fb_w);
    int y1 = clamp_i(y + h, 0, fb_h);

    float hw = (float)w * 0.5f;
    float hh = (float)h * 0.5f;
    float cx = (float)x + hw;
    float cy = (float)y + hh;
    float rf = (float)radius;

    uint32_t ta = (uint32_t)clamp_i(tint_alpha, 0, 255);
    uint32_t inv_t = 256u - ta;
    uint32_t t_rb = (tint_rgb & 0x00FF00FFu) * ta;
    uint32_t t_g  = (tint_rgb & 0x0000FF00u) * ta;

    int sx_scale = (blur_w > 1 && fb_w > 1) ? ((blur_w - 1) << 8) / (fb_w - 1) : 0;
    int sy_scale = (blur_h > 1 && fb_h > 1) ? ((blur_h - 1) << 8) / (fb_h - 1) : 0;

    int sheen_h = (h > 4) ? h / 3 : 1;

    for (int py = y0; py < y1; py++) {
        uint32_t *row = fb + py * fb_w;
        int ly = py - y;
        int in_corner_y = (ly < radius + 1 || ly >= h - radius - 1);
        int bfy = py * sy_scale;
        int sheen = 0;
        if (sheen_alpha > 0 && ly < sheen_h) {
            sheen = (sheen_alpha * (sheen_h - ly)) / sheen_h;
        }
        uint32_t sr = (uint32_t)sheen;
        uint32_t s_add = (sr << 16) | (sr << 8) | sr;
        int is_top_or_bot = (ly == 0 || ly == h - 1);

        for (int px = x0; px < x1; px++) {
            int lx = px - x;
            uint32_t base = (use_blur && blur_buf)
                ? bilerp_pixel(blur_buf, blur_w, blur_h, px * sx_scale, bfy)
                : row[px];

            uint32_t rb = (((base & 0x00FF00FFu) * inv_t + t_rb) >> 8) & 0x00FF00FFu;
            uint32_t g  = (((base & 0x0000FF00u) * inv_t + t_g)  >> 8) & 0x0000FF00u;
            uint32_t col = rb | g;

            if (sr > 0) {
                uint32_t r = ((col >> 16) & 0xFF) + sr;
                uint32_t gc = ((col >> 8) & 0xFF) + sr;
                uint32_t b = (col & 0xFF) + sr;
                if (r > 255) r = 255;
                if (gc > 255) gc = 255;
                if (b > 255) b = 255;
                col = (r << 16) | (gc << 8) | b;
                (void)s_add;
            }

            if (in_corner_y && (lx < radius + 1 || lx >= w - radius - 1)) {
                float d = rounded_rect_sdf((float)px + 0.5f - cx, (float)py + 0.5f - cy, hw, hh, rf);
                if (d > 0.7f) continue;
                if (border_alpha > 0 && d > -1.25f && d < 0.5f) {
                    col = blend_pixel(col, border_rgb, border_alpha);
                }
                if (d > -0.5f) {
                    float cov = 0.5f - d;
                    row[px] = blend_pixel(row[px], col, (int)(cov * 255.0f));
                } else {
                    row[px] = col;
                }
            } else {
                if (border_alpha > 0 && (is_top_or_bot || lx == 0 || lx == w - 1)) {
                    int ba = (ly == 0) ? border_alpha + (border_alpha >> 2) : border_alpha;
                    if (ba > 255) ba = 255;
                    col = blend_pixel(col, border_rgb, ba);
                }
                row[px] = col;
            }
        }
    }
}

/* Fast outer-edge-only drop shadow (skips interior completely, zero sqrtf per interior px). */
void nixa_draw_soft_shadow(
    uint32_t *fb, int fb_w, int fb_h,
    int x, int y, int w, int h, int radius,
    int spread, int max_alpha, int offset_y
) {
    if (spread <= 0 || max_alpha <= 0) return;
    if (spread > 16) spread = 16;

    int sy = y + offset_y;
    int ix0 = clamp_i(x, 0, fb_w);
    int iy0 = clamp_i(sy, 0, fb_h);
    int ix1 = clamp_i(x + w, 0, fb_w);
    int iy1 = clamp_i(sy + h, 0, fb_h);

    /* Fast bottom/left/right edge bands without sqrt */
    int ox0 = clamp_i(x - spread, 0, fb_w);
    int oy0 = clamp_i(sy - spread / 2, 0, fb_h);
    int ox1 = clamp_i(x + w + spread, 0, fb_w);
    int oy1 = clamp_i(sy + h + spread, 0, fb_h);

    for (int py = oy0; py < oy1; py++) {
        uint32_t *row = fb + py * fb_w;
        int dy = 0;
        if (py < iy0) dy = iy0 - py;
        else if (py >= iy1) dy = py - (iy1 - 1);
        if (dy > spread) continue;

        for (int px = ox0; px < ox1; px++) {
            int dx = 0;
            if (px < ix0) dx = ix0 - px;
            else if (px >= ix1) dx = px - (ix1 - 1);
            if (dx == 0 && dy == 0) {
                /* Skip entire inner rectangle at once */
                px = ix1 - 1;
                continue;
            }
            int d = dx > dy ? dx : dy;
            if (dx > 0 && dy > 0) d = dx + dy - (d >> 1);
            if (d >= spread) continue;
            int t = spread - d;
            int a = (max_alpha * t * t) / (spread * spread);
            if (a <= 0) continue;
            uint32_t inv = 256u - (uint32_t)a;
            uint32_t p = row[px];
            uint32_t rb = (((p & 0x00FF00FFu) * inv) >> 8) & 0x00FF00FFu;
            uint32_t g  = (((p & 0x0000FF00u) * inv) >> 8) & 0x0000FF00u;
            row[px] = rb | g;
        }
    }
    (void)radius;
}

void nixa_fill_round_rect(
    uint32_t *fb, int fb_w, int fb_h,
    int x, int y, int w, int h, int radius,
    uint32_t rgb, int alpha
) {
    if (w <= 0 || h <= 0 || alpha <= 0) return;
    if (radius * 2 > w) radius = w / 2;
    if (radius * 2 > h) radius = h / 2;

    int x0 = clamp_i(x, 0, fb_w);
    int y0 = clamp_i(y, 0, fb_h);
    int x1 = clamp_i(x + w, 0, fb_w);
    int y1 = clamp_i(y + h, 0, fb_h);

    float hw = (float)w * 0.5f;
    float hh = (float)h * 0.5f;
    float cx = (float)x + hw;
    float cy = (float)y + hh;
    float rf = (float)radius;

    for (int py = y0; py < y1; py++) {
        uint32_t *row = fb + py * fb_w;
        int ly = py - y;
        int cy_edge = (ly < radius + 1 || ly >= h - radius - 1);
        for (int px = x0; px < x1; px++) {
            int lx = px - x;
            if (radius > 0 && cy_edge && (lx < radius + 1 || lx >= w - radius - 1)) {
                float d = rounded_rect_sdf((float)px + 0.5f - cx, (float)py + 0.5f - cy, hw, hh, rf);
                if (d > 0.7f) continue;
                float cov = 0.5f - d;
                if (cov < 0.0f) cov = 0.0f;
                if (cov > 1.0f) cov = 1.0f;
                row[px] = blend_pixel(row[px], rgb, (int)((float)alpha * cov));
            } else {
                row[px] = blend_pixel(row[px], rgb, alpha);
            }
        }
    }
}

void nixa_fill_round_rect_vgrad(
    uint32_t *fb, int fb_w, int fb_h,
    int x, int y, int w, int h, int radius,
    uint32_t top_rgb, uint32_t bot_rgb, int alpha
) {
    if (w <= 0 || h <= 0 || alpha <= 0) return;
    if (radius * 2 > w) radius = w / 2;
    if (radius * 2 > h) radius = h / 2;

    int x0 = clamp_i(x, 0, fb_w);
    int y0 = clamp_i(y, 0, fb_h);
    int x1 = clamp_i(x + w, 0, fb_w);
    int y1 = clamp_i(y + h, 0, fb_h);

    float hw = (float)w * 0.5f;
    float hh = (float)h * 0.5f;
    float cx = (float)x + hw;
    float cy = (float)y + hh;
    float rf = (float)radius;

    int r0 = (top_rgb >> 16) & 0xFF, g0 = (top_rgb >> 8) & 0xFF, b0 = top_rgb & 0xFF;
    int r1 = (bot_rgb >> 16) & 0xFF, g1 = (bot_rgb >> 8) & 0xFF, b1 = bot_rgb & 0xFF;
    int denom = h > 1 ? h - 1 : 1;

    for (int py = y0; py < y1; py++) {
        uint32_t *row = fb + py * fb_w;
        int ly = py - y;
        int t = (ly * 256) / denom;
        int cr = r0 + (((r1 - r0) * t) >> 8);
        int cg = g0 + (((g1 - g0) * t) >> 8);
        int cb = b0 + (((b1 - b0) * t) >> 8);
        uint32_t rgb = ((uint32_t)cr << 16) | ((uint32_t)cg << 8) | (uint32_t)cb;

        int cy_edge = (ly < radius + 1 || ly >= h - radius - 1);
        for (int px = x0; px < x1; px++) {
            int lx = px - x;
            if (radius > 0 && cy_edge && (lx < radius + 1 || lx >= w - radius - 1)) {
                float d = rounded_rect_sdf((float)px + 0.5f - cx, (float)py + 0.5f - cy, hw, hh, rf);
                if (d > 0.7f) continue;
                float cov = 0.5f - d;
                if (cov < 0.0f) cov = 0.0f;
                if (cov > 1.0f) cov = 1.0f;
                row[px] = blend_pixel(row[px], rgb, (int)((float)alpha * cov));
            } else {
                row[px] = blend_pixel(row[px], rgb, alpha);
            }
        }
    }
}

/* Fast 64-bit word copy blit to hardware framebuffer. */
void nixa_blit_fb(
    const uint32_t *src, uint32_t *dst,
    int width, int height, int dst_stride, int is_bgr
) {
    if (!src || !dst) return;
    if (is_bgr) {
        if (width == dst_stride && ((width & 1) == 0)) {
            const uint64_t *s64 = (const uint64_t *)src;
            uint64_t *d64 = (uint64_t *)dst;
            int n64 = (width * height) >> 1;
            for (int i = 0; i < n64; i++) {
                d64[i] = s64[i];
            }
        } else {
            for (int y = 0; y < height; y++) {
                const uint32_t *srow = src + y * width;
                uint32_t *drow = dst + y * dst_stride;
                for (int x = 0; x < width; x++) {
                    drow[x] = srow[x];
                }
            }
        }
    } else {
        for (int y = 0; y < height; y++) {
            const uint32_t *srow = src + y * width;
            uint32_t *drow = dst + y * dst_stride;
            for (int x = 0; x < width; x++) {
                uint32_t p = srow[x];
                drow[x] = ((p & 0x0000FFu) << 16) | (p & 0x00FF00u) | ((p & 0xFF0000u) >> 16);
            }
        }
    }
}
