// SPDX-License-Identifier: MIT
//! A very small 3D painter: flat triangles with a depth buffer and a haze in the distance.

use crate::{Canvas, Rgb, SCREEN_H, SCREEN_W};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct P3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn p3(x: f32, y: f32, z: f32) -> P3 {
    P3 { x, y, z }
}

impl P3 {
    pub fn plus(self, o: P3, k: f32) -> P3 {
        p3(self.x + o.x * k, self.y + o.y * k, self.z + o.z * k)
    }
    pub fn minus(self, o: P3) -> P3 {
        p3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn dot(self, o: P3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: P3) -> P3 {
        p3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn unit(self) -> P3 {
        let n = self.dot(self).sqrt().max(1e-6);
        p3(self.x / n, self.y / n, self.z / n)
    }
}

pub fn blend(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        ((x + (y - x) * t) as u32) << shift
    };
    channel(16) | channel(8) | channel(0)
}

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub eye: P3,
    pub right: P3,
    pub up: P3,
    pub ahead: P3,
    pub focal: f32,
    pub cx: f32,
    pub cy: f32,
}

const NEAR: f32 = 0.3;

impl Camera {
    /// Looking from `eye` to `target`, with `up` as near as can be to the top of the screen.
    pub fn looking(eye: P3, target: P3, up: P3, focal: f32, cx: f32, cy: f32) -> Camera {
        let ahead = target.minus(eye).unit();
        let right = up.cross(ahead).unit();
        Camera { eye, right, up: ahead.cross(right), ahead, focal, cx, cy }
    }

    /// In the eye's own frame: right, up, depth.
    fn seen(&self, p: P3) -> P3 {
        let v = p.minus(self.eye);
        p3(v.dot(self.right), v.dot(self.up), v.dot(self.ahead))
    }

    /// The screen row of the horizon in column `x`.
    pub fn horizon(&self, x: f32) -> f32 {
        let across = (x - self.cx) / self.focal;
        self.cy + self.focal * (self.ahead.y + self.right.y * across) / self.up.y.max(0.2)
    }
}

pub struct Painter3d<'a> {
    pub canvas: &'a mut Canvas,
    pub camera: Camera,
    /// 1/depth of what is drawn: larger is nearer.
    depth: Vec<f32>,
    /// What the distance fades into, and the depths between which it does.
    pub haze: Rgb,
    pub near_haze: f32,
    pub far_haze: f32,
}

impl<'a> Painter3d<'a> {
    pub fn new(canvas: &'a mut Canvas, camera: Camera, haze: Rgb, near_haze: f32, far_haze: f32) -> Self {
        Painter3d { canvas, camera, depth: vec![0.0; (SCREEN_W * SCREEN_H) as usize], haze, near_haze, far_haze }
    }

    pub fn quad(&mut self, a: P3, b: P3, c: P3, d: P3, color: Rgb) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    pub fn tri(&mut self, a: P3, b: P3, c: P3, color: Rgb) {
        let seen = [self.camera.seen(a), self.camera.seen(b), self.camera.seen(c)];
        // cut at the near plane
        let mut shape = [P3::default(); 4];
        let mut n = 0;
        for i in 0..3 {
            let (p, q) = (seen[i], seen[(i + 1) % 3]);
            if p.z >= NEAR {
                shape[n] = p;
                n += 1;
            }
            if (p.z >= NEAR) != (q.z >= NEAR) {
                shape[n] = p.plus(q.minus(p), (NEAR - p.z) / (q.z - p.z));
                n += 1;
            }
        }
        if n < 3 {
            return;
        }
        let far = (seen[0].z + seen[1].z + seen[2].z) / 3.0;
        let color = blend(color, self.haze, (far - self.near_haze) / (self.far_haze - self.near_haze).max(1.0));
        let cam = self.camera;
        let flat = shape.map(|p| {
            let k = 1.0 / p.z.max(NEAR);
            p3(cam.cx + cam.focal * p.x * k, cam.cy - cam.focal * p.y * k, k)
        });
        for i in 1..n - 1 {
            self.fill([flat[0], flat[i], flat[i + 1]], color);
        }
    }

    /// A triangle on the screen: x, y and 1/depth at each corner.
    fn fill(&mut self, mut t: [P3; 3], color: Rgb) {
        t.sort_by(|a, b| a.y.total_cmp(&b.y));
        let [top, mid, low] = t;
        let first = (top.y - 0.5).ceil().max(0.0) as i32;
        let last = (low.y - 0.5).floor().min((SCREEN_H - 1) as f32) as i32;
        for y in first..=last {
            let at = y as f32 + 0.5;
            let on = |a: P3, b: P3| {
                let f = ((at - a.y) / (b.y - a.y).max(1e-6)).clamp(0.0, 1.0);
                a.plus(b.minus(a), f)
            };
            let one = on(top, low);
            let other = if at < mid.y { on(top, mid) } else { on(mid, low) };
            let (a, b) = if one.x <= other.x { (one, other) } else { (other, one) };
            let from = (a.x - 0.5).ceil().max(0.0) as i32;
            let to = (b.x - 0.5).floor().min((SCREEN_W - 1) as f32) as i32;
            if from > to {
                continue;
            }
            let step = (b.z - a.z) / (b.x - a.x).max(1e-6);
            let mut k = a.z + step * (from as f32 + 0.5 - a.x);
            let line = &mut self.depth[(y * SCREEN_W + from) as usize..=(y * SCREEN_W + to) as usize];
            for (x, held) in (from..).zip(line) {
                if k > *held {
                    *held = k;
                    self.canvas.set(x, y, color);
                }
                k += step;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearer_triangle_wins_and_what_is_behind_the_eye_is_cut() {
        let mut c = Canvas::new(SCREEN_W, SCREEN_H, 0);
        let camera = Camera::looking(p3(0.0, 0.0, 0.0), p3(0.0, 0.0, 1.0), p3(0.0, 1.0, 0.0), 100.0, 160.0, 85.0);
        assert!((camera.horizon(0.0) - 85.0).abs() < 1e-3);
        let mut s = Painter3d::new(&mut c, camera, 0, 100.0, 200.0);
        let wall = |s: &mut Painter3d, z: f32, half: f32, color| {
            s.quad(p3(-half, -half, z), p3(half, -half, z), p3(half, half, z), p3(-half, half, z), color)
        };
        wall(&mut s, 2.0, 0.5, 0x00ff00);
        wall(&mut s, 5.0, 4.0, 0xff0000);
        // a floor reaching behind the eye
        s.quad(p3(-9.0, -1.0, -5.0), p3(9.0, -1.0, -5.0), p3(9.0, -1.0, 4.0), p3(-9.0, -1.0, 4.0), 0x0000ff);
        assert_eq!(c.get(160, 85), Some(0x00ff00));
        assert_eq!(c.get(110, 85), Some(0xff0000));
        assert_eq!(c.get(160, 169), Some(0x0000ff));
        assert_eq!(c.get(160, 10), Some(0xff0000));
        assert_eq!(c.get(160, 0), Some(0), "above the wall");
    }
}
