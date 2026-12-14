#[inline]
pub fn sqrt(v: f32) -> f32 {
    libm::sqrtf(v)
}

#[inline]
pub fn exp(v: f32) -> f32 {
    libm::expf(v)
}

#[inline]
pub fn floor(v: f32) -> f32 {
    libm::floorf(v)
}

#[inline]
pub fn ceil(v: f32) -> f32 {
    libm::ceilf(v)
}

#[inline]
pub fn round(v: f32) -> f32 {
    libm::roundf(v)
}
