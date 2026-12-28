use super::{vk, VIEW_FRONT_FACE};
use crate::camera::{CamKind, Camera};
use glam::DVec3;

#[test]
fn backface_culling_keeps_a_triangle_facing_the_camera() {
    for kind in [CamKind::Persp, CamKind::Front] {
        let projection = Camera::new(kind).proj(1.5);
        // A triangle in view space with its normal towards the eye (+Z).
        let a = DVec3::new(-1.0, -1.0, -5.0);
        let [p, q, r] = [a, a + DVec3::X, a + DVec3::Y].map(|v| projection.project_point3(v).truncate());
        // Framebuffer Y increases downwards. Vulkan counts counter-clockwise area as positive.
        let area = (r - p).perp_dot(q - p);
        assert_ne!(area, 0.0);
        assert_eq!(area > 0.0, VIEW_FRONT_FACE == vk::FrontFace::COUNTER_CLOCKWISE, "{kind:?}");
    }
}
