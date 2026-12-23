//! Safe wrapper over the vendored LibRaw (SIDEREA-241, Swift: `LibRawSession` and the `CLibRaw` target).
//!
//! LibRaw 0.22.2 (`crates/libraw/vendor/LibRaw`, unmodified, shared with the Swift package) is compiled by
//! `build.rs` together with `src/shim.cpp`, a flat C interface, so no LibRaw struct layout is mirrored here. This is the only
//! crate of the workspace with `unsafe` code; everything above it (`stack-io`) is safe Rust and decides what the
//! numbers mean. Every [`RawFile`] owns its LibRaw handle, so files can be decoded on several threads at once.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::path::Path;

#[repr(C)]
struct SrInfo {
    width: i32,
    height: i32,
    top_margin: i32,
    left_margin: i32,
    raw_width: i32,
    raw_height: i32,
    pitch: i32,
    filters: u32,
    is_foveon: i32,
    color_description: [c_char; 8],
    colors: [i32; 16],
    black: u32,
    maximum: u32,
    cblack: [u32; 4],
    pattern_rows: u32,
    pattern_columns: u32,
    cblack_size: u32,
    cam_mul: [f32; 4],
    rgb_cam: [[f32; 3]; 3],
    shutter: f32,
    iso_speed: f32,
    focal_len: f32,
    sensor_temperature: f32,
    camera_temperature: f32,
    timestamp: i64,
    make: [c_char; 64],
    model: [c_char; 64],
}

unsafe extern "C" {
    fn sr_init() -> *mut c_void;
    fn sr_close(data: *mut c_void);
    fn sr_capture_exif_clock(data: *mut c_void, buffer: *mut c_char);
    fn sr_open(data: *mut c_void, path: *const c_void) -> c_int;
    fn sr_unpack(data: *mut c_void) -> c_int;
    fn sr_strerror(code: c_int) -> *const c_char;
    fn sr_cblack(data: *const c_void, index: c_int) -> c_uint;
    fn sr_cblack_capacity() -> c_int;
    fn sr_raw_image(data: *const c_void) -> *const u16;
    fn sr_info(data: *mut c_void, info: *mut SrInfo);
    fn sr_local_time(timestamp: i64, fields: *mut i32) -> c_int;
}

/// LibRaw's status code `LIBRAW_FILE_UNSUPPORTED`: the file is no RAW file, or its camera is unknown.
pub const FILE_UNSUPPORTED: i32 = -2;
/// `LIBRAW_UNSUFFICIENT_MEMORY`.
pub const UNSUFFICIENT_MEMORY: i32 = -100_007;
/// `LIBRAW_DATA_ERROR`.
pub const DATA_ERROR: i32 = -100_008;
/// `LIBRAW_IO_ERROR`.
pub const IO_ERROR: i32 = -100_009;
/// `LIBRAW_TOO_BIG`.
pub const TOO_BIG: i32 = -100_012;

/// A status LibRaw reported instead of 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibRawError {
    pub code: i32,
    /// LibRaw's own English text for the code.
    pub message: String,
}

impl std::fmt::Display for LibRawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "LibRaw: {} ({})", self.message, self.code)
    }
}

impl std::error::Error for LibRawError {}

impl LibRawError {
    fn from_code(code: i32) -> LibRawError {
        // SAFETY: `sr_strerror` returns a pointer to a static NUL-terminated string (or null for no text).
        let message = unsafe {
            let text = sr_strerror(code);
            if text.is_null() {
                String::new()
            } else {
                CStr::from_ptr(text).to_string_lossy().into_owned()
            }
        };
        LibRawError { code, message }
    }

    fn other(message: &str) -> LibRawError {
        LibRawError {
            code: i32::MIN,
            message: message.to_string(),
        }
    }
}

