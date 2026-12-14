//! Machine learning for Aztek, with no scene in it: reading what a model file is (`inspect`), the models offered for
//! download and fetching them (`catalog`, `fetch`), and running them (`text`, `image`). Tensors and inference are
//! candle's, on the CPU. Runs are done in a process of their own (`worker`, the program `aztek-ml-worker`), so that none
//! can end Aztek; `estimate` says how much memory a run needs before it starts, and `tiny` writes a very small model
//! for checks that need one to run.

pub mod catalog;
pub mod estimate;
pub mod fetch;
pub mod image_gen;
pub mod inspect;
pub mod text;
pub mod tiny;
pub mod worker;

/// What went wrong, in words fit to show.
pub type Result<T> = std::result::Result<T, String>;

pub(crate) fn err<T, E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> Result<T> + '_ {
    move |e| Err(format!("{what}: {e}"))
}

/// Hands memory that was freed back to the system, where the allocator would otherwise keep it for later: after a
/// part of a model is let go, so that the next part does not come on top of it, and at the end of a run, so that a
/// worker kept idle holds its model and little else. Does something with the GNU C library on Linux; elsewhere the
/// allocator is left to itself.
pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        libc::malloc_trim(0);
    }
}
