use bytemuck::{Pod, Zeroable};
use my_wgsl::WgslCompatible;

use crate::data::WgslVec2;

/// A reference orbit point, shared with the perturbation shader.
///
/// `error` contains the signs of the position's rounding errors; `power` is the
/// high-precision reference power rounded to f32. The latter is used for real powers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Zeroable, WgslCompatible, Pod)]
#[repr(C)]
#[repr(align(8))]
pub struct ReferencePoint {
    /// Rounded reference orbit value.
    pub position: WgslVec2,
    /// Signs of the errors in `position`.
    pub error: WgslVec2,
    /// Rounded value of the reference orbit point raised to the exponent.
    pub power: WgslVec2,
}
