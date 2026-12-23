//! A small 3D viewport, [`Scene3D`]: a [`Mesh`] seen through an [`OrbitCamera`], drawn by the GPU
//! with a depth buffer, smooth edges and flat shading under a light that sits with the camera.
//!
//! The mesh is copied to the GPU once; turning the camera sends one small block of numbers, so
//! what a frame costs the CPU does not grow with the triangles. A still scene is not drawn again.
//!
//! For a mesh with colours or round shading of its own, or a view without the controls, use
//! `weft::mesh` with [`OrbitCamera::view`].

use std::cell::RefCell;
use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use weft::{
    Color, Cursor, Cx, DragEvent, DragPhase, El, GestureKind, GpuMesh, Key, KeyEvent, MeshView,
    Role, Shader, Size, Vertex, WheelEvent, el, mesh,
};

use crate::card::{CardStyle, card_frame};

/// A point or direction in 3D.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Across, to the right.
    pub x: f32,
    /// Up.
    pub y: f32,
    /// Towards the viewer at yaw 0.
    pub z: f32,
}

impl Vec3 {
    /// `(x, y, z)`.
    pub const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    fn sub(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }

    fn add(self, o: Vec3) -> Vec3 {
        Vec3::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }

    fn scale(self, k: f32) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }

    fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    fn cross(self, o: Vec3) -> Vec3 {
        Vec3::new(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    fn normalized(self) -> Vec3 {
        let l = self.length();
        if l > 0.0 { self.scale(1.0 / l) } else { self }
    }
}

/// Triangles over shared vertices. Each triangle lists its corners counter-clockwise as seen
/// from outside; that side is its front, and the back is culled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// The vertices.
    pub verts: Vec<Vec3>,
    /// Corners of each triangle, as places in `verts`.
    pub tris: Vec<[u32; 3]>,
    gpu: OnGpu,
}

/// The mesh as the GPU has it, and the version it was made of. It is no part of what the mesh is:
/// a copy starts without one, and two meshes are the same whatever they hold here.
#[derive(Default)]
struct OnGpu(RefCell<Option<(u64, Arc<GpuMesh>)>>);

impl Clone for OnGpu {
    fn clone(&self) -> OnGpu {
        OnGpu::default()
    }
}

impl PartialEq for OnGpu {
    fn eq(&self, _: &OnGpu) -> bool {
        true
    }
}

impl std::fmt::Debug for OnGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnGpu")
    }
}

impl Mesh {
    /// A mesh of `verts` and `tris`; a triangle naming a vertex that is not there is dropped.
    pub fn new(verts: Vec<Vec3>, tris: Vec<[u32; 3]>) -> Mesh {
        let n = verts.len() as u32;
        let tris = tris
            .into_iter()
            .filter(|t| t.iter().all(|&i| i < n))
            .collect();
        Mesh {
            verts,
            tris,
            gpu: OnGpu::default(),
        }
    }

    /// The mesh for the GPU, each triangle flat: made once for a `version`.
    fn on_gpu(&self, version: u64) -> Arc<GpuMesh> {
        let mut kept = self.gpu.0.borrow_mut();
        if let Some((v, gpu)) = kept.as_ref()
            && *v == version
        {
            return Arc::clone(gpu);
        }
        let mut corners = Vec::with_capacity(self.tris.len() * 3);
        for tri in &self.tris {
            // The fields are open, so a triangle can name a vertex that is not there.
            let [Some(&a), Some(&b), Some(&c)] = tri.map(|i| self.verts.get(i as usize)) else {
                continue;
            };
            let n = b.sub(a).cross(c.sub(a)).normalized();
            corners.extend([a, b, c].map(|p| Vertex {
                position: [p.x, p.y, p.z],
                normal: [n.x, n.y, n.z],
                color: [1.0; 4],
            }));
        }
        let n = corners.len() as u32;
        let gpu = Arc::new(GpuMesh::new(
            corners,
            (0..n).step_by(3).map(|i| [i, i + 1, i + 2]),
        ));
        *kept = Some((version, Arc::clone(&gpu)));
        gpu
    }

