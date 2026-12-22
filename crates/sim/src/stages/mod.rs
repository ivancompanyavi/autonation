//! The per-tick stages, in the order `Sim::step` runs them (part of the contract).

pub mod belts;
pub mod consumption;
pub mod generation;
pub mod machines;
pub mod networks;
pub mod routing;
pub mod status;
