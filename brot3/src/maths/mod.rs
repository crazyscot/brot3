//! Mathematical operations

pub(crate) use crate::data::FloatIsNear;

mod exponentiation;
pub(crate) use exponentiation::real_power_delta;
pub use exponentiation::{
    Exponentiator, Power2, Power3, Power4, Power5, Power6, RealPower, power_delta,
};
