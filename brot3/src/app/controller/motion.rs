//! Reduced-resolution rendering while the view is changing
// (c) 2026 Ross Younger

use std::time::{Duration, Instant};

/// How long the view must be unchanged before it is redrawn at full resolution
const SETTLE_TIME: Duration = Duration::from_millis(200);
/// Automatic mode aims to keep the shader time within this while the view is moving
const BUDGET: Duration = Duration::from_millis(33);
const FULL: f32 = 1.0;
const HALF: f32 = 0.5;
const QUARTER: f32 = 0.25;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum MotionResolution {
    #[default]
    Auto,
    Full,
    Half,
    Quarter,
}

/// What to do with the shader this frame
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RenderPlan {
    pub(super) render: bool,
    /// Linear resolution scale
    pub(super) scale: f32,
}

/// The activity seen this frame
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Activity {
    /// The view is changing
    pub(super) moving: bool,
    /// A render is wanted, whether or not the view is changing
    pub(super) redraw: bool,
    /// The user has hold of something, so more movement is likely
    pub(super) held: bool,
}

pub(super) struct Motion {
    pub(super) resolution: MotionResolution,
    pub(super) always_reiterate_moves: bool,
    auto_scale: f32,
    refine_at: Option<Instant>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            resolution: MotionResolution::default(),
            always_reiterate_moves: true,
            // Used until there is a timing to go on
            auto_scale: HALF,
            refine_at: None,
        }
    }
}

impl Motion {
    /// Updates the automatic choice of scale from the time taken by a render at `scale`.
    pub(super) fn record_timing(&mut self, elapsed: Duration, scale: f32) {
        if elapsed.is_zero() {
            return;
        }
        let full_cost = elapsed.as_secs_f32() / (scale * scale);
        let largest_within = |budget: f32| {
            [FULL, HALF]
                .into_iter()
                .find(|s| full_cost * s * s <= budget)
                .unwrap_or(QUARTER)
        };
        let budget = BUDGET.as_secs_f32();
        // Require some headroom before increasing the resolution, to avoid oscillating
        let increase = largest_within(budget * 0.75);
        if increase > self.auto_scale {
            self.auto_scale = increase;
        } else if full_cost * self.auto_scale * self.auto_scale > budget {
            self.auto_scale = largest_within(budget);
        }
    }

    pub(super) fn plan(&mut self, now: Instant, activity: Activity) -> RenderPlan {
        if activity.moving {
            let scale = match self.resolution {
                MotionResolution::Auto => self.auto_scale,
                MotionResolution::Full => FULL,
                MotionResolution::Half => HALF,
                MotionResolution::Quarter => QUARTER,
            };
            self.refine_at = (scale < FULL).then(|| now + SETTLE_TIME);
            return RenderPlan {
                render: true,
                scale,
            };
        }
        let refine = !activity.held && self.refine_at.is_some_and(|t| now >= t);
        let render = activity.redraw || refine;
        if render {
            self.refine_at = None;
        }
        RenderPlan {
            render,
            scale: FULL,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOVING: Activity = Activity {
        moving: true,
        redraw: true,
        held: false,
    };
    const STILL: Activity = Activity {
        moving: false,
        redraw: false,
        held: false,
    };

    fn plan(render: bool, scale: f32) -> RenderPlan {
        RenderPlan { render, scale }
    }

    #[test]
    fn redraws_at_full_resolution_once_settled() {
        let mut m = Motion::default();
        let start = Instant::now();
        assert_eq!(m.plan(start, MOVING), plan(true, HALF));
        assert_eq!(m.plan(start + SETTLE_TIME / 2, STILL), plan(false, FULL));
        let held = Activity {
            held: true,
            ..STILL
        };
        assert_eq!(m.plan(start + SETTLE_TIME, held), plan(false, FULL));
        assert_eq!(m.plan(start + SETTLE_TIME, STILL), plan(true, FULL));
        assert_eq!(m.plan(start + SETTLE_TIME * 2, STILL), plan(false, FULL));
    }

    #[test]
    fn full_resolution_motion_needs_no_refinement() {
        let mut m = Motion {
            resolution: MotionResolution::Full,
            ..Motion::default()
        };
        let start = Instant::now();
        assert_eq!(m.plan(start, MOVING), plan(true, FULL));
        assert_eq!(m.plan(start + SETTLE_TIME, STILL), plan(false, FULL));
    }

    #[test]
    fn automatic_scale_follows_cost() {
        let mut m = Motion::default();
        let mut after = |millis, scale| {
            m.record_timing(Duration::from_millis(millis), scale);
            m.plan(Instant::now(), MOVING).scale
        };
        assert_eq!(after(10, FULL), FULL);
        assert_eq!(after(100, FULL), HALF);
        assert_eq!(after(228, FULL), QUARTER);
        // The same scene, as timed at the reduced scale
        assert_eq!(after(14, QUARTER), QUARTER);
        // Would fit the budget at half resolution, but without the headroom to step up
        assert_eq!(after(110, FULL), QUARTER);
        assert_eq!(after(90, FULL), HALF);
        // Likewise for full resolution
        assert_eq!(after(7, HALF), HALF);
        assert_eq!(after(6, HALF), FULL);
        // A failed timestamp read is ignored
        assert_eq!(after(0, FULL), FULL);
    }
}
