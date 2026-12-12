//! Machine learning for Aztek, with no scene in it: reading what a model file is (`inspect`), the models offered for
//! download and fetching them (`catalog`, `fetch`), and running them (`text`, `image`). Tensors and inference are
//! candle's, on the CPU.

pub mod catalog;
pub mod fetch;
pub mod image_gen;
pub mod inspect;
pub mod text;

/// What went wrong, in words fit to show.
pub type Result<T> = std::result::Result<T, String>;

pub(crate) fn err<T, E: std::fmt::Display>(what: &str) -> impl FnOnce(E) -> Result<T> + '_ {
    move |e| Err(format!("{what}: {e}"))
}
