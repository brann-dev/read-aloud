//! audio.cpp's library: the only place that calls C.
//!
//! What is here gives safe types over the calls that are needed. The library's own rules are at the top of
//! its `audiocpp.h`: handles only, no exception comes out, what it lends stays until the handle that lent it
//! is freed, and one handle is used by one thread at a time, which `&mut` and the missing `Sync` see to.
//! `audiocpp_ours_*` are ours, in scripts/voice-library/ours.cpp.
//!
//! The library is loaded once and stays until the program ends: a graphics driver may have threads in it.

#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

/// What the library must at least be, of its versions 0.x: 0.8 is the one that was read.
const NEEDED: (u32, u32) = (0, 8);

macro_rules! handles {
    ($($name:ident),*) => {$(
        /// A thing of the library's, only ever seen through a pointer.
        #[repr(C)]
        struct $name { _inside: [u8; 0] }
    )*};
}
handles!(RawOptions, RawRegistry, RawModel, RawSession, RawRequest, RawResult);

#[repr(C)]
struct ModelConfig {
    family: *const c_char,
    config: *const c_char,
    weight: *const c_char,
    spec: *const c_char,
}

#[repr(C)]
struct BackendConfig {
    backend: *const c_char,
    device: c_int,
    threads: c_int,
}

#[repr(C)]
struct Listener {
    heard: unsafe extern "C" fn(*mut c_void, *const f32, usize, c_int) -> c_int,
    who: *mut c_void,
}

type EachCard =
    unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *const c_char, *const c_char, i64, i64);
type Log = unsafe extern "C" fn(c_int, *const c_char, *mut c_void);

macro_rules! calls {
    ($($name:ident: fn($($argument:ty),*) $(-> $result:ty)?;)*) => {
        /// The library's functions, by the names they have there after `audiocpp_`.
        struct Calls { $($name: unsafe extern "C" fn($($argument),*) $(-> $result)?,)* }

        impl Calls {
            /// # Safety
            /// `library` has to be audio.cpp's of a version for which the types below are right, and
            /// has to stay loaded for as long as what is returned is used.
            unsafe fn of(library: &libloading::Library) -> Result<Self, libloading::Error> {
                Ok(Self { $(
                    // SAFETY: the caller answers for the library, and the types are those of its header.
                    $name: *unsafe { library.get(concat!("audiocpp_", stringify!($name)).as_bytes()) }?,
                )* })
            }
        }
    };
}
calls! {
    abi_version: fn() -> u32;
    last_error: fn() -> *const c_char;
    log_set: fn(Option<Log>, *mut c_void);
    options_create: fn() -> *mut RawOptions;
    options_set: fn(*mut RawOptions, *const c_char, *const c_char) -> c_int;
    options_free: fn(*mut RawOptions);
    registry_create: fn(*const c_char, *mut *mut RawRegistry) -> c_int;
    registry_free: fn(*mut RawRegistry);
    model_load: fn(*mut RawRegistry, *const c_char, *const ModelConfig, *const RawOptions, *mut *mut RawModel) -> c_int;
    model_free: fn(*mut RawModel);
    session_create: fn(*const RawModel, *const c_char, *const c_char, *const BackendConfig, *const RawOptions, *mut *mut RawSession) -> c_int;
    session_free: fn(*mut RawSession);
    request_create: fn() -> *mut RawRequest;
    request_free: fn(*mut RawRequest);
    request_set_text: fn(*mut RawRequest, *const c_char, *const c_char) -> c_int;
    request_set_option: fn(*mut RawRequest, *const c_char, *const c_char) -> c_int;
    request_set_voice_audio: fn(*mut RawRequest, *const f32, usize, c_int, c_int) -> c_int;
    stream_start: fn(*mut RawSession, *const RawRequest) -> c_int;
    stream_finish: fn(*mut RawSession, *mut *mut RawResult) -> c_int;
    stream_set_event_callback: fn(*mut RawSession, *const c_void, *mut c_void) -> c_int;
    result_free: fn(*mut RawResult);
    ours_listen: fn(*mut RawSession, *const Listener) -> c_int;
    ours_cards: fn(EachCard, *mut c_void) -> c_int;
    ours_print_to_stderr: fn();
    ours_leave: fn(c_int);
}

static CALLS: OnceLock<Calls> = OnceLock::new();

/// The loaded library.
#[derive(Clone, Copy)]
pub struct Library(&'static Calls);

/// Why the library would not do something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// Its number for the reason, `audiocpp_status`.
    pub status: c_int,
    pub reason: String,
}

