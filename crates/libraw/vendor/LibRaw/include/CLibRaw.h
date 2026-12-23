// Umbrella header of the CLibRaw module: LibRaw's C API (libraw_init, libraw_open_file, libraw_unpack, ...).
// The vendored LibRaw sources next to this folder are used unmodified.
// LibRaw is linked statically on Windows: without this its API would be declared __declspec(dllimport) for importers.
#if defined(_WIN32) && !defined(LIBRAW_NODLL)
#define LIBRAW_NODLL
#endif
#include "../libraw/libraw.h"

// Swift cannot import LibRaw's huge fixed-size arrays (libraw_colordata_t.cblack has 4104 entries),
// so this accessor reads one of them.
static inline unsigned clibraw_cblack(const libraw_data_t *data, int index)
{
  return data->color.cblack[index];
}

// Keeps the EXIF capture clock as text ("2026:03:29 02:30:00") in `buffer` (at least 20 bytes) while LibRaw opens the file; empty
// if the file has none. Call it between libraw_init and libraw_open_file. The buffer must outlive the handle.
#ifdef __cplusplus
extern "C" {
#endif
void clibraw_capture_exif_clock(libraw_data_t *data, char *buffer);
#ifdef __cplusplus
}
#endif
