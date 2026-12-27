//! The workspace file: creating, reopening, refusing what is not a
//! workspace of this version, and saved documents. Built as one test binary
//! so the shared helpers compile once.

mod damaged_files;
mod documents;
mod interrupted_writes;
mod lifecycle;
mod support;
