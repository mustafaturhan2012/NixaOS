#ifndef NIXA_GFX_H
#define NIXA_GFX_H

#include <stdint.h>

/* Downsample source buffer into quarter/small buffer (fast box average). */
void nixa_downsample(
    const uint32_t *src, int src_w, int src_h,
    uint32_t *dst, int dst_w, int dst_h
);

/* Fast 3-pass separable sliding-window box blur (approximates Gaussian blur).
 * O(W*H) regardless of radius! Uses tmp scratch buffer of size w*h. */
void nixa_blur_rgba(
    uint32_t *buf, uint32_t *tmp,
    int w, int h, int radius, int passes
);

/* Fast bilinear upscale from low-res animated wallpaper buffer to full backbuffer. */
void nixa_upscale_bilinear(
    const uint32_t *src, int src_w, int src_h,
    uint32_t *dst, int dst_w, int dst_h
);

/* Draw a frosted-glass rounded rectangle sampling a blurred background buffer,
 * blending glass tint, subtle inner saturation boost, crisp specular border,
 * and optional inner top sheen. */
void nixa_draw_glass_panel(
    uint32_t *fb, int fb_w, int fb_h,
    const uint32_t *blur_buf, int blur_w, int blur_h,
    int x, int y, int w, int h, int radius,
    uint32_t tint_rgb, int tint_alpha,
    uint32_t border_rgb, int border_alpha,
    int sheen_alpha, int use_blur
);

/* Draw soft multi-ring drop shadow behind a rounded rectangle. */
void nixa_draw_soft_shadow(
    uint32_t *fb, int fb_w, int fb_h,
    int x, int y, int w, int h, int radius,
    int spread, int max_alpha, int offset_y
);

/* Fill an anti-aliased rounded rectangle with alpha blending. */
void nixa_fill_round_rect(
    uint32_t *fb, int fb_w, int fb_h,
    int x, int y, int w, int h, int radius,
    uint32_t rgb, int alpha
);

/* Fill a rounded rectangle with a smooth vertical linear gradient. */
void nixa_fill_round_rect_vgrad(
    uint32_t *fb, int fb_w, int fb_h,
    int x, int y, int w, int h, int radius,
    uint32_t top_rgb, uint32_t bot_rgb, int alpha
);

/* Fast blit from internal 0x00RRGGBB backbuffer to hardware GOP framebuffer. */
void nixa_blit_fb(
    const uint32_t *src, uint32_t *dst,
    int width, int height, int dst_stride, int is_bgr
);

/* Fast animated procedural wallpaper generator in C (-O3).
 * theme: 0 = Aurora, 1 = Midnight Wave, 2 = Cyber Sunset, 3 = Emerald Mist */
void nixa_render_wallpaper(
    uint32_t *dst, int w, int h, float time_s, int theme
);

/* Fast freestanding math helpers */
float nixa_sinf(float x);
float nixa_cosf(float x);
float nixa_sqrtf(float x);
float nixa_smoothstep(float edge0, float edge1, float x);

#endif /* NIXA_GFX_H */
