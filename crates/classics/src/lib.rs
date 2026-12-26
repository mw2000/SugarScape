#![doc = include_str!("../README.md")]

mod exchange;
pub use exchange::{Exchange, Market, Rule};

mod segregation;
pub use segregation::{Board, Move, Segregation};

mod shuffle;
