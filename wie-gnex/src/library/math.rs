use core::ops::Mul;

use wie_backend::System;
use wie_util::{Result, WieError};

use super::{Argument, Context, ReturnValue, memory::cells};
use crate::vm::Vm;

/// A 16.16 fixed-point number.
#[derive(Clone, Copy, Debug)]
pub struct Fixed(i32);

impl Fixed {
    const FRACTION_BITS: u32 = 16;

    fn checked_div(self, divisor: Self) -> Option<Self> {
        let quotient = (i64::from(self.0) << Self::FRACTION_BITS).checked_div(divisor.0.into())?;
        Some(Self(quotient as i32))
    }
}

impl Mul for Fixed {
    type Output = Self;

    fn mul(self, factor: Self) -> Self {
        Self(((i64::from(self.0) * i64::from(factor.0)) >> Self::FRACTION_BITS) as i32)
    }
}

impl Argument for Fixed {
    fn from_cell(cell: i32) -> Self {
        Self(cell)
    }
}

impl ReturnValue for Fixed {
    fn into_cell(self) -> i32 {
        self.0
    }
}

pub async fn abs(_context: &mut Context<'_>, value: i32) -> Result<i32> {
    tracing::debug!("Abs({value})");

    Ok(value.wrapping_abs())
}

pub async fn sgn(_context: &mut Context<'_>, value: i32) -> Result<i32> {
    tracing::debug!("Sgn({value})");

    Ok(value.signum())
}

pub async fn min(_context: &mut Context<'_>, a: i32, b: i32) -> Result<i32> {
    tracing::debug!("Min({a}, {b})");

    Ok(a.min(b))
}

pub async fn max(_context: &mut Context<'_>, a: i32, b: i32) -> Result<i32> {
    tracing::debug!("Max({a}, {b})");

    Ok(a.max(b))
}

pub async fn min3(_context: &mut Context<'_>, a: i32, b: i32, c: i32) -> Result<i32> {
    tracing::debug!("Min3({a}, {b}, {c})");

    Ok(a.min(b).min(c))
}

pub async fn max3(_context: &mut Context<'_>, a: i32, b: i32, c: i32) -> Result<i32> {
    tracing::debug!("Max3({a}, {b}, {c})");

    Ok(a.max(b).max(c))
}

pub async fn avr(_context: &mut Context<'_>, a: i32, b: i32) -> Result<i32> {
    tracing::debug!("Avr({a}, {b})");

    Ok(((i64::from(a) + i64::from(b)) / 2) as i32)
}

pub async fn avr3(_context: &mut Context<'_>, a: i32, b: i32, c: i32) -> Result<i32> {
    tracing::debug!("Avr3({a}, {b}, {c})");

    Ok(((i64::from(a) + i64::from(b) + i64::from(c)) / 3) as i32)
}

pub async fn sqrt(_context: &mut Context<'_>, value: i32) -> Result<i32> {
    tracing::debug!("Sqrt({value})");

    Ok(libm::sqrt(f64::from(value)) as i32)
}

pub async fn cos100(_context: &mut Context<'_>, degrees: i32) -> Result<i32> {
    tracing::debug!("Cos100({degrees})");

    Ok(libm::round(100.0 * libm::cos(f64::from(degrees).to_radians())) as i32)
}

pub async fn sin100(_context: &mut Context<'_>, degrees: i32) -> Result<i32> {
    tracing::debug!("Sin100({degrees})");

    Ok(libm::round(100.0 * libm::sin(f64::from(degrees).to_radians())) as i32)
}

pub async fn tan100(_context: &mut Context<'_>, degrees: i32) -> Result<i32> {
    tracing::debug!("Tan100({degrees})");

    Ok(libm::round(100.0 * libm::tan(f64::from(degrees).to_radians())) as i32)
}

pub async fn arc_cos100(_context: &mut Context<'_>, value: i32) -> Result<i32> {
    tracing::debug!("ArcCos100({value})");

    Ok(libm::round(libm::acos(f64::from(value) / 100.0).to_degrees()) as i32)
}

pub async fn arc_sin100(_context: &mut Context<'_>, value: i32) -> Result<i32> {
    tracing::debug!("ArcSin100({value})");

    Ok(libm::round(libm::asin(f64::from(value) / 100.0).to_degrees()) as i32)
}

pub async fn arc_tan100(_context: &mut Context<'_>, value: i32) -> Result<i32> {
    tracing::debug!("ArcTan100({value})");

    Ok(libm::round(libm::atan(f64::from(value) / 100.0).to_degrees()) as i32)
}

pub async fn hit_check(_context: &mut Context<'_>, a: i32, b: i32, distance: i32) -> Result<i32> {
    tracing::debug!("HitCheck({a}, {b}, {distance})");

    Ok(i32::from(i64::from(a).abs_diff(i64::from(b)) < distance.max(0) as u64))
}

pub async fn rand_seed(context: &mut Context<'_>, seed: i32) -> Result<()> {
    tracing::debug!("RandSeed({seed})");

    context.system.set_random_state(seed as u32);
    Ok(())
}

