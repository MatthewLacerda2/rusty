use std::ffi::{c_char, c_int, c_void, CStr};
use std::path::{Path, PathBuf};

use libloading::Library;

use super::device::DeviceKind;

mod copied;

pub const RUSTY_OIDN: &str = "RUSTY_OIDN";

pub const INSTALL: &str = "install Open Image Denoise 2 (Arch: `pacman -S \
    openimagedenoise`; elsewhere the release from github.com/RenderKit/oidn/releases, \
    with RUSTY_OIDN naming its folder)";

const OIDN_FORMAT_FLOAT3: c_int = 3;

/// OIDN's `maxMemoryMB`, past which an image is cleaned in tiles: fixed, never the machine's,
/// so where a chart is cut never varies.
pub const SCRATCH_MB: c_int = 512;

/// Texels of the largest image a device's filter is kept for: a filter keeps its largest
/// image's scratch, so a larger one's is released after.
pub const KEEP_TEXELS: usize = 128 * 128;

type RawDevice = *mut c_void;
type Filter = *mut c_void;
type Buffer = *mut c_void;

const NAMES: &[&str] = &["libOpenImageDenoise.so.2", "libOpenImageDenoise.so"];

/// After the loader's search: `/usr/local`'s.
const FOLDERS: &[&str] = &["/usr/local/lib"];

pub struct Api {
    new_device: unsafe extern "C" fn(c_int) -> RawDevice,
    set_device_int: unsafe extern "C" fn(RawDevice, *const c_char, c_int),
    set_device_bool: unsafe extern "C" fn(RawDevice, *const c_char, bool),
    commit_device: unsafe extern "C" fn(RawDevice),
    release_device: unsafe extern "C" fn(RawDevice),
    device_error: unsafe extern "C" fn(RawDevice, *mut *const c_char) -> c_int,
    new_filter: unsafe extern "C" fn(RawDevice, *const c_char) -> Filter,
    /// `oidnSetSharedFilterImage`: filter, name, data, format, width, height, byte offset,
    /// pixel stride, row stride (a stride of 0: packed).
    set_image: unsafe extern "C" fn(
        Filter,
        *const c_char,
        *mut c_void,
        c_int,
        usize,
        usize,
        usize,
        usize,
        usize,
    ),
    set_bool: unsafe extern "C" fn(Filter, *const c_char, bool),
    set_int: unsafe extern "C" fn(Filter, *const c_char, c_int),
    commit_filter: unsafe extern "C" fn(Filter),
    execute_filter: unsafe extern "C" fn(Filter),
    new_buffer: unsafe extern "C" fn(RawDevice, usize) -> Buffer,
    write_buffer: unsafe extern "C" fn(Buffer, usize, usize, *const c_void),
    read_buffer: unsafe extern "C" fn(Buffer, usize, usize, *mut c_void),
    release_buffer: unsafe extern "C" fn(Buffer),
    set_buffer_image: unsafe extern "C" fn(
        Filter,
        *const c_char,
        Buffer,
        c_int,
        usize,
        usize,
        usize,
        usize,
        usize,
    ),
    release_filter: unsafe extern "C" fn(Filter),
    /// Kept open while the calls above live: they point into it.
    _library: Library,
}

pub struct Device {
    api: &'static Api,
    device: RawDevice,
    filters: [Filter; 2],
    copied: bool,
}

// SAFETY: an OIDN device may be used from any thread, one call at a time; each
// `Device` sits behind its own `Mutex` (`denoise::Oidn`), which gives exactly that.
unsafe impl Send for Device {}

pub fn candidates(explicit: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(at) = explicit {
        match at.is_dir() {
            true => {
                for dir in [at.to_path_buf(), at.join("lib")] {
                    out.extend(NAMES.iter().map(|n| dir.join(n)));
                }
            }
            false => out.push(at.to_path_buf()),
        }
    }
    out.extend(NAMES.iter().map(PathBuf::from));
    for dir in FOLDERS {
        out.extend(NAMES.iter().map(|n| Path::new(dir).join(n)));
    }
    out
}

impl Api {
    pub fn open(candidates: &[PathBuf]) -> Result<Self, String> {
        let mut last = "nothing to try".to_string();
        for path in candidates {
            // SAFETY: OIDN's initialisers only register its devices; a library at
            // a path the user named runs its own code, as any plugin would.
            let bound = unsafe { Library::new(path) }
                .map_err(|e| e.to_string())
                .and_then(Self::bind);
            match bound {
                Ok(api) => return Ok(api),
                Err(e) => last = format!("{}: {e}", path.display()),
            }
        }
        Err(format!("Open Image Denoise not found ({last})"))
    }

