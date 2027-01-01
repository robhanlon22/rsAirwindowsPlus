//! Round coincident peaks on synthesized returns while preserving lower
//! samples exactly. The direct signal never passes through this curve.

pub(super) fn limit_return(value: f64) -> f64 {
    let excess = value.abs() - 0.8;
    if excess > 0. {
        (0.8 + excess / (1. + 25. * excess * excess).sqrt()).copysign(value)
    } else {
        value
    }
}
