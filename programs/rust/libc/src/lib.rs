//! The part of the `libc` crate that giflib-rs and its build tools use.
//!
//! On the machine, these functions are implemented by `programs/runtime/runtime.c`.
#![no_std]
#![allow(non_camel_case_types)]

pub use core::ffi::*;

pub type size_t = usize;
pub type intptr_t = isize;

#[repr(C, align(16))]
pub struct max_align_t([u8; 16]);

extern "C" {
    pub fn malloc(size: size_t) -> *mut c_void;
    pub fn calloc(count: size_t, size: size_t) -> *mut c_void;
    pub fn realloc(memory: *mut c_void, size: size_t) -> *mut c_void;
    pub fn free(memory: *mut c_void);
    pub fn close(file: c_int) -> c_int;
}

// Only for bindgen, which runs on the computer that compiles.
#[cfg(unix)]
pub type time_t = c_long;
#[cfg(unix)]
pub const X_OK: c_int = 1;
#[cfg(unix)]
extern "C" {
    pub fn access(path: *const c_char, mode: c_int) -> c_int;
}
