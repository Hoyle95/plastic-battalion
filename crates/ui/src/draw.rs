use crate::css::Color;
use crate::{EVERYWHERE, LINE, Quad, SHADOW, TRIANGLE, pack, pack_clip};

pub const POINTS: usize = 64;

pub struct Pen<'a> {
    pub out: &'a mut Vec<Quad>,
    pub clip: [f32; 4],
}

impl<'a> Pen<'a> {
    pub fn new(out: &'a mut Vec<Quad>, clip: [f32; 4]) -> Pen<'a> {
        Pen { out, clip }
    }

    pub fn put(&mut self, mut q: Quad) {
        let grow = match q.kind {
            LINE | TRIANGLE => 1.0,
            SHADOW => q.data[2].abs() + 1.0,
            _ => 0.0,
        };
        let c = self.clip;
        let sound = q.low.iter().chain(&q.size).chain(&q.data).all(|v| v.is_finite());
        if !sound || q.low[0] - grow >= c[2] || q.low[1] - grow >= c[3] || q.low[0] + q.size[0] + grow <= c[0] || q.low[1] + q.size[1] + grow <= c[1] {
            return;
        }
        q.clip = if c == EVERYWHERE { [0, u32::MAX] } else { pack_clip(c) };
        self.out.push(q);
    }

    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], thick: f32, dash: [f32; 2], color: Color) {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        if thick <= 0.0 || color[3] <= 0.0 || long > 1e6 {
            return;
        }
        let half = thick.max(1.0) * 0.5;
        let low = [a[0].min(b[0]) - half, a[1].min(b[1]) - half];
        let high = [a[0].max(b[0]) + half, a[1].max(b[1]) + half];
        let units = |v: f32| (v * 16.0).round().clamp(0.0, 65535.0) as u32;
        self.put(Quad {
            low,
            size: [high[0] - low[0], high[1] - low[1]],
            data: [a[0] - low[0], a[1] - low[1], b[0] - low[0], b[1] - low[1]],
            back: [pack(color, 1.0), units(dash[0]) | units(dash[1]) << 16],
            edge: half.to_bits(),
            kind: LINE,
            ..Quad::fill([0.0; 2], [0.0; 2], 0.0, color)
        });
    }

    pub fn triangle(&mut self, p: [[f32; 2]; 3], outer: u32, color: Color) {
        let turn = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if color[3] <= 0.0 || !turn.is_finite() || turn.abs() < 1e-3 {
            return;
        }
        let (p, outer) = if turn > 0.0 { (p, outer) } else { ([p[0], p[2], p[1]], outer >> 2 & 1 | outer & 2 | (outer & 1) << 2) };
        let low = [0, 1].map(|i| p[0][i].min(p[1][i]).min(p[2][i]));
        let high = [0, 1].map(|i| p[0][i].max(p[1][i]).max(p[2][i]));
        let size = [high[0] - low[0], high[1] - low[1]];
        let part = |i: usize| (((p[2][i] - low[i]) / size[i]).clamp(0.0, 1.0) * 65535.0).round() as u32;
        self.put(Quad {
            low,
            size,
            data: [p[0][0] - low[0], p[0][1] - low[1], p[1][0] - low[0], p[1][1] - low[1]],
            back: [pack(color, 1.0), part(0) | part(1) << 16],
            edge: outer,
            kind: TRIANGLE,
            ..Quad::fill([0.0; 2], [0.0; 2], 0.0, color)
        });
    }

    pub fn fill(&mut self, points: &[[f32; 2]], color: Color) {
        let n = points.len();
        if n < 3 || n > POINTS || color[3] <= 0.0 {
            return;
        }
        let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let area: f32 = (0..n).map(|i| points[i][0] * points[(i + 1) % n][1] - points[(i + 1) % n][0] * points[i][1]).sum();
        let way = area.signum();
        let mut left = [0usize; POINTS];
        (0..n).for_each(|i| left[i] = i);
        let mut count = n;
        while count > 3 {
            let ear = (0..count).find(|&i| {
                let [a, b, c] = [left[(i + count - 1) % count], left[i], left[(i + 1) % count]];
                let [p, q, r] = [points[a], points[b], points[c]];
                cross(p, q, r) * way > 0.0
                    && left[..count].iter().filter(|o| ![a, b, c].contains(o)).all(|&o| {
                        let o = points[o];
                        !(cross(p, q, o) * way >= 0.0 && cross(q, r, o) * way >= 0.0 && cross(r, p, o) * way >= 0.0)
                    })
            });
            let i = ear.unwrap_or(0);
            let [a, b, c] = [left[(i + count - 1) % count], left[i], left[(i + 1) % count]];
            let next = |a: usize, b: usize| ((a + 1) % n == b) as u32;
            self.triangle([points[a], points[b], points[c]], next(a, b) | next(b, c) << 1, color);
            left.copy_within(i + 1..count, i);
            count -= 1;
        }
        let next = |a: usize, b: usize| ((a + 1) % n == b) as u32;
        let [a, b, c] = [left[0], left[1], left[2]];
        self.triangle([points[a], points[b], points[c]], next(a, b) | next(b, c) << 1 | next(c, a) << 2, color);
    }

    pub fn circle(&mut self, at: [f32; 2], r: f32, thick: f32, back: Color, edge: Color) {
        if r > 0.0 && r < 1e5 {
            let r = r + thick * 0.5;
            let q = Quad::fill([at[0] - r, at[1] - r], [r * 2.0; 2], r, back);
            self.put(Quad { data: [r, thick, 0.0, 0.0], edge: pack(edge, 1.0), ..q });
        }
    }

    pub fn arrow(&mut self, a: [f32; 2], b: [f32; 2], thick: f32, dash: [f32; 2], color: Color) {
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        if long < 0.5 || !long.is_finite() {
            return;
        }
        let way = [(b[0] - a[0]) / long, (b[1] - a[1]) / long];
        let head = (thick * 4.0 + 4.0).min(long);
        let neck = [b[0] - way[0] * head, b[1] - way[1] * head];
        let side = [-way[1] * head * 0.5, way[0] * head * 0.5];
        self.line(a, neck, thick, dash, color);
        self.triangle([b, [neck[0] + side[0], neck[1] + side[1]], [neck[0] - side[0], neck[1] - side[1]]], 7, color);
    }

    pub fn outline(&mut self, points: &[[f32; 2]], shut: bool, thick: f32, dash: [f32; 2], color: Color) {
        let n = points.len();
        for i in 0..if shut && n > 2 { n } else { n.saturating_sub(1) } {
            self.line(points[i], points[(i + 1) % n], thick, dash, color);
        }
    }
}
