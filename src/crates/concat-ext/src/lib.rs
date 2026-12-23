// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Extensions: functions added to Concat while it runs, one text file
//! each, kept until the user takes them out.
//!
//! An extension is a script ([`file`]) with a few lines at its head that
//! say what it is and what it asks before it runs. It is shown the open
//! project and makes edits by the same commands the API takes ([`run`]),
//! on a copy: what it did reaches the project as one step, or not at all.
//!
//! It can do nothing else. The language has no file, no network and no
//! program in it, and none is given; the few edits that would bring a file
//! of the machine into the project are refused. It is held to a time and
//! to an amount of memory, so one that never ends is ended, and one that
//! fails is a message.
//!
//! [`shelf`] is the extensions the user has. How to write one is in
//! docs/EXTENSIONS.md.

pub mod file;
pub mod run;
pub mod shelf;

pub use file::{Ask, Head, Value};
pub use run::{Done, Scene, run};
pub use shelf::{Added, Extension, Shelf};

/// What an extension's file name ends with.
pub const SUFFIX: &str = "concatx";
