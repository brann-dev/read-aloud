//! Giving memory back to the system.

/// Has the C library give back what the program has freed. To be called when an engine was closed,
/// which is most of a gigabyte. glibc keeps freed memory in a heap for each thread, and an engine is
/// opened on one thread and speaks on others: with every change of voice quality some 400 MB more
/// stayed with the program. The other systems give back large blocks by themselves.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[allow(unsafe_code)]
pub fn give_back() {
    unsafe extern "C" {
        /// From malloc.h. `pad` is how much to leave at the top of the main heap.
        fn malloc_trim(pad: usize) -> std::ffi::c_int;
    }
    // SAFETY: it may be called at any time and from any thread, takes the locks that it needs, and
    // touches only memory that was freed.
    unsafe {
        malloc_trim(0);
    }
}

#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub fn give_back() {}
