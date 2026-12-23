// Flat C interface over LibRaw for the Rust crate: the Rust side never sees libraw_data_t, so no struct layout is
// mirrored by hand. Every function is a thin wrapper; the decisions are made in Rust.

#include "libraw/libraw.h"

#include <cstdint>
#include <cstring>
#include <ctime>

// Siderea's own file next to the vendored LibRaw sources (CLibRaw/src/siderea_exif_clock.cpp).
extern "C" void clibraw_capture_exif_clock(libraw_data_t *data, char *buffer);

extern "C" {

struct SrInfo {
  int32_t width, height, top_margin, left_margin, raw_width, raw_height;
  // Distance between two rows of the raw bitmap in 16-bit samples.
  int32_t pitch;
  uint32_t filters;
  int32_t is_foveon;
  char color_description[8];
  // libraw_COLOR(row, column) for row 0..8, column 0..2: the period of LibRaw's filter word.
  int32_t colors[16];
  uint32_t black, maximum;
  uint32_t cblack[4];
  // cblack[4] and cblack[5]: size of the repeating black pattern.
  uint32_t pattern_rows, pattern_columns;
  uint32_t cblack_size;
  float cam_mul[4];
  float rgb_cam[3][3];
  float shutter, iso_speed, focal_len, sensor_temperature, camera_temperature;
  int64_t timestamp;
  char make[64], model[64];
};

libraw_data_t *sr_init(void) { return libraw_init(0); }

void sr_close(libraw_data_t *data) { libraw_close(data); }

void sr_capture_exif_clock(libraw_data_t *data, char *buffer) { clibraw_capture_exif_clock(data, buffer); }

// `path` is UTF-8 everywhere but on Windows, where it is a NUL-terminated UTF-16 string: fopen reads the ANSI code page there.
int sr_open(libraw_data_t *data, const void *path) {
#ifdef _WIN32
  return libraw_open_wfile(data, static_cast<const wchar_t *>(path));
#else
  return libraw_open_file(data, static_cast<const char *>(path));
#endif
}

int sr_unpack(libraw_data_t *data) { return libraw_unpack(data); }

const char *sr_strerror(int code) { return libraw_strerror(code); }

unsigned sr_cblack(const libraw_data_t *data, int index) { return data->color.cblack[index]; }

int sr_cblack_capacity(void) { return LIBRAW_CBLACK_SIZE; }

const uint16_t *sr_raw_image(const libraw_data_t *data) { return data->rawdata.raw_image; }

void sr_info(libraw_data_t *data, SrInfo *info) {
  const auto &sizes = data->sizes;
  info->width = sizes.width;
  info->height = sizes.height;
  info->top_margin = sizes.top_margin;
  info->left_margin = sizes.left_margin;
  info->raw_width = sizes.raw_width;
  info->raw_height = sizes.raw_height;
  info->pitch = sizes.raw_pitch > 0 ? sizes.raw_pitch / 2 : sizes.raw_width;
  const auto &idata = data->idata;
  info->filters = idata.filters;
  info->is_foveon = idata.is_foveon;
  std::memset(info->color_description, 0, sizeof info->color_description);
  std::strncpy(info->color_description, idata.cdesc, sizeof info->color_description - 1);
  for (int row = 0; row < 8; row++)
    for (int column = 0; column < 2; column++)
      info->colors[row * 2 + column] = libraw_COLOR(data, row, column);
  const auto &color = data->color;
  info->black = color.black;
  info->maximum = color.maximum;
  for (int index = 0; index < 4; index++) info->cblack[index] = color.cblack[index];
  info->pattern_rows = color.cblack[4];
  info->pattern_columns = color.cblack[5];
  info->cblack_size = LIBRAW_CBLACK_SIZE;
  for (int index = 0; index < 4; index++) info->cam_mul[index] = color.cam_mul[index];
  for (int row = 0; row < 3; row++)
    for (int column = 0; column < 3; column++) info->rgb_cam[row][column] = color.rgb_cam[row][column];
  const auto &other = data->other;
  info->shutter = other.shutter;
  info->iso_speed = other.iso_speed;
  info->focal_len = other.focal_len;
  info->timestamp = static_cast<int64_t>(other.timestamp);
  info->sensor_temperature = data->makernotes.common.SensorTemperature;
  info->camera_temperature = data->makernotes.common.CameraTemperature;
  std::memset(info->make, 0, sizeof info->make);
  std::strncpy(info->make, idata.make, sizeof info->make - 1);
  std::memset(info->model, 0, sizeof info->model);
  std::strncpy(info->model, idata.model, sizeof info->model - 1);
}

// The host's local time of a Unix timestamp as year, month (1-12), day, hour, minute, second; 0 if the host cannot tell.
int sr_local_time(int64_t timestamp, int32_t fields[6]) {
  std::time_t seconds = static_cast<std::time_t>(timestamp);
  std::tm local;
#ifdef _WIN32
  if (localtime_s(&local, &seconds) != 0) return 0;
#else
  if (localtime_r(&seconds, &local) == nullptr) return 0;
#endif
  fields[0] = local.tm_year + 1900;
  fields[1] = local.tm_mon + 1;
  fields[2] = local.tm_mday;
  fields[3] = local.tm_hour;
  fields[4] = local.tm_min;
  fields[5] = local.tm_sec;
  return 1;
}

}
