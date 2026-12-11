//! Encrypted wallet files.
//!
//! [`seal`] and [`open`] convert between a mnemonic and the contents of a wallet file, without
//! access to the file system. [`Registry`] keeps such files in a directory.

mod error;
mod format;
mod name;
#[cfg(unix)]
mod registry;

pub use error::Error;
pub use format::{MAX_PASSWORD_LEN, open, seal};
pub use name::Name;
#[cfg(unix)]
pub use registry::{Listing, Registry};
pub use sigroot_core::Entropy;
pub use sigroot_hd::Mnemonic;