/// `AUDIOCPP_ERR_INVALID_ARGUMENT`.
pub const INVALID: c_int = 1;
/// `AUDIOCPP_ERR_OUT_OF_MEMORY`.
pub const OUT_OF_MEMORY: c_int = 5;

/// A card, in the library's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardFound {
    pub backend: String,
    pub number: u32,
    pub name: String,
    pub kind: String,
    pub memory: Option<u64>,
    pub free: Option<u64>,
}

#[cfg(target_os = "linux")]
const FILE: &str = "libaudiocpp.so.0";
#[cfg(target_os = "macos")]
const FILE: &str = "libaudiocpp.0.dylib";
#[cfg(windows)]
const FILE: &str = "audiocpp.dll";

impl Library {
    /// Loads it out of `folder`, where its other parts have to lie as well. From then on everything that
    /// is printed goes to standard error.
    pub fn load(folder: &Path) -> Result<Self, String> {
        if CALLS.get().is_none() {
            // Whole, because Windows looks for the other parts beside a library only when it was named so.
            let file = std::path::absolute(folder.join(FILE)).map_err(|error| error.to_string())?;
            // SAFETY: this runs what the library does when it is loaded, and trusts it as much as the program
            // itself: the app names the folder that it was installed with.
            let library = unsafe { open(&file) }.map_err(|error| describe(&error))?;
            // Never unloaded, whatever comes now.
            let library = Box::leak(Box::new(library));
            // SAFETY: `abi_version` has had this form in every version. The others are only called when it
            // names one whose header was read, and later ones of 0.x only add to it. The library stays.
            let calls = unsafe { Calls::of(library) }.map_err(|error| describe(&error))?;
            // SAFETY: it takes nothing and may be called at any time.
            let version = unsafe { (calls.abi_version)() };
            let version = (version >> 16, (version >> 8) & 0xff);
            if version.0 != NEEDED.0 || version.1 < NEEDED.1 {
                return Err(format!(
                    "it is version {}.{} of the interface, not {NEEDED:?}",
                    version.0, version.1
                ));
            }
            // SAFETY: neither keeps anything of ours but the function, which stays.
            unsafe {
                (calls.ours_print_to_stderr)();
                (calls.log_set)(Some(log), null_mut());
            }
            // Two threads that load it at once would find the same.
            let _ = CALLS.set(calls);
        }
        CALLS.get().map(Self).ok_or_else(|| "it was not loaded".to_string())
    }

    /// Every card that the library can work on.
    pub fn cards(self) -> Result<Vec<CardFound>, String> {
        unsafe extern "C" fn each(
            who: *mut c_void,
            backend: *const c_char,
            number: c_int,
            name: *const c_char,
            kind: *const c_char,
            memory: i64,
            free: i64,
        ) {
            // SAFETY: `who` is the list that `cards` hands over below and uses for nothing else until the
            // call is over, and the texts are the library's until this returns.
            let (found, [backend, name, kind]) =
                unsafe { (&mut *who.cast::<Vec<CardFound>>(), [backend, name, kind].map(|text| said(text))) };
            let (memory, free) = (u64::try_from(memory).ok(), u64::try_from(free).ok());
            found.push(CardFound { backend, number: number.unsigned_abs(), name, kind, memory, free });
        }
        let mut found: Vec<CardFound> = Vec::new();
        // SAFETY: `each` takes the pointer for what it is, and is only called before this returns.
        let done = unsafe { (self.0.ours_cards)(each, (&raw mut found).cast()) };
        if done == 0 { Err("the cards could not be asked for".to_string()) } else { Ok(found) }
    }

    fn check(self, status: c_int) -> Result<(), Refused> {
        if status == 0 {
            return Ok(());
        }
        // SAFETY: it may always be asked for, and is copied before anything else is called on this thread.
        let reason = unsafe { said((self.0.last_error)()) };
        Err(Refused { status, reason })
    }

    fn options(self, options: &[(&str, &str)]) -> Result<Options, Refused> {
        // SAFETY: it makes a new handle or gives null, which the calls that take one refuse.
        let made = Options { library: self, raw: unsafe { (self.0.options_create)() } };
        for (key, value) in options {
            let (key, value) = (text(key)?, text(value)?);
            // SAFETY: the handle is ours, and both texts are copied.
            self.check(unsafe { (self.0.options_set)(made.raw, key.as_ptr(), value.as_ptr()) })?;
        }
        Ok(made)
    }
}

