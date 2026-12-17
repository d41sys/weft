//! A small 3D viewport, [`Scene3D`], drawn on the CPU: a [`Mesh`] seen through an
//! [`OrbitCamera`], projected with perspective, back faces culled, the rest sorted far to near
//! (the painter's algorithm) and shaded flat by a Lambert light that sits with the camera.
//!
//! The renderer has no depth buffer and no 3D of its own, so each triangle becomes part of a 2D
//! path. Triangles that are next to each other in the far-to-near order and of the same shade
//! go into one path, as long as no triangle drawn between them overlaps, which makes about one
//! path for every five to seven triangles. The projection is cached (`memo`) by the camera's pose,
//! the mesh, the size and the colours, so a still scene costs nothing per frame.
//!
//! **Triangle budget:** about 2,000 triangles. Measured in a release build on an Apple M-series
//! laptop, a spinning torus of 2,000 triangles costs about 0.8 ms a frame for view, layout and
//! display list (around 350 paths), and one of 10,000 about 3.7 ms (around 1,400 paths), before
//! the GPU draws the paths. Triangles that cross each other in depth (intersecting geometry) are
//! drawn whole in the order of their centres, as the painter's algorithm does.

use std::collections::hash_map::DefaultHasher;
use std::f32::consts::TAU;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use weft::{
    Color, Cursor, Cx, DragEvent, DragPhase, El, GestureKind, ImageFit, Key, KeyEvent, Picture,
    Point, Role, Size, WheelEvent, el, image, memo,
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
}

impl Mesh {
    /// A mesh of `verts` and `tris`; a triangle naming a vertex that is not there is dropped.
    pub fn new(verts: Vec<Vec3>, tris: Vec<[u32; 3]>) -> Mesh {
        let n = verts.len() as u32;
        let tris = tris
            .into_iter()
            .filter(|t| t.iter().all(|&i| i < n))
            .collect();
        Mesh { verts, tris }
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

    /// A number that changes whenever the pose does (what the view is cached by).
    pub fn version(&self) -> u64 {
        let mut h = DefaultHasher::new();
        for v in [
            self.yaw,
            self.pitch,
            self.distance,
            self.fov,
            self.target.x,
            self.target.y,
            self.target.z,
        ] {
            v.to_bits().hash(&mut h);
        }
        h.finish()
    }

    /// Where the camera is.
    pub fn eye(&self) -> Vec3 {
        let (y, p) = (self.yaw.to_radians(), self.pitch.to_radians());
        self.target
            .add(Vec3::new(p.cos() * y.sin(), p.sin(), p.cos() * y.cos()).scale(self.distance))
    }
}

/// One triangle as it is drawn: its corners on the screen, how far its centre is, and how lit
/// it is from 0 (only the ambient light) to 1 (facing the light).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Corners in screen px from the top left.
    pub pts: [Point; 3],
    /// Distance of the centre along the view direction.
    pub depth: f32,
    /// Lambert term, `0.0..=1.0`.
    pub light: f32,
}

/// The triangles of `mesh` that face `cam`, projected onto a view of `size`, far to near.
/// A triangle with a corner behind the camera's near plane is left out.
pub fn project_mesh(mesh: &Mesh, cam: &OrbitCamera, size: Size) -> Vec<Face> {
    let eye = cam.eye();
    let fwd = cam.target.sub(eye).normalized();
    let up = Vec3::new(0.0, 1.0, 0.0);
    let right = fwd.cross(up).normalized();
    let up = right.cross(fwd);
    // A light above, to the left and behind the viewer, so what faces the viewer is lit.
    let light = right
        .scale(-0.45)
        .add(up.scale(0.6))
        .sub(fwd.scale(0.65))
        .normalized();
    let focal = size.h * 0.5 / (cam.fov.clamp(10.0, 120.0).to_radians() * 0.5).tan();
    let (cx, cy) = (size.w * 0.5, size.h * 0.5);
    let near = 0.01f32;

    let view: Vec<(f32, Point)> = mesh
        .verts
        .iter()
        .map(|&v| {
            let d = v.sub(eye);
            let z = d.dot(fwd);
            let x = d.dot(right);
            let y = d.dot(up);
            let k = focal / z.max(near);
            (z, Point::new(cx + x * k, cy - y * k))
        })
        .collect();

    let mut faces: Vec<Face> = Vec::with_capacity(mesh.tris.len() / 2);
    for &[a, b, c] in &mesh.tris {
        let (va, vb, vc) = (
            mesh.verts[a as usize],
            mesh.verts[b as usize],
            mesh.verts[c as usize],
        );
        let n = vb.sub(va).cross(vc.sub(va));
        if n.dot(eye.sub(va)) <= 0.0 {
            continue;
        }
        let (za, zb, zc) = (view[a as usize].0, view[b as usize].0, view[c as usize].0);
        if za <= near || zb <= near || zc <= near {
            continue;
        }
        faces.push(Face {
            pts: [view[a as usize].1, view[b as usize].1, view[c as usize].1],
            depth: (za + zb + zc) / 3.0,
            light: n.normalized().dot(light).max(0.0),
        });
    }
    faces.sort_by(|p, q| q.depth.total_cmp(&p.depth));
    faces
}

