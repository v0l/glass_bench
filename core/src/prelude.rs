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
    fn powf(self, e: f64) -> f64;
    fn log10(self) -> f64;
    fn round(self) -> f64;
    fn floor(self) -> f64;
    fn trunc(self) -> f64;
}

impl F64Math for f64 {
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
