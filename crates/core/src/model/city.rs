//! The made-up city: places, roads between them, and the cost of driving.
//!
//! Types for the next steps; nothing uses them yet.

use super::money::Centavos;

/// Index of a place on the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(pub u32);

/// A place: an intersection, a store, or the user's home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    /// Position in meters east of the map origin.
    pub x_m: i32,
    /// Position in meters north of the map origin.
    pub y_m: i32,
}

/// A road between two places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Road {
    pub from: NodeId,
    pub to: NodeId,
    /// Driving length in meters. May be longer than the straight line.
    pub length_m: u32,
    /// If true the road can only be driven from `from` to `to`.
    pub one_way: bool,
}

/// What driving costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FuelProfile {
    /// Fuel used per kilometer, in milliliters. 100 is 10 km per liter.
    pub consumption_ml_per_km: u32,
    pub price_per_liter: Centavos,
}

/// The whole city.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CityMap {
    pub name: String,
    /// The seed the map was generated from. The same seed must always
    /// produce the same map.
    pub seed: u64,
    pub nodes: Vec<Node>,
    pub roads: Vec<Road>,
    /// Where shopping trips start and end.
    pub home: NodeId,
    pub fuel: FuelProfile,
}