    /// How many triangles it has.
    pub fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    /// A cube of side `size` centred on the origin: 12 triangles.
    pub fn cube(size: f32) -> Mesh {
        let h = size * 0.5;
        let verts = (0..8)
            .map(|i| {
                Vec3::new(
                    if i & 1 == 0 { -h } else { h },
                    if i & 2 == 0 { -h } else { h },
                    if i & 4 == 0 { -h } else { h },
                )
            })
            .collect();
        // Each face as a quad, counter-clockwise from outside.
        let quads = [
            [0, 4, 6, 2], // -x
            [1, 3, 7, 5], // +x
            [0, 1, 5, 4], // -y
            [2, 6, 7, 3], // +y
            [0, 2, 3, 1], // -z
            [4, 5, 7, 6], // +z
        ];
        let tris = quads
            .iter()
            .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
            .collect();
        Mesh::new(verts, tris)
    }

    /// A sphere of `radius` made by splitting an icosahedron `subdivisions` times (each time
    /// four triangles for one): 20, 80, 320, 1280 … triangles.
    pub fn icosphere(radius: f32, subdivisions: u8) -> Mesh {
        let t = (1.0 + 5f32.sqrt()) / 2.0;
        let mut verts: Vec<Vec3> = [
            (-1.0, t, 0.0),
            (1.0, t, 0.0),
            (-1.0, -t, 0.0),
            (1.0, -t, 0.0),
            (0.0, -1.0, t),
            (0.0, 1.0, t),
            (0.0, -1.0, -t),
            (0.0, 1.0, -t),
            (t, 0.0, -1.0),
            (t, 0.0, 1.0),
            (-t, 0.0, -1.0),
            (-t, 0.0, 1.0),
        ]
        .iter()
        .map(|&(x, y, z)| Vec3::new(x, y, z).normalized())
        .collect();
        let mut tris: Vec<[u32; 3]> = vec![
            [0, 11, 5],
            [0, 5, 1],
            [0, 1, 7],
            [0, 7, 10],
            [0, 10, 11],
            [1, 5, 9],
            [5, 11, 4],
            [11, 10, 2],
            [10, 7, 6],
            [7, 1, 8],
            [3, 9, 4],
            [3, 4, 2],
            [3, 2, 6],
            [3, 6, 8],
            [3, 8, 9],
            [4, 9, 5],
            [2, 4, 11],
            [6, 2, 10],
            [8, 6, 7],
            [9, 8, 1],
        ];
        for _ in 0..subdivisions.min(5) {
            let mut mid = std::collections::HashMap::new();
            let mut middle = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
                *mid.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let m = verts[a as usize]
                        .add(verts[b as usize])
                        .scale(0.5)
                        .normalized();
                    verts.push(m);
                    verts.len() as u32 - 1
                })
            };
            let mut next = Vec::with_capacity(tris.len() * 4);
            for [a, b, c] in tris {
                let ab = middle(a, b, &mut verts);
                let bc = middle(b, c, &mut verts);
                let ca = middle(c, a, &mut verts);
                next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
            }
            tris = next;
        }
        let verts = verts.into_iter().map(|v| v.scale(radius)).collect();
        Mesh::new(verts, tris)
    }

    /// A torus about the y axis: the ring of radius `ring` swept by a tube of radius `tube`,
    /// in `segments` around the ring and `sides` around the tube (`2 * segments * sides`
    /// triangles).
    pub fn torus(ring: f32, tube: f32, segments: u16, sides: u16) -> Mesh {
        let (segs, sides) = (u32::from(segments.max(3)), u32::from(sides.max(3)));
        let mut verts = Vec::with_capacity((segs * sides) as usize);
        for i in 0..segs {
            let u = i as f32 / segs as f32 * TAU;
            for j in 0..sides {
                let v = j as f32 / sides as f32 * TAU;
                let r = ring + tube * v.cos();
                verts.push(Vec3::new(r * u.cos(), tube * v.sin(), r * u.sin()));
            }
        }
        let at = |i: u32, j: u32| (i % segs) * sides + (j % sides);
        let mut tris = Vec::with_capacity((segs * sides * 2) as usize);
        for i in 0..segs {
            for j in 0..sides {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                tris.push([a, c, b]);
                tris.push([a, d, c]);
            }
        }
        Mesh::new(verts, tris)
    }
}

