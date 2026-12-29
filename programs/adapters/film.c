/* A film whose characters do not want to be recognised: a small program built on giflib, as a site that
 * hides faces or number plates would have. It decodes an animated GIF, shows it frame after frame, and
 * draws bars on top.
 *
 * Input: bars, one per line, "first-frame last-frame x y width height", then an empty line, then a GIF.
 * Output: width and height; a checksum of each frame as it is shown, in colour; the last one in full. */
#include <stdlib.h>
#include <string.h>

#include "fj.h"
#include "gif_lib.h"

enum { MOST_BARS = 64, WIDEST = 1024, BAR_COLOUR = 1 };

struct bar { int from, to, x, y, width, height; };

static struct bar bars[MOST_BARS];
static int bar_count;

static int read_input(GifFileType *gif, GifByteType *to, int length) {
  return length <= 0 ? 0 : (int)fj_read(to, length);
}

static char next_character(void) {
  char next;
  if (fj_read(&next, 1) == 0) fj_out_of_scope();
  return next;
}

/* Reads a number and the character after it. */
static int read_number(char first, char end) {
  int number = 0;
  for (; first != end; first = next_character()) {
    if (first < '0' || first > '9' || number > 1000) fj_out_of_scope();
    number = 10 * number + (first - '0');
  }
  return number;
}

static void read_bars(void) {
  for (;;) {
    char first = next_character();
    if (first == '\n') return;
    if (bar_count == MOST_BARS) fj_out_of_scope();
    struct bar *bar = &bars[bar_count++];
    bar->from = read_number(first, ' ');
    bar->to = read_number(next_character(), ' ');
    bar->x = read_number(next_character(), ' ');
    bar->y = read_number(next_character(), ' ');
    bar->width = read_number(next_character(), ' ');
    bar->height = read_number(next_character(), '\n');
  }
}

/* Reads an extension. Returns the colour that lets the frame before show through, or `through` as it was. */
static int read_extension(GifFileType *gif, int through) {
  int function;
  GifByteType *block; /* its length comes first */
  if (DGifGetExtension(gif, &function, &block) != GIF_OK) fj_out_of_scope();
  while (block) {
    if (function == GRAPHICS_EXT_FUNC_CODE && block[0] == 4) through = block[1] & 1 ? block[4] : -1;
    if (DGifGetExtensionNext(gif, &block) != GIF_OK) fj_out_of_scope();
  }
  return through;
}

/* Reads a frame, on top of the ones before. */
static void read_frame(GifFileType *gif, SavedImage *film, int through) {
  if (DGifGetImageDesc(gif) != GIF_OK) fj_out_of_scope();
  GifImageDesc place = gif->Image;
  if (place.Interlace || place.Width < 1 || place.Height < 1 || place.Left + place.Width > gif->SWidth
      || place.Top + place.Height > gif->SHeight) fj_out_of_scope();
  static GifPixelType row[WIDEST];
  for (int y = 0; y < place.Height; y++) {
    if (DGifGetLine(gif, row, place.Width) != GIF_OK) fj_out_of_scope();
    GifByteType *to = film->RasterBits + (place.Top + y) * gif->SWidth + place.Left;
    for (int x = 0; x < place.Width; x++)
      if (row[x] != through) to[x] = row[x];
  }
}

/* FNV-1a, a colour at a time. */
static unsigned checksum(const SavedImage *shown, const ColorMapObject *palette) {
  unsigned colours[256] = {0};
  for (int i = 0; i < palette->ColorCount; i++) {
    const GifColorType *colour = &palette->Colors[i];
    colours[i] = colour->Red << 16 | colour->Green << 8 | colour->Blue;
  }
  unsigned sum = 2166136261u;
  const GifByteType *end = shown->RasterBits + shown->ImageDesc.Width * shown->ImageDesc.Height;
  for (const GifByteType *pixel = shown->RasterBits; pixel < end; pixel++) sum = (sum ^ colours[*pixel]) * 16777619u;
  return sum;
}

int main(void) {
  read_bars();
  int error = 0;
  GifFileType *gif = DGifOpen(NULL, read_input, &error);
  if (!gif || !gif->SColorMap) fj_out_of_scope();
  int width = gif->SWidth, height = gif->SHeight, size = width * height;
  if (width < 1 || height < 1 || width > WIDEST || height > WIDEST) fj_out_of_scope();
  fj_write_int(width);
  fj_write_int(height);

  SavedImage film = {0}, shown = {0};
  film.ImageDesc.Width = shown.ImageDesc.Width = width;
  film.ImageDesc.Height = shown.ImageDesc.Height = height;
  film.RasterBits = calloc(size, 1);
  shown.RasterBits = calloc(size, 1);
  for (int frame = 0, through = -1;;) {
    GifRecordType record;
    if (DGifGetRecordType(gif, &record) != GIF_OK) fj_out_of_scope();
    if (record == TERMINATE_RECORD_TYPE) break;
    if (record == EXTENSION_RECORD_TYPE) {
      through = read_extension(gif, through);
      continue;
    }
    if (record != IMAGE_DESC_RECORD_TYPE) fj_out_of_scope();
    read_frame(gif, &film, through);
    through = -1;
    memcpy(shown.RasterBits, film.RasterBits, size);
    for (int i = 0; i < bar_count; i++) {
      const struct bar *bar = &bars[i];
      if (frame >= bar->from && frame <= bar->to)
        GifDrawRectangle(&shown, bar->x, bar->y, bar->width, bar->height, BAR_COLOUR);
    }
    fj_write_int(checksum(&shown, gif->SColorMap));
    frame++;
  }
  fj_write(shown.RasterBits, size);
  return 0;
}
