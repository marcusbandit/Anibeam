//! Reads shaped for one screen each. A view asks the core what the desktop asks and keeps
//! what the phone draws, so a library of hundreds crosses in tens of kilobytes. Times are
//! Unix seconds, and a field that is empty or off is left out.

pub mod activity;
pub mod card;
pub mod cast;
pub mod discover;
pub mod downloads;
pub mod find;
pub mod home;
pub mod hosts;
pub mod info;
pub mod library;
pub mod listing;
pub mod netcheck;
pub mod remove;
pub mod schedule;
pub mod settings;
pub mod show;
