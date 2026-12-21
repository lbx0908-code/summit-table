//! Read-only compatibility schema for unfinished tournaments. No UI or executable entry.
#![allow(dead_code)]
#[cfg(test)]
mod broadcast;
mod dealer;
mod poker;
pub(crate) mod profile;
mod stats;
mod strategy;
#[cfg(test)]
mod tests;