pub async fn rand(context: &mut Context<'_>, min: i32, max: i32) -> Result<i32> {
    tracing::debug!("Rand({min}, {max})");

    let seed = next_random(context.system);
    Ok(min.wrapping_add(((u64::from(seed) * (i64::from(max) - i64::from(min)).max(0) as u64) >> 32) as i32))
}

pub async fn rand_ratio(context: &mut Context<'_>, percent: i32) -> Result<i32> {
    tracing::debug!("RandRatio({percent})");

    let seed = next_random(context.system);
    Ok(i32::from(((u64::from(seed) * 100) >> 32) < percent.max(0) as u64))
}

/// Advances the script's linear congruential generator and returns its new state.
fn next_random(system: &System) -> u32 {
    let seed = system.random_state().wrapping_mul(1664525).wrapping_add(1013904223);
    system.set_random_state(seed);
    seed
}

pub async fn find_min(context: &mut Context<'_>, array: i32, size: i32) -> Result<i32> {
    tracing::debug!("FindMin({array}, {size})");

    find_index(context.vm, array, size, |candidate, best| candidate < best)
}

pub async fn find_max(context: &mut Context<'_>, array: i32, size: i32) -> Result<i32> {
    tracing::debug!("FindMax({array}, {size})");

    find_index(context.vm, array, size, |candidate, best| candidate > best)
}

pub async fn find_near(context: &mut Context<'_>, array: i32, size: i32, key: i32) -> Result<i32> {
    tracing::debug!("FindNear({array}, {size}, {key})");

    find_index(context.vm, array, size, |candidate, best| candidate.abs_diff(key) < best.abs_diff(key))
}

/// Returns the index of the first element that no later element is `better` than.
fn find_index(vm: &Vm, array: i32, size: i32, better: impl Fn(i32, i32) -> bool) -> Result<i32> {
    let values = &vm.cells[cells(vm, array, size as usize)?];
    let mut best = 0;
    for i in 1..values.len() {
        if better(values[i], values[best]) {
            best = i;
        }
    }
    Ok(best as i32)
}

pub async fn array_to_var(context: &mut Context<'_>, array: i32, value: i32, size: i32, operation: i32) -> Result<()> {
    tracing::debug!("ArrayToVar({array}, {value}, {size}, {operation})");

    let vm = &mut *context.vm;
    let target = cells(vm, array, size as usize)?;
    for pos in target {
        let result = array_operation(operation, vm.cells[pos], value, value)?;
        vm.cells[pos] = if vm.gnex { result } else { result as i16 as i32 };
    }
    Ok(())
}

pub async fn array_to_array(context: &mut Context<'_>, array: i32, source: i32, size: i32, operation: i32) -> Result<()> {
    tracing::debug!("ArrayToArray({array}, {source}, {size}, {operation})");

    let vm = &mut *context.vm;
    let target = cells(vm, array, size as usize)?;
    let source = cells(vm, source, target.len())?;
    for (pos, source) in target.zip(source) {
        let rhs = vm.cells[source];
        let result = array_operation(operation, vm.cells[pos], rhs, rhs)?;
        vm.cells[pos] = if vm.gnex { result } else { result as i16 as i32 };
    }
    Ok(())
}

pub async fn array_to_array2(context: &mut Context<'_>, array: i32, left: i32, right: i32, size: i32, operation: i32) -> Result<()> {
    tracing::debug!("ArrayToArray2({array}, {left}, {right}, {size}, {operation})");

    let vm = &mut *context.vm;
    let target = cells(vm, array, size as usize)?;
    let left = cells(vm, left, target.len())?;
    let right = cells(vm, right, target.len())?;
    for ((pos, left), right) in target.zip(left).zip(right) {
        let lhs = vm.cells[left];
        let result = array_operation(operation, lhs, vm.cells[right], lhs)?;
        vm.cells[pos] = if vm.gnex { result } else { result as i16 as i32 };
    }
    Ok(())
}

/// Applies an SGS array operation code; the unary codes (copy and logical not) take `unary`.
fn array_operation(code: i32, lhs: i32, rhs: i32, unary: i32) -> Result<i32> {
    Ok(match code {
        0 => unary,
        1 => lhs.wrapping_add(rhs),
        2 => lhs.wrapping_sub(rhs),
        3 => lhs.wrapping_mul(rhs),
        4 | 5 if rhs == 0 => return Err(WieError::FatalError("Division by zero in SGS array operation".into())),
        4 => lhs.wrapping_div(rhs),
        5 => lhs.wrapping_rem(rhs),
        6 => lhs & rhs,
        7 => lhs | rhs,
        8 => i32::from(unary == 0),
        9 => lhs ^ rhs,
        10 => lhs.wrapping_shr(rhs as u32),
        11 => lhs.wrapping_shl(rhs as u32),
        _ => return Err(WieError::FatalError("Unknown SGS array operation".into())),
    })
}