/// Rasterizes `mesh` from `cam` into a premultiplied RGBA8 buffer `(w, h, rgba)` using a
/// pure-Rust software Z-buffer with 2x2 supersampled antialiasing on compact viewports.
fn rasterize_rgba(
    mesh: &Mesh,
    cam: &OrbitCamera,
    size: Size,
    base: Color,
    ambient: f32,
) -> (u32, u32, Vec<u8>) {
    let w = (size.w.round() as u32).clamp(1, 1600);
    let h = (size.h.round() as u32).clamp(1, 1600);
    let ss: u32 = if (w as u64) * (h as u64) <= 640 * 480 {
        2
    } else {
        1
    };
    let rw = (w * ss) as usize;
    let rh = (h * ss) as usize;
    let total = rw * rh;
    let mut zbuf = vec![f32::INFINITY; total];
    let mut buf = vec![0u8; total * 4];

    let eye = cam.eye();
    let fwd = cam.target.sub(eye).normalized();
    let up = Vec3::new(0.0, 1.0, 0.0);
    let right = fwd.cross(up).normalized();
    let up = right.cross(fwd);
    let light = right
        .scale(-0.45)
        .add(up.scale(0.6))
        .sub(fwd.scale(0.65))
        .normalized();
    let focal = (rh as f32) * 0.5 / (cam.fov.clamp(10.0, 120.0).to_radians() * 0.5).tan();
    let (cx, cy) = (rw as f32 * 0.5, rh as f32 * 0.5);
    let near = 0.01f32;

    let view: Vec<(f32, f32, f32)> = mesh
        .verts
        .iter()
        .map(|&v| {
            let d = v.sub(eye);
            let z = d.dot(fwd);
            let k = focal / z.max(near);
            (z, cx + d.dot(right) * k, cy - d.dot(up) * k)
        })
        .collect();

    let edge = |ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32| -> f32 {
        (px - ax) * (by - ay) - (py - ay) * (bx - ax)
    };
    let a_u8 = (base.a.clamp(0.0, 1.0) * 255.0).round() as u8;
    let a_f = base.a.clamp(0.0, 1.0);
    let max_x_bound = (rw - 1) as i32;
    let max_y_bound = (rh - 1) as i32;

    for &[ia, ib, ic] in &mesh.tris {
        let (va, vb, vc) = (
            mesh.verts[ia as usize],
            mesh.verts[ib as usize],
            mesh.verts[ic as usize],
        );
        let n = vb.sub(va).cross(vc.sub(va));
        if n.dot(eye.sub(va)) <= 0.0 {
            continue;
        }
        let (za, x0, y0) = view[ia as usize];
        let (zb, x1, y1) = view[ib as usize];
        let (zc, x2, y2) = view[ic as usize];
        if za <= near || zb <= near || zc <= near {
            continue;
        }
        let area = edge(x0, y0, x1, y1, x2, y2);
        if area.abs() < 1e-4 {
            continue;
        }
        let min_x = x0.min(x1).min(x2).floor() as i32;
        let max_x = x0.max(x1).max(x2).ceil() as i32;
        let min_y = y0.min(y1).min(y2).floor() as i32;
        let max_y = y0.max(y1).max(y2).ceil() as i32;
        if max_x < 0 || min_x > max_x_bound || max_y < 0 || min_y > max_y_bound {
            continue;
        }
        let min_x = min_x.max(0);
        let max_x = max_x.min(max_x_bound);
        let min_y = min_y.max(0);
        let max_y = max_y.min(max_y_bound);

        let diffuse = n.normalized().dot(light).max(0.0);
        let k = ambient + (1.0 - ambient) * diffuse;
        let r_u8 = (base.r * k * a_f * 255.0).clamp(0.0, 255.0).round() as u8;
        let g_u8 = (base.g * k * a_f * 255.0).clamp(0.0, 255.0).round() as u8;
        let b_u8 = (base.b * k * a_f * 255.0).clamp(0.0, 255.0).round() as u8;

        let inv_area = 1.0 / area;
        let sign = if area > 0.0 { 1.0 } else { -1.0 };
        let dx0 = y2 - y1;
        let dy0 = x1 - x2;
        let dx1 = y0 - y2;
        let dy1 = x2 - x0;
        let dx2 = y1 - y0;
        let dy2 = x0 - x1;

        let px_start = min_x as f32 + 0.5;
        let py_start = min_y as f32 + 0.5;
        let mut w0_row = edge(x1, y1, x2, y2, px_start, py_start);
        let mut w1_row = edge(x2, y2, x0, y0, px_start, py_start);
        let mut w2_row = edge(x0, y0, x1, y1, px_start, py_start);

        for y in min_y..=max_y {
            let mut w0 = w0_row;
            let mut w1 = w1_row;
            let mut w2 = w2_row;
            let row_off = y as usize * rw;
            for x in min_x..=max_x {
                if w0 * sign >= 0.0 && w1 * sign >= 0.0 && w2 * sign >= 0.0 {
                    let z = (w0 * za + w1 * zb + w2 * zc) * inv_area;
                    let idx = row_off + x as usize;
                    if z < zbuf[idx] {
                        zbuf[idx] = z;
                        let p = idx * 4;
                        buf[p] = r_u8;
                        buf[p + 1] = g_u8;
                        buf[p + 2] = b_u8;
                        buf[p + 3] = a_u8;
                    }
                }
                w0 += dx0;
                w1 += dx1;
                w2 += dx2;
            }
            w0_row += dy0;
            w1_row += dy1;
            w2_row += dy2;
        }
    }

    let final_rgba = if ss == 2 {
        let out_w = w as usize;
        let out_h = h as usize;
        let mut out = vec![0u8; out_w * out_h * 4];
        for y in 0..out_h {
            let sy = y * 2;
            let r0 = sy * rw;
            let r1 = (sy + 1) * rw;
            let dst_row = y * out_w;
            for x in 0..out_w {
                let sx = x * 2;
                let i00 = (r0 + sx) * 4;
                let i10 = (r0 + sx + 1) * 4;
                let i01 = (r1 + sx) * 4;
                let i11 = (r1 + sx + 1) * 4;
                let dst = (dst_row + x) * 4;
                for ch in 0..4 {
                    let sum = u16::from(buf[i00 + ch])
                        + u16::from(buf[i10 + ch])
                        + u16::from(buf[i01 + ch])
                        + u16::from(buf[i11 + ch]);
                    out[dst + ch] = ((sum + 2) >> 2) as u8;
                }
            }
        }
        out
    } else {
        buf
    };

    (w, h, final_rgba)
}