    fn bind(library: Library) -> Result<Self, String> {
        // SAFETY: each symbol is read with its `oidn.h` signature, and the
        // pointers are kept beside the library that owns them.
        unsafe {
            macro_rules! get {
                ($name:literal) => {
                    *library
                        .get(concat!($name, "\0").as_bytes())
                        .map_err(|e| format!("{}: {e}", $name))?
                };
            }
            Ok(Self {
                new_device: get!("oidnNewDevice"),
                set_device_int: get!("oidnSetDeviceInt"),
                set_device_bool: get!("oidnSetDeviceBool"),
                commit_device: get!("oidnCommitDevice"),
                release_device: get!("oidnReleaseDevice"),
                device_error: get!("oidnGetDeviceError"),
                new_filter: get!("oidnNewFilter"),
                set_image: get!("oidnSetSharedFilterImage"),
                set_bool: get!("oidnSetFilterBool"),
                set_int: get!("oidnSetFilterInt"),
                commit_filter: get!("oidnCommitFilter"),
                execute_filter: get!("oidnExecuteFilter"),
                new_buffer: get!("oidnNewBuffer"),
                write_buffer: get!("oidnWriteBuffer"),
                read_buffer: get!("oidnReadBuffer"),
                release_buffer: get!("oidnReleaseBuffer"),
                set_buffer_image: get!("oidnSetFilterImage"),
                release_filter: get!("oidnReleaseFilter"),
                _library: library,
            })
        }
    }

    pub fn device(&'static self, threads: Option<u32>) -> Result<Device, String> {
        self.open_device(DeviceKind::Cpu, threads)
    }

    pub fn gpu(&'static self, kind: DeviceKind) -> Result<Device, String> {
        let mut device = self.open_device(kind, None)?;
        device.copied = true;
        Ok(device)
    }

    fn open_device(
        &'static self,
        kind: DeviceKind,
        threads: Option<u32>,
    ) -> Result<Device, String> {
        // SAFETY: a handle from `new_device` is only used through the `Device` that owns
        // it, and set before it is committed; names are C strings.
        let device = unsafe { (self.new_device)(kind.code()) };
        if device.is_null() {
            self.error(device)?;
            return Err(format!("Open Image Denoise has no {kind} device here"));
        }
        let device = Device {
            api: self,
            device,
            filters: [std::ptr::null_mut(); 2],
            copied: false,
        };
        // SAFETY: as above.
        unsafe {
            if kind == DeviceKind::Cpu {
                if let Some(n) = threads {
                    (self.set_device_int)(device.device, c"numThreads".as_ptr(), n as c_int);
                }
                // Never pinned to cores: several devices run beside the bake's workers.
                (self.set_device_bool)(device.device, c"setAffinity".as_ptr(), false);
            }
            (self.commit_device)(device.device);
        }
        self.error(device.device)?;
        Ok(device)
    }

    fn error(&self, device: RawDevice) -> Result<(), String> {
        let mut message: *const c_char = std::ptr::null();
        // SAFETY: OIDN writes a pointer to a string it owns, valid until the
        // device's next call; it is copied out at once.
        let code = unsafe { (self.device_error)(device, &mut message) };
        if code == 0 {
            return Ok(());
        }
        let text = match message.is_null() {
            true => String::new(),
            // SAFETY: a non-null message is a NUL-terminated C string (above).
            false => unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned(),
        };
        Err(format!("Open Image Denoise error {code}: {text}"))
    }
}

impl Device {
    pub fn lightmap(
        &mut self,
        color: &mut [[f32; 3]],
        output: &mut [[f32; 3]],
        size: u32,
        directional: bool,
    ) -> Result<(), String> {
        let n = size as usize;
        if color.len() != n * n || output.len() != n * n {
            return Err(format!("a {n}² image of {} texels", color.len()));
        }
        let filter = self.filter(directional)?;
        match self.copied {
            true => self.run_copied(filter, color, output, n)?,
            // SAFETY: both images are `n`² packed FLOAT3 texels that outlive this
            // execution; the filter is re-committed with them before it runs, so it
            // never reads a previous call's images; names are C strings.
            false => unsafe {
                for (name, image) in [
                    (c"color", color.as_mut_ptr()),
                    (c"output", output.as_mut_ptr()),
                ] {
                    let at = image.cast::<c_void>();
                    let set = self.api.set_image;
                    set(filter, name.as_ptr(), at, OIDN_FORMAT_FLOAT3, n, n, 0, 0, 0);
                }
                (self.api.commit_filter)(filter);
                (self.api.execute_filter)(filter);
            },
        }
        let ran = self.api.error(self.device);
        if n * n > KEEP_TEXELS {
            let slot = &mut self.filters[directional as usize];
            // SAFETY: the filter is this device's own, and its slot is emptied, so
            // nothing uses it again; the next chart makes a fresh one.
            unsafe { (self.api.release_filter)(std::mem::replace(slot, std::ptr::null_mut())) };
        }
        ran
    }

    fn filter(&mut self, directional: bool) -> Result<Filter, String> {
        let slot = &mut self.filters[directional as usize];
        if slot.is_null() {
            // SAFETY: the device is committed and owned by `self`; names are C
            // strings.
            let filter = unsafe { (self.api.new_filter)(self.device, c"RTLightmap".as_ptr()) };
            if filter.is_null() {
                self.api.error(self.device)?;
                return Err("Open Image Denoise has no RTLightmap filter".into());
            }
            // SAFETY: as above, on the filter just made.
            unsafe { (self.api.set_bool)(filter, c"directional".as_ptr(), directional) };
            // SAFETY: as above.
            unsafe { (self.api.set_int)(filter, c"maxMemoryMB".as_ptr(), SCRATCH_MB) };
            *slot = filter;
        }
        Ok(*slot)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: the filters and the device are this `Device`'s own, and nothing
        // uses them after it.
        unsafe {
            for filter in self.filters.into_iter().filter(|f| !f.is_null()) {
                (self.api.release_filter)(filter);
            }
            (self.api.release_device)(self.device);
        }
    }
}
