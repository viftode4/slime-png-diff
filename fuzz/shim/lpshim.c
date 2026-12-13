// Classic libpng decode to RGBA8 with no gamma, CRC and Adler-32 ignored.
#include <png.h>
#include <setjmp.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

typedef struct {
  const uint8_t *data; size_t len, pos;
  char err[256]; char warn[256]; int nwarn; volatile int in_end;
} lp_ctx;

static void rd(png_structp p, png_bytep out, png_size_t n) {
  lp_ctx *c = (lp_ctx *)png_get_io_ptr(p);
  if (c->len - c->pos < n) png_error(p, "EOF: read past end of input");
  memcpy(out, c->data + c->pos, n); c->pos += n;
}
static void on_err(png_structp p, png_const_charp m) {
  lp_ctx *c = (lp_ctx *)png_get_error_ptr(p);
  strncpy(c->err, m, sizeof c->err - 1);
  png_longjmp(p, 1);
}
static void on_warn(png_structp p, png_const_charp m) {
  lp_ctx *c = (lp_ctx *)png_get_error_ptr(p);
  if (c->nwarn++ == 0 || !strncmp(m, "tRNS", 4)) strncpy(c->warn, m, sizeof c->warn - 1);
}

// returns 0 ok, 1 error, 2 skipped (too big). *out malloc'd on success.
static int lp_impl(int k16, const uint8_t *data, size_t len, uint64_t max_pixels,
              uint8_t **out, uint32_t *w, uint32_t *h, uint32_t *meta,
              char *err, char *warn, int *nwarn) {
  lp_ctx c; memset(&c, 0, sizeof c); c.data = data; c.len = len;
  volatile png_structp p = png_create_read_struct(PNG_LIBPNG_VER_STRING, &c, on_err, on_warn);
  png_infop info = png_create_info_struct(p);
  uint8_t *volatile buf = NULL; png_bytep *volatile rows = NULL;
  volatile int rc = 1;
  *out = NULL; *nwarn = 0;
  if (setjmp(png_jmpbuf(p))) { goto done; }
  png_set_read_fn(p, &c, rd);
  png_set_crc_action(p, PNG_CRC_QUIET_USE, PNG_CRC_QUIET_USE);
#ifdef PNG_IGNORE_ADLER32
  png_set_option(p, PNG_IGNORE_ADLER32, PNG_OPTION_ON);
#endif
  png_set_user_limits(p, 0x7fffffff, 0x7fffffff);
  png_set_chunk_malloc_max(p, 1 << 26); // 64 MB: unlimited made every huge-chunk-length file a libpng OOM (404 artifacts, 6-7 Dec)
  png_read_info(p, info);
  uint32_t W = png_get_image_width(p, info), H = png_get_image_height(p, info);
  int ct = png_get_color_type(p, info), bd = png_get_bit_depth(p, info);
  int il = png_get_interlace_type(p, info);
  *meta = (uint32_t)ct | ((uint32_t)bd << 8) | ((uint32_t)il << 16);
  if ((uint64_t)W * H > max_pixels) { rc = 2; goto done; }
  if (k16 && bd != 16) { rc = 2; goto done; }
  png_set_expand(p);
  if (!k16) png_set_strip_16(p);
  png_set_gray_to_rgb(p);
  png_set_add_alpha(p, 0xffff, PNG_FILLER_AFTER);
  png_set_interlace_handling(p);
  png_read_update_info(p, info);
  size_t rb = png_get_rowbytes(p, info);
  if (rb != (size_t)W * (k16 ? 8 : 4)) { strcpy(c.err, "HARNESS: rowbytes != 4*w"); goto done; }
  buf = malloc((size_t)W * H * (k16 ? 8 : 4) + 1);
  rows = malloc(sizeof(png_bytep) * (H ? H : 1));
  for (uint32_t y = 0; y < H; y++) rows[y] = buf + (size_t)y * rb;
  png_read_image(p, rows);
  *w = W; *h = H; *out = buf; buf = NULL; rc = 0;
  /* Truncated or bad trailing data: image is still shown, but count it as a warning. */
  c.in_end = 1;
  png_read_end(p, NULL);
done:
  if (c.in_end && c.err[0]) { c.nwarn++; if (!c.warn[0]) strncpy(c.warn, c.err, sizeof c.warn - 1); }
  png_destroy_read_struct((png_structpp)&p, &info, NULL);
  free(buf); free(rows);
  strncpy(err, c.err, 255); err[255] = 0;
  strncpy(warn, c.warn, 255); warn[255] = 0;
  *nwarn = c.nwarn;
  return rc;
}
int lp_decode(const uint8_t *d, size_t l, uint64_t m, uint8_t **o, uint32_t *w, uint32_t *h, uint32_t *me, char *e, char *wa, int *n) {
  return lp_impl(0, d, l, m, o, w, h, me, e, wa, n); }
int lp_decode16(const uint8_t *d, size_t l, uint64_t m, uint8_t **o, uint32_t *w, uint32_t *h, uint32_t *me, char *e, char *wa, int *n) {
  return lp_impl(1, d, l, m, o, w, h, me, e, wa, n); }
void lp_free(uint8_t *b) { free(b); }
