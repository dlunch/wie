use wie_backend::System;
use wie_util::{Result, WieError};

use super::memory::cells;
use crate::vm::Vm;

pub fn call(name: &str, a: &[i32], vm: &mut Vm, system: &System) -> Result<i32> {
    let x = a[0];
    Ok(match name {
        "Abs" => x.wrapping_abs(),
        "Min" => x.min(a[1]),
        "Max" => x.max(a[1]),
        "Min3" => x.min(a[1]).min(a[2]),
        "Max3" => x.max(a[1]).max(a[2]),
        "Avr" => ((i64::from(x) + i64::from(a[1])) / 2) as i32,
        "Sgn" => x.signum(),
        "Sqrt" => libm::sqrt(f64::from(x)) as i32,
        "Cos100" => libm::round(100.0 * libm::cos(f64::from(x).to_radians())) as i32,
        "Sin100" => libm::round(100.0 * libm::sin(f64::from(x).to_radians())) as i32,
        "Tan100" => libm::round(100.0 * libm::tan(f64::from(x).to_radians())) as i32,
        "ArcCos100" => libm::round(libm::acos(f64::from(x) / 100.0).to_degrees()) as i32,
        "ArcSin100" => libm::round(libm::asin(f64::from(x) / 100.0).to_degrees()) as i32,
        "ArcTan100" => libm::round(libm::atan(f64::from(x) / 100.0).to_degrees()) as i32,
        "HitCheck" => i32::from(i64::from(x).abs_diff(i64::from(a[1])) < a[2].max(0) as u64),
        "RandSeed" => {
            system.set_random_state(x as u32);
            0
        }
        "Rand" | "RandRatio" => {
            let seed = system.random_state().wrapping_mul(1664525).wrapping_add(1013904223);
            system.set_random_state(seed);
            if name == "RandRatio" {
                i32::from(((u64::from(seed) * 100) >> 32) < x.max(0) as u64)
            } else {
                x.wrapping_add(((u64::from(seed) * (i64::from(a[1]) - i64::from(x)).max(0) as u64) >> 32) as i32)
            }
        }
        "FindMin" | "FindMax" => {
            let src = &vm.cells[cells(vm, x, a[1] as usize)?];
            let mut best = 0;
            for i in 1..src.len() {
                if (name == "FindMin" && src[i] < src[best]) || (name == "FindMax" && src[i] > src[best]) {
                    best = i;
                }
            }
            best as i32
        }
        "ArrayToVar" | "ArrayToArray" => {
            let target = cells(vm, x, a[2] as usize)?;
            let source = if name == "ArrayToArray" {
                Some(cells(vm, a[1], target.len())?)
            } else {
                None
            };
            for (i, pos) in target.enumerate() {
                let lhs = vm.cells[pos];
                let rhs = source.as_ref().map_or(a[1], |r| vm.cells[r.start + i]);
                let value = match a[3] {
                    0 => rhs,
                    1 => lhs.wrapping_add(rhs),
                    2 => lhs.wrapping_sub(rhs),
                    3 => lhs.wrapping_mul(rhs),
                    4 | 5 if rhs == 0 => return Err(WieError::FatalError("Division by zero in SGS array operation".into())),
                    4 => lhs.wrapping_div(rhs),
                    5 => lhs.wrapping_rem(rhs),
                    6 => lhs & rhs,
                    7 => lhs | rhs,
                    8 => i32::from(rhs == 0),
                    9 => lhs ^ rhs,
                    10 => lhs.wrapping_shr(rhs as u32),
                    11 => lhs.wrapping_shl(rhs as u32),
                    _ => return Err(WieError::FatalError("Unknown SGS array operation".into())),
                };
                vm.cells[pos] = if vm.gnex { value } else { value as i16 as i32 };
            }
            0
        }
        "MakeFloat" => (x as f32 * libm::powf(10.0, a[1] as f32)).to_bits() as i32,
        "FixedToFloat" => (x as f32 / 65536.0).to_bits() as i32,
        "FloatToFixed" => (f32::from_bits(x as u32) * 65536.0) as i32,
        "FloatToInt" => f32::from_bits(x as u32) as i32,
        "AddFloat" | "SubFloat" | "MultFloat" | "DivFloat" | "CompareFloat" => {
            let (lhs, rhs) = (f32::from_bits(x as u32), f32::from_bits(a[1] as u32));
            match name {
                "AddFloat" => (lhs + rhs).to_bits() as i32,
                "SubFloat" => (lhs - rhs).to_bits() as i32,
                "MultFloat" => (lhs * rhs).to_bits() as i32,
                "DivFloat" => (lhs / rhs).to_bits() as i32,
                _ => i32::from(match a[2] {
                    0 => lhs != rhs,
                    op => (op & 1 != 0 && lhs == rhs) || (op & 2 != 0 && lhs < rhs) || (op & 4 != 0 && lhs > rhs),
                }),
            }
        }
        _ => unreachable!(),
    })
}