/// What LibRaw knows about an opened file. Black and white levels and the white balance settle while unpacking on some
/// cameras, so read [`RawFile::info`] again after [`RawFile::unpack`].
#[derive(Debug, Clone, PartialEq)]
pub struct RawInfo {
    /// Size of the visible area.
    pub width: usize,
    pub height: usize,
    /// Offset of the visible area inside the raw bitmap.
    pub top_margin: usize,
    pub left_margin: usize,
    pub raw_width: usize,
    pub raw_height: usize,
    /// Distance between two rows of the raw bitmap, in samples.
    pub pitch: usize,
    /// LibRaw's filter word; 0 without a color filter array, 9 for X-Trans.
    pub filters: u32,
    pub is_foveon: bool,
    /// The filter colors, "RGBG" for a Bayer sensor.
    pub color_description: String,
    /// LibRaw's color index (0 red, 1 green, 2 blue, 3 second green) at `(row % 8) * 2 + column % 2`.
    pub colors: [i32; 16],
    pub black: u32,
    pub maximum: u32,
    /// The offset of each color index on top of `black` (`cblack[0...3]`).
    pub color_black: [u32; 4],
    /// A further repeating black pattern, `pattern_rows × pattern_columns` values row by row; empty without one.
    pub pattern_rows: usize,
    pub pattern_columns: usize,
    /// The camera's white balance multipliers (red, green, blue, second green).
    pub camera_multipliers: [f32; 4],
    /// LibRaw's matrix from white-balanced camera RGB to sRGB.
    pub camera_to_srgb: [[f32; 3]; 3],
    /// Shutter time in seconds, 0 or less for a file without one.
    pub shutter: f32,
    pub iso_speed: f32,
    /// Focal length in millimeters, 0 for a file without the tag.
    pub focal_length: f32,
    /// -1000 for a reading the file does not carry.
    pub sensor_temperature: f32,
    pub camera_temperature: f32,
    /// Capture time as LibRaw read it: the camera's clock turned into a timestamp by the host's `mktime`.
    pub timestamp: i64,
    pub make: String,
    pub model: String,
    /// The EXIF capture clock as the camera wrote it ("2026:03:29 02:30:00"); empty without one.
    pub exif_clock: String,
}

/// The raw bitmap of an unpacked file: `raw_height` rows of `pitch` samples.
pub struct RawBitmap<'a> {
    pub samples: &'a [u16],
    pub pitch: usize,
}

/// One opened RAW file; the LibRaw handle is closed when it is dropped, on every path out of a read.
pub struct RawFile {
    handle: *mut c_void,
    /// Filled by LibRaw while it opens the file; the handle keeps a pointer to it, so it lives as long as the handle.
    exif_clock: Box<[c_char; 20]>,
    unpacked: bool,
}

// SAFETY: a handle belongs to exactly one `RawFile` and LibRaw keeps no global state between handles (the library is built
// without LIBRAW_NOTHREADS), so the file may move to another thread. It is not `Sync`: every call needs `&mut` or `&`
// of one owner, and `&RawFile` only reads.
unsafe impl Send for RawFile {}

impl RawFile {
    /// Opens a file and parses its metadata; the sensor data is not decoded yet.
    pub fn open(path: &Path) -> Result<RawFile, LibRawError> {
        // SAFETY: `sr_init` has no preconditions; null means LibRaw ran out of memory.
        let handle = unsafe { sr_init() };
        if handle.is_null() {
            return Err(LibRawError::other("LibRaw could not be initialized"));
        }
        let mut file = RawFile {
            handle,
            exif_clock: Box::new([0; 20]),
            unpacked: false,
        };
        // SAFETY: the handle is valid; the buffer is 20 bytes as the shim requires and outlives the handle (field of `file`).
        unsafe { sr_capture_exif_clock(file.handle, file.exif_clock.as_mut_ptr()) };
        let status = open_path(file.handle, path)?;
        if status != 0 {
            return Err(LibRawError::from_code(status));
        }
        Ok(file)
    }

    /// Decodes the sensor data.
    pub fn unpack(&mut self) -> Result<(), LibRawError> {
        // SAFETY: the handle is valid and was opened.
        let status = unsafe { sr_unpack(self.handle) };
        if status != 0 {
            return Err(LibRawError::from_code(status));
        }
        self.unpacked = true;
        Ok(())
    }

    pub fn info(&self) -> RawInfo {
        // SAFETY: an all-zero `SrInfo` is a valid value (plain numbers and arrays of them).
        let mut raw: SrInfo = unsafe { std::mem::zeroed() };
        // SAFETY: the handle is valid; `raw` is a live `SrInfo` the shim fills completely. The shim takes a non-const
        // handle but only reads from it.
        unsafe { sr_info(self.handle, &mut raw) };
        let pattern_columns = raw.pattern_columns as usize;
        RawInfo {
            width: non_negative(raw.width),
            height: non_negative(raw.height),
            top_margin: non_negative(raw.top_margin),
            left_margin: non_negative(raw.left_margin),
            raw_width: non_negative(raw.raw_width),
            raw_height: non_negative(raw.raw_height),
            pitch: non_negative(raw.pitch),
            filters: raw.filters,
            is_foveon: raw.is_foveon != 0,
            color_description: text(&raw.color_description),
            colors: raw.colors,
            black: raw.black,
            maximum: raw.maximum,
            color_black: raw.cblack,
            pattern_rows: raw.pattern_rows as usize,
            pattern_columns,
            camera_multipliers: raw.cam_mul,
            camera_to_srgb: raw.rgb_cam,
            shutter: raw.shutter,
            iso_speed: raw.iso_speed,
            focal_length: raw.focal_len,
            sensor_temperature: raw.sensor_temperature,
            camera_temperature: raw.camera_temperature,
            timestamp: raw.timestamp,
            make: text(&raw.make),
            model: text(&raw.model),
            exif_clock: text(&*self.exif_clock),
        }
    }

