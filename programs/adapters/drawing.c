/* Compares the drawing functions of giflib: what is on the canvas after one call.
 *
 * Input: 'R' width height x y w h            GifDrawRectangle
 *        'T' width height x y text...        GifDrawText8x8
 *        'B' width height x y border text... GifDrawBoxedText8x8
 * Every number is one signed byte. The canvas is at most 64 x 64.
 * Output: the pixels, row by row. */
#include <stdlib.h>
#include <string.h>

#include "fj.h"
#include "gif_lib.h"

enum { FOREGROUND = 1, BACKGROUND = 2, LONGEST = 64 };

int main(void) {
  signed char input[LONGEST + 1] = {0}; /* always ends with a zero, as a C string must */
  size_t length = fj_read(input, LONGEST);
  int width = input[1], height = input[2], x = input[3], y = input[4];
  if (length < 5 || width < 1 || width > 64 || height < 1 || height > 64) fj_out_of_scope();

  SavedImage canvas = {0};
  canvas.ImageDesc.Width = width;
  canvas.ImageDesc.Height = height;
  canvas.RasterBits = calloc(width, height);

  switch (input[0]) {
    case 'R': GifDrawRectangle(&canvas, x, y, input[5], input[6], FOREGROUND); break;
    case 'T': GifDrawText8x8(&canvas, x, y, (char *)input + 5, FOREGROUND); break;
    case 'B': GifDrawBoxedText8x8(&canvas, x, y, (char *)input + 6, input[5], BACKGROUND, FOREGROUND); break;
    default: fj_out_of_scope();
  }
  fj_write(canvas.RasterBits, width * height);
  return 0;
}
