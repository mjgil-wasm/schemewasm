//! GC module - Garbage collection
//!
//! The garbage collector is implemented in [`crate::heap::Heap`].
//! This module re-exports the relevant types for convenience.

pub use crate::heap::{GCRoots, Heap};
