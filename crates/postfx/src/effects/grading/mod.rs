// sorted: one module per grading effect; none reads another
pub mod color_adjustments;
pub mod color_lookup;
pub mod lift_gamma_gain;
pub mod tonemapping;
pub mod white_balance;

#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod prepare_tests;

fn bounded(v: f32, reach: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-reach, reach)
    }
}