    /// The repeating black pattern of the visible area (`pattern_rows × pattern_columns` values, row by row); empty if the
    /// file has none or LibRaw's table cannot hold it. Valid after [`unpack`](Self::unpack).
    pub fn black_pattern(&self) -> Vec<u32> {
        let info = self.info();
        let count = info.pattern_rows * info.pattern_columns;
        // SAFETY: no preconditions.
        let capacity = unsafe { sr_cblack_capacity() } as usize;
        if count == 0 || 6 + count > capacity {
            return Vec::new();
        }
        (0..count)
            // SAFETY: the handle is valid and the index is below `cblack`'s capacity (checked above).
            .map(|index| unsafe { sr_cblack(self.handle, (6 + index) as c_int) })
            .collect()
    }

    /// The undeveloped bitmap including the masked border; `None` before [`unpack`](Self::unpack) and for files that
    /// decode to RGB or float data instead of a mosaic.
    pub fn raw_bitmap(&self) -> Option<RawBitmap<'_>> {
        if !self.unpacked {
            return None;
        }
        // SAFETY: the handle is valid and unpacked.
        let pointer = unsafe { sr_raw_image(self.handle) };
        if pointer.is_null() {
            return None;
        }
        let info = self.info();
        let length = info.pitch.checked_mul(info.raw_height)?;
        // SAFETY: LibRaw allocated `raw_height` rows of `raw_pitch` bytes (= `pitch` samples) for `raw_image`; the slice
        // borrows `self`, which owns the handle, so the memory lives as long as the slice.
        let samples = unsafe { std::slice::from_raw_parts(pointer, length) };
        Some(RawBitmap {
            samples,
            pitch: info.pitch,
        })
    }
}

impl Drop for RawFile {
    fn drop(&mut self) {
        // SAFETY: the handle is valid and closed exactly once.
        unsafe { sr_close(self.handle) };
    }
}

fn non_negative(value: i32) -> usize {
    usize::try_from(value).unwrap_or(0)
}

fn text(characters: &[c_char]) -> String {
    let bytes: Vec<u8> = characters
        .iter()
        .take_while(|&&character| character != 0)
        .map(|&character| character as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// `fopen` reads a path in the ANSI code page on Windows, so a user name like `Jörg` would fail: Windows gets UTF-16, past
/// MAX_PATH in the extended-length form that takes backslashes only.
#[cfg(windows)]
fn open_path(handle: *mut c_void, path: &Path) -> Result<c_int, LibRawError> {
    use std::os::windows::ffi::OsStrExt;
    let mut text = path.to_string_lossy().into_owned();
    if text.encode_utf16().count() >= 240 && text.chars().nth(1) == Some(':') {
        text = format!("\\\\?\\{}", text.replace('/', "\\"));
    }
    let wide: Vec<u16> = std::ffi::OsStr::new(&text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: the handle is valid; `wide` is NUL-terminated and lives through the call.
    Ok(unsafe { sr_open(handle, wide.as_ptr().cast()) })
}

#[cfg(not(windows))]
fn open_path(handle: *mut c_void, path: &Path) -> Result<c_int, LibRawError> {
    use std::os::unix::ffi::OsStrExt;
    let bytes = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| LibRawError::other("The path contains a NUL byte"))?;
    // SAFETY: the handle is valid; `bytes` is NUL-terminated and lives through the call.
    Ok(unsafe { sr_open(handle, bytes.as_ptr().cast()) })
}

/// The host's local wall clock at a Unix timestamp as (year, month, day, hour, minute, second), or `None` if the host
/// cannot tell. LibRaw turns the camera's clock into a timestamp with the host's `mktime`; this undoes it.
pub fn host_local_time(timestamp: i64) -> Option<[i32; 6]> {
    let mut fields = [0_i32; 6];
    // SAFETY: `fields` has the six entries the shim writes.
    let ok = unsafe { sr_local_time(timestamp, fields.as_mut_ptr()) };
    (ok != 0).then_some(fields)
}