/// A camera that circles a target: turned `yaw` degrees about the vertical, raised `pitch`
/// degrees, `distance` away, with a vertical field of view of `fov` degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitCamera {
    /// Degrees about the vertical axis; 0 looks along -z from +z.
    pub yaw: f32,
    /// Degrees above the horizon, held within ±89.
    pub pitch: f32,
    /// How far from the target.
    pub distance: f32,
    /// The vertical field of view in degrees.
    pub fov: f32,
    /// The point looked at.
    pub target: Vec3,
    /// The least and most distance.
    pub min_distance: f32,
    /// See `min_distance`.
    pub max_distance: f32,
    grab: Option<(f32, f32)>,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        OrbitCamera::new(30.0, 20.0, 4.0)
    }
}

impl OrbitCamera {
    /// A camera at `yaw` and `pitch` degrees, `distance` from the origin, 45° field of view.
    pub fn new(yaw: f32, pitch: f32, distance: f32) -> OrbitCamera {
        OrbitCamera {
            yaw,
            pitch: pitch.clamp(-89.0, 89.0),
            distance: distance.max(0.01),
            fov: 45.0,
            target: Vec3::default(),
            min_distance: 0.5,
            max_distance: 100.0,
            grab: None,
        }
    }

    /// Turns by `dyaw` and raises by `dpitch` degrees.
    pub fn orbit(&mut self, dyaw: f32, dpitch: f32) {
        if dyaw.is_finite() {
            self.yaw = (self.yaw + dyaw).rem_euclid(360.0);
        }
        if dpitch.is_finite() {
            self.pitch = (self.pitch + dpitch).clamp(-89.0, 89.0);
        }
    }

    /// Moves `factor` times as far (less than 1 comes closer), held to the range.
    pub fn zoom_by(&mut self, factor: f32) {
        if factor.is_finite() && factor > 0.0 {
            self.distance = (self.distance * factor).clamp(self.min_distance, self.max_distance);
        }
    }

    /// Follows a drag: across turns, down raises, 0.4° a px.
    pub fn handle_drag(&mut self, ev: DragEvent) {
        match ev.phase {
            DragPhase::Start => self.grab = Some((self.yaw, self.pitch)),
            DragPhase::Move => {
                if let Some((yaw, pitch)) = self.grab {
                    self.yaw = (yaw - ev.dx * 0.4).rem_euclid(360.0);
                    self.pitch = (pitch + ev.dy * 0.4).clamp(-89.0, 89.0);
                }
            }
            DragPhase::End => self.grab = None,
        }
    }

    /// Follows the wheel: it comes closer as the content would scroll up.
    pub fn handle_wheel(&mut self, ev: &WheelEvent) {
        self.zoom_by((1.0 + ev.dy * 0.002).clamp(0.8, 1.25));
    }

    /// Whether a drag holds it.
    pub fn is_dragging(&self) -> bool {
        self.grab.is_some()
    }

    /// Where the camera is.
    pub fn eye(&self) -> Vec3 {
        let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians());
        self.target
            .add(Vec3::new(p.cos() * y.sin(), p.sin(), p.cos() * y.cos()).scale(self.distance))
    }

    /// What it sees in a box of `size`, for `weft::mesh`. The light is above, to the left and
    /// behind the viewer, so what faces the viewer is lit; `ambient` is how bright the rest is.
    pub fn view(&self, size: Size, ambient: f32) -> MeshView {
        let eye = self.eye();
        let fwd = self.target.sub(eye).normalized();
        let right = fwd.cross(Vec3::new(0.0, 1.0, 0.0)).normalized();
        let up = right.cross(fwd);
        let light = right
            .scale(-0.45)
            .add(up.scale(0.6))
            .sub(fwd.scale(0.65))
            .normalized();
        let tall = 1.0 / (self.fov.clamp(10.0, 120.0).to_radians() * 0.5).tan();
        let wide = tall * size.h / size.w.max(1.0);
        // Nearer than this is cut off; there is no far end. In proportion to the distance, which
        // keeps the depth buffer exact for large scenes and small ones.
        let near = (self.distance * 0.01).max(0.001);
        let (x, y) = (right.scale(wide), up.scale(tall));
        MeshView {
            camera: [
                [x.x, y.x, fwd.x, fwd.x],
                [x.y, y.y, fwd.y, fwd.y],
                [x.z, y.z, fwd.z, fwd.z],
                [
                    -x.dot(eye),
                    -y.dot(eye),
                    -fwd.dot(eye) - near,
                    -fwd.dot(eye),
                ],
            ],
            eye: [eye.x, eye.y, eye.z],
            light: [light.x, light.y, light.z],
            ambient,
        }
    }
}

