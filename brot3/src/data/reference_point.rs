use bytemuck::{Pod, Zeroable};
use my_wgsl::WgslCompatible;

use crate::data::WgslVec2;

/// A reference orbit point, shared with the perturbation shader.
///
/// `error` contains the signs of the position's rounding errors; `power` is the
/// high-precision reference power (after pre-modification, before post-modification)
/// rounded to f32. The latter is used for real powers and post-modified algorithms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Zeroable, WgslCompatible, Pod)]
#[repr(C)]
#[repr(align(8))]
pub struct ReferencePoint {
    /// Rounded reference orbit value.
    pub position: WgslVec2,
    /// Signs of the errors in `position`.
    pub error: WgslVec2,
    /// Rounded power of the pre-modified reference point, before post-modification.
    pub power: WgslVec2,
}
