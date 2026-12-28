pub use alloc::borrow::ToOwned;
pub use alloc::boxed::Box;
pub use alloc::string::{String, ToString};
pub use alloc::vec::Vec;
pub use alloc::{format, vec};

pub trait F32Math {
    fn sqrt(self) -> f32;
    fn powi(self, n: i32) -> f32;
    fn powf(self, e: f32) -> f32;
    fn exp(self) -> f32;
    fn sin(self) -> f32;
    fn cos(self) -> f32;
    fn fract(self) -> f32;
    fn round(self) -> f32;
    fn floor(self) -> f32;
    fn ceil(self) -> f32;
    fn trunc(self) -> f32;
    fn ln(self) -> f32;
    fn atan2(self, x: f32) -> f32;
    fn tan(self) -> f32;
    fn rem_euclid(self, rhs: f32) -> f32;
}

pub trait F64Math {
    fn powi(self, n: i32) -> f64;
    fn ceil(self) -> f64;
    fn powf(self, e: f64) -> f64;
    fn log10(self) -> f64;
    fn round(self) -> f64;
    fn floor(self) -> f64;
    fn trunc(self) -> f64;
}

impl F64Math for f64 {
    fn powi(self, n: i32) -> f64 {
        libm::pow(self, n as f64)
    }
    fn ceil(self) -> f64 {
        libm::ceil(self)
    }
    fn powf(self, e: f64) -> f64 {
        libm::pow(self, e)
    }
    fn log10(self) -> f64 {
        libm::log10(self)
    }
    fn round(self) -> f64 {
        libm::round(self)
    }
    fn floor(self) -> f64 {
        libm::floor(self)
    }
    fn trunc(self) -> f64 {
        libm::trunc(self)
    }
}

impl F32Math for f32 {
    fn sqrt(self) -> f32 {
        libm::sqrtf(self)
    }
    fn powi(self, n: i32) -> f32 {
        libm::powf(self, n as f32)
    }
    fn powf(self, e: f32) -> f32 {
        libm::powf(self, e)
    }
    fn exp(self) -> f32 {
        libm::expf(self)
    }
    fn sin(self) -> f32 {
        libm::sinf(self)
    }
    fn cos(self) -> f32 {
        libm::cosf(self)
    }
    fn fract(self) -> f32 {
        self - libm::truncf(self)
    }
    fn round(self) -> f32 {
        libm::roundf(self)
    }
    fn floor(self) -> f32 {
        libm::floorf(self)
    }
    fn ceil(self) -> f32 {
        libm::ceilf(self)
    }
    fn trunc(self) -> f32 {
        libm::truncf(self)
    }
    fn ln(self) -> f32 {
        libm::logf(self)
    }
    fn atan2(self, x: f32) -> f32 {
        libm::atan2f(self, x)
    }
    fn tan(self) -> f32 {
        libm::tanf(self)
    }
    fn rem_euclid(self, rhs: f32) -> f32 {
        let r = libm::fmodf(self, rhs);
        if r < 0.0 { r + rhs.abs() } else { r }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-4 * (1.0 + b.abs())
    }

    #[test]
    fn the_libm_shims_agree_with_std() {
        for v in [-7.5f32, -1.0, -0.3, 0.0, 0.3, 1.0, 2.5, 9.75] {
            assert!(close(F32Math::sin(v), v.sin()));
            assert!(close(F32Math::cos(v), v.cos()));
            assert!(close(F32Math::round(v), v.round()));
            assert!(close(F32Math::floor(v), v.floor()));
            assert!(close(F32Math::ceil(v), v.ceil()));
            assert!(close(F32Math::fract(v), v.fract()));
            assert!(close(F32Math::exp(v), v.exp()));
            assert!(close(F32Math::rem_euclid(v, 3.0), v.rem_euclid(3.0)));
            assert!(close(F32Math::powi(v, 3), v.powi(3)));
        }
        for v in [0.25f32, 1.0, 4.0, 90.0] {
            assert!(close(F32Math::sqrt(v), v.sqrt()));
            assert!(close(F32Math::powf(v, 1.7), v.powf(1.7)));
        }
        for v in [0.1f64, 1.0, 37.5, 1000.0] {
            assert!((F64Math::log10(v) - v.log10()).abs() < 1e-9);
            assert!((F64Math::powf(v, 0.5) - v.powf(0.5)).abs() < 1e-9);
            assert!((F64Math::round(v) - v.round()).abs() < 1e-9);
            assert!((F64Math::floor(v) - v.floor()).abs() < 1e-9);
            assert!((F64Math::trunc(v) - v.trunc()).abs() < 1e-9);
            assert!((F64Math::ceil(v) - v.ceil()).abs() < 1e-9);
            assert!((F64Math::powi(v, 3) - v.powi(3)).abs() <= 1e-9 * v.powi(3));
            assert!((F64Math::powi(v, -2) - v.powi(-2)).abs() <= 1e-9 * v.powi(-2));
        }
    }
}
