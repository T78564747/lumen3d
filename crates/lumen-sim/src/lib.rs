//! Rust rewrite of parts of ReactPhysics3D (zlib licence, (c) 2010-2024 Daniel Chappuis).
//! This is an altered, partial version, not the original software.
//! Module 1: the math layer (reference/reactphysics3d/include/reactphysics3d/mathematics).
//! Modules 2-3: rigid bodies and the fixed time step, in `dynamics`.

use std::ops::{Add, Mul, Neg, Sub};

pub mod dynamics;
pub use dynamics::*;

// Other domains (PRD §6.8). Each module documents its method, sources and validity limits.
pub mod aero;
pub mod backends;
pub mod circuit;
pub mod contacts;
pub mod destruction;
pub mod diffusion;
pub mod em;
pub mod gas;
pub mod kinetics;
pub mod linalg;
pub mod optics;
pub mod plasma;
pub mod quantum;
pub mod report;
pub mod softbody;
pub mod sph;
pub mod waves;

/// Seeded random numbers (SplitMix64): the same seed always gives the same run (PRD §6.2.5).
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self { Self(seed) }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> Decimal { (self.next_u64() >> 11) as Decimal / (1u64 << 53) as Decimal }
    /// Standard normal (mean 0, variance 1), by Box-Muller.
    pub fn normal(&mut self) -> Decimal {
        let (u1, u2) = (1.0 - self.uniform(), self.uniform());
        (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

pub type Decimal = f64; // rp3d `decimal` with double precision enabled (engineering use)

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 { pub x: Decimal, pub y: Decimal, pub z: Decimal }

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const fn new(x: Decimal, y: Decimal, z: Decimal) -> Self { Self { x, y, z } }
    /// Multiply part by part: (x1*x2, y1*y2, z1*z2).
    pub fn mul_elem(self, o: Self) -> Self { Self::new(self.x * o.x, self.y * o.y, self.z * o.z) }
    pub fn dot(self, o: Self) -> Decimal { self.x * o.x + self.y * o.y + self.z * o.z }
    pub fn cross(self, o: Self) -> Self {
        Self::new(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn length(self) -> Decimal { self.dot(self).sqrt() }
    /// Like rp3d: a (near) zero vector is returned unchanged instead of dividing by 0.
    pub fn normalized(self) -> Self {
        let l = self.length();
        if l < Decimal::EPSILON { self } else { self * (1.0 / l) }
    }
}

impl Add for Vec3 { type Output = Self; fn add(self, o: Self) -> Self { Self::new(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl Sub for Vec3 { type Output = Self; fn sub(self, o: Self) -> Self { Self::new(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl Neg for Vec3 { type Output = Self; fn neg(self) -> Self { Self::new(-self.x, -self.y, -self.z) } }
impl Mul<Decimal> for Vec3 { type Output = Self; fn mul(self, s: Decimal) -> Self { Self::new(self.x * s, self.y * s, self.z * s) } }

/// Unit quaternion = a rotation. (x, y, z) is the "vector part", w the "scalar part".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat { pub x: Decimal, pub y: Decimal, pub z: Decimal, pub w: Decimal }

impl Quat {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
    pub fn from_axis_angle(axis: Vec3, angle: Decimal) -> Self {
        let a = axis.normalized() * (angle * 0.5).sin();
        Self { x: a.x, y: a.y, z: a.z, w: (angle * 0.5).cos() }
    }
    fn v(self) -> Vec3 { Vec3::new(self.x, self.y, self.z) }
    /// Inverse of a unit quaternion = its conjugate.
    pub fn inverse(self) -> Self { Self { x: -self.x, y: -self.y, z: -self.z, w: self.w } }
    pub fn dot(self, o: Self) -> Decimal { self.x * o.x + self.y * o.y + self.z * o.z + self.w * o.w }
    /// Back to length 1 (integration drifts it). A (near) zero quaternion becomes IDENTITY.
    pub fn normalized(self) -> Self {
        let l = self.dot(self).sqrt();
        if l < Decimal::EPSILON { Self::IDENTITY } else { self * (1.0 / l) }
    }
    /// Blend two rotations (t = 0..1) the short way round. Good enough between two physics steps.
    pub fn nlerp(self, o: Self, t: Decimal) -> Self {
        let o = if self.dot(o) < 0.0 { o * -1.0 } else { o }; // q and -q are the same rotation
        (self * (1.0 - t) + o * t).normalized()
    }
}

impl Add for Quat {
    type Output = Self;
    fn add(self, o: Self) -> Self { Self { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z, w: self.w + o.w } }
}
impl Mul<Decimal> for Quat {
    type Output = Self;
    fn mul(self, s: Decimal) -> Self { Self { x: self.x * s, y: self.y * s, z: self.z * s, w: self.w * s } }
}

/// q1 * q2 = "do q2 first, then q1".
impl Mul for Quat {
    type Output = Self;
    fn mul(self, q: Self) -> Self {
        let v = q.v() * self.w + self.v() * q.w + self.v().cross(q.v());
        Self { x: v.x, y: v.y, z: v.z, w: self.w * q.w - self.v().dot(q.v()) }
    }
}

/// Rotate a vector: q * p * q^-1 (rp3d Quaternion::operator*(Vector3), same result).
impl Mul<Vec3> for Quat {
    type Output = Vec3;
    fn mul(self, p: Vec3) -> Vec3 {
        let t = self.v().cross(p) * 2.0;
        p + t * self.w + self.v().cross(t)
    }
}

/// Where a body is (position) and which way it faces (orientation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform { pub position: Vec3, pub orientation: Quat }

impl Transform {
    pub fn inverse(self) -> Self {
        let inv = self.orientation.inverse();
        Self { position: inv * -self.position, orientation: inv }
    }
}

/// Local point -> world point: rotate, then move.
impl Mul<Vec3> for Transform {
    type Output = Vec3;
    fn mul(self, p: Vec3) -> Vec3 { self.orientation * p + self.position }
}

/// Chain transforms: (a * b) * p == a * (b * p).
impl Mul for Transform {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self { position: self.position + self.orientation * b.position, orientation: self.orientation * b.orientation }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;
    fn close(a: Vec3, b: Vec3) -> bool { (a - b).length() < 1e-5 }

    #[test]
    fn dot_cross_length() {
        let (x, y) = (Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        assert_eq!(x.dot(y), 0.0);
        assert_eq!(x.cross(y), Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(Vec3::new(3.0, 4.0, 0.0).length(), 5.0);
        assert_eq!(Vec3::new(0.0, 0.0, 0.0).normalized(), Vec3::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn quaternion_rotates_x_to_y() {
        let q = Quat::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), FRAC_PI_2);
        assert!(close(q * Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)));
        assert!(close((q * q) * Vec3::new(1.0, 0.0, 0.0), Vec3::new(-1.0, 0.0, 0.0)));
    }

    #[test]
    fn transform_compose_and_inverse() {
        let a = Transform { position: Vec3::new(1.0, 2.0, 3.0), orientation: Quat::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), 0.7) };
        let b = Transform { position: Vec3::new(-2.0, 0.5, 4.0), orientation: Quat::from_axis_angle(Vec3::new(1.0, 1.0, 0.0), 1.3) };
        let p = Vec3::new(0.3, -1.0, 2.0);
        assert!(close((a * b) * p, a * (b * p)));
        assert!(close(a.inverse() * (a * p), p));
    }
}
