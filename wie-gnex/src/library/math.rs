use wie_backend::System;
use wie_util::{Result, WieError};

use super::abi::MathFn;
use super::memory::cells;
use crate::vm::Vm;

pub fn call(op: MathFn, a: &[i32], vm: &mut Vm, system: &System) -> Result<i32> {
    use MathFn::*;

    let x = a[0];
    Ok(match op {
        Abs => x.wrapping_abs(),
        Min => x.min(a[1]),
        Max => x.max(a[1]),
        Min3 => x.min(a[1]).min(a[2]),
        Max3 => x.max(a[1]).max(a[2]),
        Avr => ((i64::from(x) + i64::from(a[1])) / 2) as i32,
        Avr3 => ((i64::from(x) + i64::from(a[1]) + i64::from(a[2])) / 3) as i32,
        Sgn => x.signum(),
        Sqrt => libm::sqrt(f64::from(x)) as i32,
        Cos100 => libm::round(100.0 * libm::cos(f64::from(x).to_radians())) as i32,
        Sin100 => libm::round(100.0 * libm::sin(f64::from(x).to_radians())) as i32,
        Tan100 => libm::round(100.0 * libm::tan(f64::from(x).to_radians())) as i32,
        ArcCos100 => libm::round(libm::acos(f64::from(x) / 100.0).to_degrees()) as i32,
        ArcSin100 => libm::round(libm::asin(f64::from(x) / 100.0).to_degrees()) as i32,
        ArcTan100 => libm::round(libm::atan(f64::from(x) / 100.0).to_degrees()) as i32,
        HitCheck => i32::from(i64::from(x).abs_diff(i64::from(a[1])) < a[2].max(0) as u64),
        RandSeed => {
            system.set_random_state(x as u32);
            0
        }
        Rand | RandRatio => {
            let seed = system.random_state().wrapping_mul(1664525).wrapping_add(1013904223);
            system.set_random_state(seed);
            if op == RandRatio {
                i32::from(((u64::from(seed) * 100) >> 32) < x.max(0) as u64)
            } else {
                x.wrapping_add(((u64::from(seed) * (i64::from(a[1]) - i64::from(x)).max(0) as u64) >> 32) as i32)
            }
        }
        FindMin | FindMax | FindNear => {
            let src = &vm.cells[cells(vm, x, a[1] as usize)?];
            let mut best = 0;
            for i in 1..src.len() {
                if (op == FindMin && src[i] < src[best])
                    || (op == FindMax && src[i] > src[best])
                    || (op == FindNear && src[i].abs_diff(a[2]) < src[best].abs_diff(a[2]))
                {
                    best = i;
                }
            }
            best as i32
        }
        ArrayToVar | ArrayToArray | ArrayToArray2 => {
            let (left, right, size, code) = if op == ArrayToArray2 {
                (a[1], a[2], a[3], a[4])
            } else {
                (x, a[1], a[2], a[3])
            };
            let target = cells(vm, x, size as usize)?;
            let left = cells(vm, left, target.len())?;
            let source = if op == ArrayToVar { None } else { Some(cells(vm, right, target.len())?) };
            for (i, pos) in target.enumerate() {
                let lhs = vm.cells[left.start + i];
                let rhs = source.as_ref().map_or(right, |r| vm.cells[r.start + i]);
                let unary = if op == ArrayToArray2 { lhs } else { rhs };
                let value = match code {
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
                };
                vm.cells[pos] = if vm.gnex { value } else { value as i16 as i32 };
            }
            0
        }
        MakeFloat => (x as f32 * libm::powf(10.0, a[1] as f32)).to_bits() as i32,
        FixedToFloat => (x as f32 / 65536.0).to_bits() as i32,
        FloatToFixed => (f32::from_bits(x as u32) * 65536.0) as i32,
        FloatToInt => f32::from_bits(x as u32) as i32,
        NegFloat => (-f32::from_bits(x as u32)).to_bits() as i32,
        FloatAbs => f32::from_bits(x as u32).abs().to_bits() as i32,
        FloatCos => libm::cosf(f32::from_bits(x as u32)).to_bits() as i32,
        FloatSin => libm::sinf(f32::from_bits(x as u32)).to_bits() as i32,
        FloatTan => libm::tanf(f32::from_bits(x as u32)).to_bits() as i32,
        FloatSqrt => libm::sqrtf(f32::from_bits(x as u32)).to_bits() as i32,
        FloatArcCos => libm::acosf(f32::from_bits(x as u32)).to_bits() as i32,
        FloatArcSin => libm::asinf(f32::from_bits(x as u32)).to_bits() as i32,
        FloatArcTan => libm::atanf(f32::from_bits(x as u32)).to_bits() as i32,
        AddFloat => (f32::from_bits(x as u32) + f32::from_bits(a[1] as u32)).to_bits() as i32,
        SubFloat => (f32::from_bits(x as u32) - f32::from_bits(a[1] as u32)).to_bits() as i32,
        MultFloat => (f32::from_bits(x as u32) * f32::from_bits(a[1] as u32)).to_bits() as i32,
        DivFloat => (f32::from_bits(x as u32) / f32::from_bits(a[1] as u32)).to_bits() as i32,
        CompareFloat => {
            let (lhs, rhs) = (f32::from_bits(x as u32), f32::from_bits(a[1] as u32));
            i32::from(match a[2] {
                0 => lhs != rhs,
                op => (op & 1 != 0 && lhs == rhs) || (op & 2 != 0 && lhs < rhs) || (op & 4 != 0 && lhs > rhs),
            })
        }
    })
}