/// # Safety
/// As [`libloading::Library::new`].
unsafe fn open(file: &Path) -> Result<libloading::Library, libloading::Error> {
    #[cfg(not(windows))]
    // SAFETY: the caller answers for the library.
    let library = unsafe { libloading::Library::new(file) };
    #[cfg(windows)]
    let library = {
        use libloading::os::windows::{
            LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, Library,
        };
        // Its own folder first, for the other parts, then that of this program, for Microsoft's runtime.
        let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS;
        // SAFETY: the caller answers for the library.
        unsafe { Library::load_with_flags(file, flags) }.map(Into::into)
    };
    library
}

/// Ends the program at once, if the library is there to do it. Otherwise it comes back.
pub fn leave(code: i32) {
    if let Some(calls) = CALLS.get() {
        // SAFETY: it may be called from any thread at any time, and does not come back.
        unsafe { (calls.ours_leave)(code) }
    }
}

struct Options {
    library: Library,
    raw: *mut RawOptions,
}

impl Drop for Options {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is not used after this. Null is allowed.
        unsafe { (self.library.0.options_free)(self.raw) }
    }
}

/// A voice file that is on a card, or in memory, and can speak.
pub struct Session {
    library: Library,
    raw: *mut RawSession,
}

// SAFETY: the library lets a handle go from one thread to another, as long as they do not use it at the
// same time. It is not `Sync`, and only used through `&mut`.
unsafe impl Send for Session {}

impl Session {
    /// Opens `file`, which holds the engine `family`, to hand sound over as it is made.
    pub fn open(
        library: Library,
        family: &str,
        file: &Path,
        (backend, card): (&str, u32),
        options: &[(&str, &str)],
    ) -> Result<Self, OpenError> {
        let calls = library.0;
        let (mut registry, mut model, mut raw) = (null_mut(), null_mut(), null_mut());
        // SAFETY: no file of settings is named, and the pointer to write to is ours.
        library
            .check(unsafe { (calls.registry_create)(null(), &raw mut registry) })
            .map_err(OpenError::Card)?;
        let config = text(family).map_err(OpenError::File)?;
        let config = ModelConfig { family: config.as_ptr(), config: null(), weight: null(), spec: null() };
        let path = file.to_str().ok_or_else(|| refused("its path is no text")).and_then(text);
        let loaded = path.and_then(|path| {
            // SAFETY: the registry was made above, and the texts live until the call is over.
            library.check(unsafe {
                (calls.model_load)(registry, path.as_ptr(), &raw const config, null(), &raw mut model)
            })
        });
        // SAFETY: what is made from it keeps it alive by itself. Null, after a failure, is allowed.
        unsafe { (calls.registry_free)(registry) };
        loaded.map_err(OpenError::File)?;

        // Voices from recordings go the same way as those that are built in.
        let (task, mode) = (c"tts", c"streaming");
        let threads = std::thread::available_parallelism().map_or(4, |threads| threads.get().min(4));
        let session = text(backend).and_then(|backend| {
            let options = library.options(options)?;
            let device = c_int::try_from(card).map_err(|_| refused("there is no card of that number"))?;
            let on = BackendConfig { backend: backend.as_ptr(), device, threads: threads as c_int };
            // SAFETY: the model was loaded above; the texts, `on` and the options live until the call is over.
            library.check(unsafe {
                (calls.session_create)(
                    model,
                    task.as_ptr(),
                    mode.as_ptr(),
                    &raw const on,
                    options.raw,
                    &raw mut raw,
                )
            })
        });
        // SAFETY: the session keeps the model alive by itself.
        unsafe { (calls.model_free)(model) };
        session.map_err(OpenError::Card)?;
        Ok(Self { library, raw })
    }

