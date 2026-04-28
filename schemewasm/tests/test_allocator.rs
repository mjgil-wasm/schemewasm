use cap::Cap;
use std::alloc;

pub const TEST_ALLOCATION_LIMIT_BYTES: usize = 256 * 1024 * 1024;

#[global_allocator]
static TEST_ALLOCATOR: Cap<alloc::System> = Cap::new(alloc::System, TEST_ALLOCATION_LIMIT_BYTES);
