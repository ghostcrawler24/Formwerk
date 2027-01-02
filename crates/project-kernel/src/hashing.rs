//! The hash by which the kernel compares values in memory instead of keeping them. It holds only
//! within a run of the program and is written nowhere; keys that last are made with blake3.

use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};

pub(crate) fn hash_of(value: impl Hash) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(value)
}
