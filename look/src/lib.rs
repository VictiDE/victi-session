//! Looks' and plugins' packages for VictiDE: what `victi-look`
//! (docs/looks.md) and `victi-plugin` (docs/plugins.md) share — one archive
//! format, one signature, one approval code — and what each does.

pub mod archive;
pub mod export;
pub mod ops;
pub mod plugin;
pub mod shader;
pub mod sign;
// The same file in every VictiDE program: never reformatted here (see its head).
#[rustfmt::skip]
pub mod victi_version;