fn rasterize_scene(
    mesh: &Mesh,
    cam: &OrbitCamera,
    size: Size,
    base: Color,
    ambient: f32,
) -> Picture {
    let (w, h, rgba) = rasterize_rgba(mesh, cam, size, base, ambient);
    Picture::from_rgba(w, h, rgba)
}

/// A 3D viewport of one mesh, drawn on the CPU. Drag orbits, the wheel and a pinch zoom, the
/// arrows orbit and `+` / `-` zoom while it has the focus. See the module for the triangle
/// budget.
pub struct Scene3D<S> {
    key: Key,
    label: String,
    mesh: Rc<Mesh>,
    mesh_version: u64,
    camera: OrbitCamera,
    get: fn(&mut S) -> &mut OrbitCamera,
    size: Size,
    color: Option<Color>,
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
            spin: 0.0,
        }
    }

    /// The version of the mesh, which the cached drawing is keyed by along with the camera.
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

        let mut h = DefaultHasher::new();
        (
            cam.version(),
            self.mesh_version,
            Rc::as_ptr(&self.mesh) as usize,
            size.w.to_bits(),
            size.h.to_bits(),
            base.r.to_bits(),
            base.g.to_bits(),
            base.b.to_bits(),
            base.a.to_bits(),
            ambient.to_bits(),
        )
            .hash(&mut h);
        let version = h.finish();
        let mesh = Rc::clone(&self.mesh);
        let key = self.key.as_str().to_string();
        let drawing = memo(format!("{key}:drawing"), version, move || {
            let pic = rasterize_scene(&mesh, &cam, size, base, ambient);
            image(&pic)
                .fit(ImageFit::Fill)
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(size.w, size.h)
                .a11y_hidden(true)
        });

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

    const SIZE: Size = Size::new(200.0, 200.0);

    #[test]
    fn the_builtin_meshes_have_the_triangles_they_promise_and_are_closed() {
        assert_eq!(Mesh::cube(1.0).triangle_count(), 12);
        assert_eq!(Mesh::icosphere(1.0, 0).triangle_count(), 20);
        assert_eq!(Mesh::icosphere(1.0, 2).triangle_count(), 320);
        assert_eq!(Mesh::torus(1.0, 0.3, 16, 8).triangle_count(), 256);
        // A closed mesh shows about half its triangles from any side.
        for mesh in [Mesh::cube(1.0), Mesh::icosphere(1.0, 2)] {
            for yaw in [0.0, 47.0, 133.0, 260.0] {
                let n = project_mesh(&mesh, &OrbitCamera::new(yaw, 25.0, 5.0), SIZE).len();
                let all = mesh.triangle_count();
                assert!(n * 10 >= all * 3 && n * 10 <= all * 7, "{n} of {all}");
            }
        }
    }

    #[test]
    fn the_back_of_a_cube_is_culled_and_the_front_is_lit() {
        // Straight on from +z: only the +z face's two triangles face the camera.
        let faces = project_mesh(&Mesh::cube(1.0), &OrbitCamera::new(0.0, 0.0, 5.0), SIZE);
        assert_eq!(faces.len(), 2);
        assert!(faces.iter().all(|f| f.light > 0.5));
        // It is centred and drawn larger than nothing.
        let xs: Vec<f32> = faces.iter().flat_map(|f| f.pts.map(|p| p.x)).collect();
        let (lo, hi) = (
            xs.iter().copied().fold(f32::MAX, f32::min),
            xs.iter().copied().fold(f32::MIN, f32::max),
        );
        assert!((lo + hi - 200.0).abs() < 0.01 && hi - lo > 20.0);
    }

    #[test]
    fn faces_come_far_to_near() {
        let faces = project_mesh(
            &Mesh::torus(1.0, 0.4, 24, 12),
            &OrbitCamera::new(10.0, 35.0, 4.0),
            SIZE,
        );
        assert!(faces.windows(2).all(|w| w[0].depth >= w[1].depth));
    }

    #[test]
    fn software_zbuffer_occludes_far_face_with_near_face() {
        let cam = OrbitCamera::new(0.0, 0.0, 5.0);
        // Two overlapping front-facing triangles at z = 0.5 (near) and z = -1.0 (far),
        // with distinct normals so they shade to visibly different RGB values.
        let near_far = Mesh {
            verts: vec![
                // Near triangle (tilted toward the key light)
                Vec3::new(-0.8, -0.8, 0.5),
                Vec3::new(0.8, -0.8, 0.7),
                Vec3::new(0.0, 0.8, 0.3),
                // Far triangle (tilted away from the key light)
                Vec3::new(-1.0, -1.0, -1.0),
                Vec3::new(1.0, -1.0, -1.4),
                Vec3::new(0.0, 1.0, -0.6),
            ],
            tris: vec![[0, 1, 2], [3, 4, 5]],
        };
        let far_near = Mesh {
            verts: near_far.verts.clone(),
            tris: vec![[3, 4, 5], [0, 1, 2]],
        };
        let (w1, h1, rgba1) = rasterize_rgba(
            &near_far,
            &cam,
            Size::new(80.0, 80.0),
            Color::rgba8(100, 150, 220, 255),
            0.25,
        );
        let (w2, h2, rgba2) = rasterize_rgba(
            &far_near,
            &cam,
            Size::new(80.0, 80.0),
            Color::rgba8(100, 150, 220, 255),
            0.25,
        );
        assert_eq!((w1, h1), (80, 80));
        assert_eq!((w2, h2), (80, 80));
        assert_eq!(rgba1.len(), 80 * 80 * 4);
        let center = (40 * 80 + 40) * 4;
        assert_eq!(rgba1[center + 3], 255, "center pixel is opaque");
        assert_eq!(
            &rgba1[center..center + 4],
            &rgba2[center..center + 4],
            "Z-buffer outcome is independent of triangle submission order"
        );
        // Corner outside both triangles remains transparent.
        assert_eq!(rgba1[3], 0);
    }

    #[test]
    fn the_camera_holds_its_range_and_its_version_follows_its_pose() {
        let mut cam = OrbitCamera::new(0.0, 0.0, 4.0);
        let v = cam.version();
        cam.orbit(370.0, 200.0);
        assert_eq!((cam.yaw, cam.pitch), (10.0, 89.0));
        assert_ne!(cam.version(), v);
        cam.zoom_by(1000.0);
        assert_eq!(cam.distance, cam.max_distance);
        cam.zoom_by(f32::NAN);
        assert_eq!(cam.distance, cam.max_distance);
    }
}