/// Flat light on one colour, the first four values.
fn plain() -> Shader {
    static PLAIN: OnceLock<Shader> = OnceLock::new();
    PLAIN
        .get_or_init(|| {
            Shader::surface(include_str!("scene3d.wgsl")).expect("the kit's own shader")
        })
        .clone()
}

/// A 3D viewport of one mesh, drawn by the GPU. Drag orbits, the wheel and a pinch zoom, the
/// arrows orbit and `+` / `-` zoom while it has the focus.
pub struct Scene3D<S> {
    key: Key,
    label: String,
    mesh: Rc<Mesh>,
    mesh_version: u64,
    camera: OrbitCamera,
    get: fn(&mut S) -> &mut OrbitCamera,
    size: Size,
    color: Option<Color>,
    surface: Option<Shader>,
    spin: f32,
}

impl<S: 'static> Scene3D<S> {
    /// A viewport named `label` for tools, showing `mesh` through `camera`, which `get` finds
    /// in the state. `mesh` is shared, not copied; give a new `mesh_version` when it changes.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        mesh: Rc<Mesh>,
        camera: &OrbitCamera,
        get: fn(&mut S) -> &mut OrbitCamera,
    ) -> Scene3D<S> {
        Scene3D {
            key: key.into(),
            label: label.into(),
            mesh,
            mesh_version: 0,
            camera: *camera,
            get,
            size: Size::new(320.0, 240.0),
            color: None,
            surface: None,
            spin: 0.0,
        }
    }

    /// The version of the mesh: what the GPU has of it is made again when this changes.
    pub fn mesh_version(mut self, version: u64) -> Self {
        self.mesh_version = version;
        self
    }

    /// The size in px (`320 x 240` unless set).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.size = Size::new(width.max(32.0), height.max(32.0));
        }
        self
    }

    /// The colour of the lit surface (the theme's accent unless set).
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// A surface of the app's own (`Shader::surface`) in place of the flat light. It reads the
    /// colour as `value(0)` to `value(3)`: red, green, blue, alpha.
    pub fn surface(mut self, shader: &Shader) -> Self {
        self.surface = Some(shader.clone());
        self
    }

    /// Turns the model `degrees_per_second` about the vertical while nothing holds it, as an
    /// idle state: the camera's `yaw` moves, so a drag starts from what is drawn. It is still
    /// under reduced motion, and costs nothing then.
    pub fn spin(mut self, degrees_per_second: f32) -> Self {
        self.spin = if degrees_per_second.is_finite() {
            degrees_per_second
        } else {
            0.0
        };
        self
    }

    /// Builds the viewport.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let get = self.get;
        let size = self.size;
        let cam = self.camera;
        let base = self.color.unwrap_or(c.accent);
        let ambient: f32 = if t.scheme.is_dark() { 0.32 } else { 0.4 };

        let surface = self.surface.unwrap_or_else(plain);
        let drawing = mesh(
            &self.mesh.on_gpu(self.mesh_version),
            cam.view(size, ambient),
        )
        .surface(&surface)
        .shader_values([base.r, base.g, base.b, base.a])
        .absolute()
        .left(0.0)
        .top(0.0)
        .size(size.w, size.h)
        .a11y_hidden(true);

        let mut view = el().key(self.key);
        if self.spin != 0.0 && !cam.is_dragging() && !cx.reduced_motion() {
            // 30 steps a second, written to the camera, so a drag takes hold of the model where
            // it is drawn and lets go of it there; the window wakes only for them.
            let spin = self.spin;
            view = view.on_visible_interval_with(1.0 / 30.0, move |s, a| {
                get(s).orbit((spin * a.elapsed()) % 360.0, 0.0);
            });
        }
        card_frame(
            t,
            CardStyle::Sunken,
            view.role(Role::Image)
                .label(self.label)
                .size(size.w, size.h)
                .shrink(0.0)
                .clip()
                .focusable()
                .focus_ring(c.focus_ring)
                .cursor(Cursor::Grab)
                .on_drag_with(move |s, _, ev| get(s).handle_drag(ev))
                .on_wheel_with(move |s, _, ev| get(s).handle_wheel(&ev))
                .on_gesture_with(move |s, _, ev| {
                    if ev.kind == GestureKind::Pinch && ev.scale > 0.0 {
                        get(s).zoom_by(1.0 / ev.scale);
                    }
                })
                .on_key_with(move |s, _, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let cam = get(s);
                    match ev.key.as_str() {
                        "ArrowLeft" => cam.orbit(-10.0, 0.0),
                        "ArrowRight" => cam.orbit(10.0, 0.0),
                        "ArrowUp" => cam.orbit(0.0, 10.0),
                        "ArrowDown" => cam.orbit(0.0, -10.0),
                        "+" | "=" => cam.zoom_by(0.8),
                        "-" => cam.zoom_by(1.25),
                        _ => return false,
                    }
                    true
                })
                .child(drawing),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    /// Six times the volume inside, positive when every triangle faces out.
    fn volume(mesh: &Mesh) -> f32 {
        let v = |i: u32| mesh.verts[i as usize];
        let of = |t: &[u32; 3]| v(t[0]).dot(v(t[1]).cross(v(t[2])));
        mesh.tris.iter().map(of).sum::<f32>() / 6.0
    }

    #[test]
    fn the_builtin_meshes_have_the_triangles_they_promise_and_face_out() {
        assert_eq!(Mesh::cube(1.0).triangle_count(), 12);
        assert_eq!(Mesh::icosphere(1.0, 0).triangle_count(), 20);
        assert_eq!(Mesh::icosphere(1.0, 2).triangle_count(), 320);
        assert_eq!(Mesh::torus(1.0, 0.3, 16, 8).triangle_count(), 256);
        let near = |mesh: Mesh, want: f32| {
            let got = volume(&mesh);
            assert!((got / want - 1.0).abs() < 0.08, "{got} of {want}");
        };
        near(Mesh::cube(2.0), 8.0);
        near(Mesh::icosphere(1.0, 2), 4.0 / 3.0 * PI);
        near(Mesh::torus(1.0, 0.3, 48, 24), 2.0 * PI * PI * 0.09);
    }

    /// Where the camera draws a point: x and y from -1 to 1, and its depth.
    fn seen(cam: &OrbitCamera, p: Vec3) -> (f32, f32, f32) {
        let m = cam.view(Size::new(200.0, 100.0), 0.3).camera;
        let at = |r: usize| m[0][r] * p.x + m[1][r] * p.y + m[2][r] * p.z + m[3][r];
        (at(0) / at(3), at(1) / at(3), at(2) / at(3))
    }

    #[test]
    fn the_camera_centres_its_target_and_puts_near_before_far() {
        let mut cam = OrbitCamera::new(40.0, 25.0, 5.0);
        cam.target = Vec3::new(1.0, 2.0, 3.0);
        let (x, y, _) = seen(&cam, cam.target);
        assert!(x.abs() < 1e-5 && y.abs() < 1e-5, "{x} {y}");

        let cam = OrbitCamera::new(0.0, 0.0, 5.0);
        let (x, y, near) = seen(&cam, Vec3::new(1.0, 1.0, 1.0));
        let (.., far) = seen(&cam, Vec3::new(1.0, 1.0, -1.0));
        assert!(x > 0.0 && y > 0.0, "right is right and up is up");
        assert!((y / x - 2.0).abs() < 1e-4, "square in a wide box");
        assert!(0.0 < near && near < far && far < 1.0, "{near} {far}");
    }

    #[test]
    fn a_mesh_is_made_for_the_gpu_once_for_a_version() {
        let mut mesh = Mesh::cube(1.0);
        let first = mesh.on_gpu(0);
        assert!(Arc::ptr_eq(&first, &mesh.on_gpu(0)));
        mesh.tris.truncate(4);
        mesh.tris.push([0, 1, 99]);
        let next = mesh.on_gpu(1);
        assert_eq!((first.triangle_count(), next.triangle_count()), (12, 4));
    }

    #[test]
    fn the_camera_holds_its_range() {
        let mut cam = OrbitCamera::new(0.0, 0.0, 4.0);
        cam.orbit(370.0, 200.0);
        assert_eq!((cam.yaw, cam.pitch), (10.0, 89.0));
        cam.zoom_by(1000.0);
        assert_eq!(cam.distance, cam.max_distance);
        cam.zoom_by(f32::NAN);
        assert_eq!(cam.distance, cam.max_distance);
    }
}