    /// Speaks `said`, as the voice in `recording` does if there is one, which is mono and has its rate with
    /// it. `heard` is given each stretch of sound with its rate, and says whether to go on. `false` when it
    /// did not want to.
    pub fn speak(
        &mut self,
        said: &str,
        recording: Option<(&[f32], u32)>,
        options: &[(&str, &str)],
        mut heard: &mut dyn FnMut(&[f32], u32) -> bool,
    ) -> Result<bool, Refused> {
        unsafe extern "C" fn on_sound(
            who: *mut c_void,
            samples: *const f32,
            count: usize,
            rate: c_int,
        ) -> c_int {
            // SAFETY: `who` is the `Hearing` that `speak` hands over below and does not touch until the call is
            // over. A panic in here ends the program, as in every `extern "C"` function, and goes no further.
            let hearing = unsafe { &mut *who.cast::<Hearing>() };
            // SAFETY: the library lends so many samples until this returns.
            let samples =
                if count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(samples, count) } };
            hearing.goes_on = hearing.goes_on && (hearing.heard)(samples, rate.unsigned_abs());
            c_int::from(hearing.goes_on)
        }
        struct Hearing<'a, 'b> {
            heard: &'a mut (dyn FnMut(&[f32], u32) -> bool + 'b),
            goes_on: bool,
        }

        let calls = self.library.0;
        // SAFETY: it makes a new handle or gives null, which the calls that take one refuse.
        let request = Request { library: self.library, raw: unsafe { (calls.request_create)() } };
        let (said, language) = (text(said)?, c"en");
        // SAFETY: the handle is ours, and the texts are copied.
        self.library
            .check(unsafe { (calls.request_set_text)(request.raw, said.as_ptr(), language.as_ptr()) })?;
        if let Some((samples, rate)) = recording {
            let rate = c_int::try_from(rate).map_err(|_| refused("a recording at no sensible rate"))?;
            // SAFETY: the handle is ours, the slice has as many samples as it says, and they are copied.
            self.library.check(unsafe {
                (calls.request_set_voice_audio)(request.raw, samples.as_ptr(), samples.len(), rate, 1)
            })?;
        }
        for (key, value) in options {
            let (key, value) = (text(key)?, text(value)?);
            // SAFETY: as above.
            self.library
                .check(unsafe { (calls.request_set_option)(request.raw, key.as_ptr(), value.as_ptr()) })?;
        }

        let mut hearing = Hearing { heard: &mut heard, goes_on: true };
        let listener = Listener { heard: on_sound, who: (&raw mut hearing).cast() };
        // SAFETY: the listener and what it points to stay on this stack until the library has been told to
        // forget them, below, and nothing else uses them until then. The library calls it on this thread,
        // inside `stream_start`.
        let done = unsafe {
            let listens = (calls.ours_listen)(self.raw, &raw const listener);
            let done = if listens == 0 { (calls.stream_start)(self.raw, request.raw) } else { listens };
            self.library.check(done)
        };
        // SAFETY: the session is ours, and no reading is going on.
        unsafe { (calls.stream_set_event_callback)(self.raw, null(), null_mut()) };
        if !hearing.goes_on {
            // The library calls it an error that it was broken off, and is ready for the next one.
            return Ok(false);
        }
        done?;
        let mut whole = null_mut();
        // SAFETY: the reading has ended. All of its sound together is not wanted, and is given back.
        unsafe {
            self.library.check((calls.stream_finish)(self.raw, &raw mut whole))?;
            (calls.result_free)(whole);
        }
        Ok(true)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is not used after this.
        unsafe { (self.library.0.session_free)(self.raw) }
    }
}

struct Request {
    library: Library,
    raw: *mut RawRequest,
}

impl Drop for Request {
    fn drop(&mut self) {
        // SAFETY: the handle is ours and is not used after this. Null is allowed.
        unsafe { (self.library.0.request_free)(self.raw) }
    }
}

/// Which half of opening a voice file did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    File(Refused),
    Card(Refused),
}

/// What the library writes about its work, and ggml about the cards.
unsafe extern "C" fn log(level: c_int, line: *const c_char, _: *mut c_void) {
    /// `AUDIOCPP_LOG_LEVEL_WARN`. Under it is a line for every step.
    const WARNING: c_int = 3;
    if level >= WARNING {
        // SAFETY: the text is the library's until this returns.
        eprint!("{}", unsafe { said(line) });
    }
}

/// # Safety
/// `text` is null, or a text that ends in a zero and stays until this returns.
unsafe fn said(text: *const c_char) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the caller answers for it.
    unsafe { CStr::from_ptr(text) }.to_string_lossy().into_owned()
}

fn text(text: &str) -> Result<CString, Refused> {
    CString::new(text).map_err(|_| refused("a text with a zero in it"))
}

fn refused(reason: &str) -> Refused {
    Refused { status: -1, reason: reason.to_string() }
}

/// With what the system said: `libloading` keeps that apart.
fn describe(error: &libloading::Error) -> String {
    match std::error::Error::source(error) {
        Some(source) => format!("{error}: {source}"),
        None => error.to_string(),
    }
}
