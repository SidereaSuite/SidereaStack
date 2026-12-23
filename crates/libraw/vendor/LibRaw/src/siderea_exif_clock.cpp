// Siderea's own addition next to the vendored LibRaw sources, which stay unmodified: reads the EXIF capture clock as the camera wrote it.
//
// LibRaw turns "2026:03:29 02:30:00" into `imgdata.other.timestamp` with mktime in the host's time zone, which cannot be undone
// for a clock reading the host's zone skips (the hour of the spring change reads back an hour late). The EXIF parser hands every tag
// to a callback, so this one keeps the text of DateTimeOriginal / DateTimeDigitized, the two tags LibRaw's timestamp comes from.

#include "../libraw/libraw.h"

#include <cstdio>

namespace {

void captureExifClock(void *context, int tag, int, int length, unsigned int, void *stream, INT64)
{
  if ((tag != 0x9003 && tag != 0x9004) || length < 19 || stream == nullptr || context == nullptr)
    return;
  char text[20] = {0};
  if (static_cast<LibRaw_abstract_datastream *>(stream)->read(text, 19, 1) != 1)
    return;
  // Only a reading LibRaw's own parser accepts too, so the last valid one wins here as it does there.
  int year, month, day, hour, minute, second;
  if (std::sscanf(text, "%d:%d:%d %d:%d:%d", &year, &month, &day, &hour, &minute, &second) != 6)
    return;
  std::snprintf(static_cast<char *>(context), 20, "%s", text);
}

} // namespace

extern "C" void clibraw_capture_exif_clock(libraw_data_t *data, char *buffer)
{
  buffer[0] = 0;
  libraw_set_exifparser_handler(data, captureExifClock, buffer);
}
