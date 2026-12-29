//! Hosek-Wilkie RGB sky radiance.
//!
//! This is the atmospheric sky component of a procedural environment. The
//! model state is built once when the sky parameters change, then `radiance`
//! can be evaluated for every environment direction sampled by Harold.
//!
//! Directions use Harold's Y-up convention. `sun_direction` points from the
//! scene towards the sun. The model evaluates the upper hemisphere only;
//! directions below the horizon return black. The upstream `hw-skymodel`
//! crate does not include the separate Hosek-Wilkie solar-radiance model, so
//! this module does not yet generate a visible solar disk.

use glam::Vec3;
use hw_skymodel::rgb::{Channel, SkyParams, SkyState};

/// Parameters for the Hosek-Wilkie atmospheric sky.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct PhysicalSkyParams {
    /// Solar elevation above the horizon, in radians (0 to PI/2).
    pub elevation: f32,
    /// Atmospheric turbidity (1 to 10).
    pub turbidity: f32,
    /// Ground albedo for the red, green and blue channels (0 to 1).
    pub ground_albedo: Vec3,
    /// Direction from the scene towards the sun, in Harold's Y-up space.
    pub sun_direction: Vec3,
    /// Multiplier applied to the sky radiance.
    pub intensity: f32,
    /// RGB tint applied to the sky radiance.
    pub tint: Vec3,
    /// Whether the atmospheric sky is visible.
    pub enabled: bool,
}

impl Default for PhysicalSkyParams {
    fn default() -> Self {
        Self {
            elevation: 45.0_f32.to_radians(),
            turbidity: 3.0,
            ground_albedo: Vec3::splat(0.1),
            sun_direction: Vec3::new(0.0, 0.707_106_77, -0.707_106_77),
            intensity: 1.0,
            tint: Vec3::ONE,
            enabled: true,
        }
    }
}

/// A prepared Hosek-Wilkie sky. Rebuild this when atmospheric parameters
/// change; evaluating radiance does not allocate or rebuild the model.
#[derive(Clone, Debug)]
pub struct PhysicalSky {
    state: SkyState,
    sun_direction: Vec3,
    intensity: f32,
    tint: Vec3,
    enabled: bool,
}

impl PhysicalSky {
    /// Construct a sky and precompute the Hosek-Wilkie coefficients.
    ///
    /// Invalid atmospheric parameters are reported by `hw-skymodel`.
    /// A zero-length sun direction is rejected by substituting world up;
    /// callers translating Maya's node should supply the correctly
    /// transformed direction.
    pub fn new(params: PhysicalSkyParams) -> Result<Self, hw_skymodel::rgb::Error> {
        let state = SkyState::new(&SkyParams {
            elevation: params.elevation,
            turbidity: params.turbidity,
            albedo: [
                params.ground_albedo.x.clamp(0.0, 1.0),
                params.ground_albedo.y.clamp(0.0, 1.0),
                params.ground_albedo.z.clamp(0.0, 1.0),
            ],
        })?;

        let sun_direction = if params.sun_direction.length_squared() > 1.0e-12 {
            params.sun_direction.normalize()
        } else {
            Vec3::Y
        };

        Ok(Self {
            state,
            sun_direction,
            intensity: params.intensity.max(0.0),
            tint: params.tint.max(Vec3::ZERO),
            enabled: params.enabled,
        })
    }

    /// Evaluate incoming sky radiance for a world-space direction.
    ///
    /// `direction` is a direction pointing outwards from the shaded point.
    /// The returned value is RGB radiance before the dome light's own
    /// intensity/exposure multiplier.
    #[inline]
    pub fn radiance(&self, direction: Vec3) -> Vec3 {
        if !self.enabled || direction.length_squared() <= 1.0e-12 {
            return Vec3::ZERO;
        }

        let direction = direction.normalize();

        // Hosek-Wilkie's skylight function describes the sky hemisphere.
        // Do not feed below-horizon angles into its zenith-angle domain.
        if direction.y <= 0.0 {
            return Vec3::ZERO;
        }

        let theta = direction.y.clamp(-1.0, 1.0).acos();
        let gamma = direction
            .dot(self.sun_direction)
            .clamp(-1.0, 1.0)
            .acos();

        let rgb = Vec3::new(
            self.state.radiance(theta, gamma, Channel::R),
            self.state.radiance(theta, gamma, Channel::G),
            self.state.radiance(theta, gamma, Channel::B),
        );

        (rgb * self.tint * self.intensity).max(Vec3::ZERO)
    }

    /// The normalized sun direction used by this sky.
    pub fn sun_direction(&self) -> Vec3 {
        self.sun_direction
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_sky_produces_finite_nonnegative_rgb() {
        let sky = PhysicalSky::new(PhysicalSkyParams::default()).unwrap();
        let value = sky.radiance(Vec3::Y);
        assert!(value.is_finite());
        assert!(value.min_element() >= 0.0);
        assert!(value.max_element() > 0.0);
    }

    #[test]
    fn below_horizon_is_black() {
        let sky = PhysicalSky::new(PhysicalSkyParams::default()).unwrap();
        assert_eq!(sky.radiance(Vec3::NEG_Y), Vec3::ZERO);
    }

    #[test]
    fn disabled_sky_is_black() {
        let sky = PhysicalSky::new(PhysicalSkyParams {
            enabled: false,
            ..PhysicalSkyParams::default()
        })
        .unwrap();
        assert_eq!(sky.radiance(Vec3::Y), Vec3::ZERO);
    }

    #[test]
    fn intensity_scales_radiance() {
        let params = PhysicalSkyParams::default();
        let a = PhysicalSky::new(params).unwrap().radiance(Vec3::Y);
        let b = PhysicalSky::new(PhysicalSkyParams {
            intensity: 2.0,
            ..params
        })
        .unwrap()
        .radiance(Vec3::Y);
        assert!((b - a * 2.0).length() < 1.0e-5);
    }

    #[test]
    fn zero_sun_direction_falls_back_to_up() {
        let sky = PhysicalSky::new(PhysicalSkyParams {
            sun_direction: Vec3::ZERO,
            ..PhysicalSkyParams::default()
        })
        .unwrap();
        assert_eq!(sky.sun_direction(), Vec3::Y);
    }
}
