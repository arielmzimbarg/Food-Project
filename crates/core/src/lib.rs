//! Core of the meal planning tool.
//!
//! - [`model`]: the data model, types only.
//! - [`units`]: units and exact conversions.
//! - [`scaling`]: scaling a recipe to a number of people.
//! - [`format`]: the text format for ingredient and recipe files, with
//!   validation errors that give the file and line.
//!
//! All quantity math is integer math. There is no floating point.

pub mod format;
pub mod model;
pub mod scaling;
pub mod units;