pub async fn make_float(_context: &mut Context<'_>, mantissa: i32, exponent: i32) -> Result<f32> {
    tracing::debug!("MakeFloat({mantissa}, {exponent})");

    Ok(mantissa as f32 * libm::powf(10.0, exponent as f32))
}

pub async fn fixed_to_float(_context: &mut Context<'_>, value: Fixed) -> Result<f32> {
    tracing::debug!("FixedToFloat({value:?})");

    Ok(value.0 as f32 / (1 << Fixed::FRACTION_BITS) as f32)
}

pub async fn float_to_fixed(_context: &mut Context<'_>, value: f32) -> Result<Fixed> {
    tracing::debug!("FloatToFixed({value})");

    Ok(Fixed((value * (1 << Fixed::FRACTION_BITS) as f32) as i32))
}

pub async fn mult64(_context: &mut Context<'_>, a: Fixed, b: Fixed) -> Result<Fixed> {
    tracing::debug!("Mult64({a:?}, {b:?})");

    Ok(a * b)
}

pub async fn div64(_context: &mut Context<'_>, a: Fixed, b: Fixed) -> Result<Fixed> {
    tracing::debug!("Div64({a:?}, {b:?})");

    a.checked_div(b).ok_or_else(|| WieError::FatalError("Division by zero in Div64".into()))
}

pub async fn float_to_int(_context: &mut Context<'_>, value: f32) -> Result<i32> {
    tracing::debug!("FloatToInt({value})");

    Ok(value as i32)
}

pub async fn neg_float(_context: &mut Context<'_>, value: f32) -> Result<f32> {
    tracing::debug!("NegFloat({value})");

    Ok(-value)
}

pub async fn float_abs(_context: &mut Context<'_>, value: f32) -> Result<f32> {
    tracing::debug!("FloatAbs({value})");

    Ok(value.abs())
}

pub async fn float_cos(_context: &mut Context<'_>, radians: f32) -> Result<f32> {
    tracing::debug!("FloatCos({radians})");

    Ok(libm::cosf(radians))
}

pub async fn float_sin(_context: &mut Context<'_>, radians: f32) -> Result<f32> {
    tracing::debug!("FloatSin({radians})");

    Ok(libm::sinf(radians))
}

pub async fn float_tan(_context: &mut Context<'_>, radians: f32) -> Result<f32> {
    tracing::debug!("FloatTan({radians})");

    Ok(libm::tanf(radians))
}

pub async fn float_sqrt(_context: &mut Context<'_>, value: f32) -> Result<f32> {
    tracing::debug!("FloatSqrt({value})");

    Ok(libm::sqrtf(value))
}

pub async fn float_arc_cos(_context: &mut Context<'_>, value: f32) -> Result<f32> {
    tracing::debug!("FloatArcCos({value})");

    Ok(libm::acosf(value))
}

pub async fn float_arc_sin(_context: &mut Context<'_>, value: f32) -> Result<f32> {
    tracing::debug!("FloatArcSin({value})");

    Ok(libm::asinf(value))
}

pub async fn float_arc_tan(_context: &mut Context<'_>, value: f32) -> Result<f32> {
    tracing::debug!("FloatArcTan({value})");

    Ok(libm::atanf(value))
}

pub async fn add_float(_context: &mut Context<'_>, a: f32, b: f32) -> Result<f32> {
    tracing::debug!("AddFloat({a}, {b})");

    Ok(a + b)
}

pub async fn sub_float(_context: &mut Context<'_>, a: f32, b: f32) -> Result<f32> {
    tracing::debug!("SubFloat({a}, {b})");

    Ok(a - b)
}

pub async fn mult_float(_context: &mut Context<'_>, a: f32, b: f32) -> Result<f32> {
    tracing::debug!("MultFloat({a}, {b})");

    Ok(a * b)
}

pub async fn div_float(_context: &mut Context<'_>, a: f32, b: f32) -> Result<f32> {
    tracing::debug!("DivFloat({a}, {b})");

    Ok(a / b)
}

pub async fn compare_float(_context: &mut Context<'_>, a: f32, b: f32, condition: i32) -> Result<i32> {
    tracing::debug!("CompareFloat({a}, {b}, {condition})");

    Ok(i32::from(match condition {
        0 => a != b,
        flags => (flags & 1 != 0 && a == b) || (flags & 2 != 0 && a < b) || (flags & 4 != 0 && a > b),
    }))
}

#[cfg(test)]
mod tests {
    use super::Fixed;

    #[test]
    fn fixed_product_rounds_down_and_quotient_toward_zero() {
        let (three_halves, minus_epsilon) = (Fixed(0x18000), Fixed(-1));

        assert_eq!((Fixed(300 << 16) * Fixed(-200 << 15)).0, -30000 << 16);
        assert_eq!((minus_epsilon * three_halves).0, -2);
        assert_eq!(minus_epsilon.checked_div(three_halves).unwrap().0, 0);
        assert!(three_halves.checked_div(Fixed(0)).is_none());
    }
}
