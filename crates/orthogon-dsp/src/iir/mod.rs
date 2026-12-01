//! The zero-latency (IIR) engine: elliptic quadrature all-pass pair, Linkwitz–Riley focus
//! profile with the infrasonic guard, and the engine running them.

mod engine;
pub mod pair;
pub mod sections;
mod set;

pub use engine::{DITHER, IirEngine};
pub use pair::QuadraturePair;
pub use sections::{Biquad, Profile};
pub use set::{IIR_ORDER_MAX, IIR_ORDER_MIN, IirOrder, IirSet, IirSpec};
