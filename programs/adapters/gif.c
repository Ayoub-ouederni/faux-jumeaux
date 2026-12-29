/* Compares the GIF decoder of giflib: everything DGifSlurp says about a file.
 *
 * Input: a GIF file. Output: version, error, screen, palettes, images, extensions, pixels.
 *
 * Two differences are deliberate in giflib-rs, so they are left out from the start:
 * - images with a zero dimension, which its README lists under "Known Differentials";
 * - the background colour, which it clamps into the palette (see GOOGLE MODIFICATION in its source).
 */
#include <stdlib.h>

#include "fj.h"
#include "gif_lib.h"

static int read_input(GifFileType *gif, GifByteType *to, int length) {
  return length <= 0 ? 0 : (int)fj_read(to, length);
}

static void write_palette(const ColorMapObject *palette) {
  if (!palette) {
    fj_write_int(-1);
    return;
  }
  fj_write_int(palette->ColorCount);
  fj_write_int(palette->BitsPerPixel);
  fj_write(palette->Colors, palette->ColorCount * sizeof(GifColorType));
}

static void write_image(const SavedImage *image) {
  const GifImageDesc *place = &image->ImageDesc;
  fj_write_int(place->Left);
  fj_write_int(place->Top);
  fj_write_int(place->Width);
  fj_write_int(place->Height);
  fj_write_int(place->Interlace);
  write_palette(place->ColorMap);
  fj_write_int(image->ExtensionBlockCount);
  for (int i = 0; i < image->ExtensionBlockCount; i++) {
    const ExtensionBlock *block = &image->ExtensionBlocks[i];
    fj_write_int(block->Function);
    fj_write_int(block->ByteCount);
    fj_write(block->Bytes, block->ByteCount);
  }
  if (image->RasterBits)
    fj_write(image->RasterBits, place->Width * place->Height);
  else
    fj_write_int(-1);
}

int main(void) {
  int error = 0;
  GifFileType *gif = DGifOpen(NULL, read_input, &error);
  if (!gif) {
    fj_write_int(error);
    return 1;
  }
  /* DGifSlurp drops the image it refuses, but `Image` keeps the last header it read.
   * It starts at 1x1 here, so that a zero can only come from the file. */
  gif->Image.Width = gif->Image.Height = 1;
  int ok = DGifSlurp(gif);
  if (gif->Image.Width <= 0 || gif->Image.Height <= 0) fj_out_of_scope();
  for (int i = 0; i < gif->ImageCount; i++) {
    const GifImageDesc *place = &gif->SavedImages[i].ImageDesc;
    if (place->Width <= 0 || place->Height <= 0) fj_out_of_scope();
  }

  fj_write(DGifGetGifVersion(gif), 6);
  fj_write_int(ok);
  fj_write_int(gif->Error);
  fj_write_int(gif->SWidth);
  fj_write_int(gif->SHeight);
  fj_write_int(gif->SColorResolution);
  fj_write_int(gif->AspectByte);
  write_palette(gif->SColorMap);
  fj_write_int(gif->ImageCount);
  for (int i = 0; i < gif->ImageCount; i++) write_image(&gif->SavedImages[i]);
  return 0;
}
