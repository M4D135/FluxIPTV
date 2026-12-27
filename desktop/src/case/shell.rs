#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Surface {
    Front,
    Back,
    Edge,
    Spine,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Triangle {
    pub surface: Surface,
    pub vertices: [Vertex; 3],
}

#[derive(Copy, Clone)]
struct Sample {
    p: [f32; 3],
    n: [f32; 3],
}

fn ring(
    inset: f32,
    depth: f32,
    (normal_xy, normal_z): (f32, f32),
    x: f32,
    y: f32,
    radius: f32,
    segments: usize,
) -> Vec<Sample> {
    let w = x - inset;
    let h = y - inset;
    let r = (radius - inset).max(0.012);
    let centres: [[f32; 2]; 4] = [
        [w - r, h - r],
        [-w + r, h - r],
        [-w + r, -h + r],
        [w - r, -h + r],
    ];
    let mut out = Vec::with_capacity(4 * (segments + 1));
    for (k, centre) in centres.iter().enumerate() {
        for j in 0..=segments {
            let a = (k as f32 + j as f32 / segments as f32) * std::f32::consts::FRAC_PI_2;
            let (s, c) = a.sin_cos();
            out.push(Sample {
                p: [centre[0] + r * c, centre[1] + r * s, depth],
                n: [normal_xy * c, normal_xy * s, normal_z],
            });
        }
    }
    out
}

fn tri(samples: &[Sample], face: Surface, x: f32, y: f32, z: f32, bevel: f32) -> Triangle {
    let mut vertices = [Vertex {
        position: [0.0; 3],
        normal: [0.0; 3],
        uv: [0.0; 2],
    }; 3];
    for (i, s) in samples.iter().enumerate() {
        let p = s.p;
        let u = p[0] / (2.0 * (x - bevel)) + 0.5;
        let t = 0.5 - p[1] / (2.0 * (y - bevel));
        let uv = match face {
            Surface::Front => [u, t],
            Surface::Back => [1.0 - u, t],
            Surface::Spine => [(z - p[2]) / (2.0 * z), 0.5 - p[1] / (2.0 * y)],
            Surface::Edge => [p[2] / (2.0 * z) + 0.5, 0.5 - p[1] / (2.0 * y)],
        };
        vertices[i] = Vertex {
            position: p,
            normal: s.n,
            uv,
        };
    }
    Triangle {
        surface: face,
        vertices,
    }
}

pub fn premium(
    segments: usize,
    half_depth: f32,
    half_width: f32,
    half_height: f32,
    bevel: f32,
    radius: f32,
) -> Vec<Triangle> {
    let segments = segments.clamp(1, 8);
    let x = if half_width.is_finite() {
        half_width.clamp(0.5, 2.0)
    } else {
        1.0
    };
    let y = if half_height.is_finite() {
        half_height.clamp(0.5, 2.0)
    } else {
        1.5
    };
    let z = if half_depth.is_finite() {
        half_depth.clamp(0.07, 0.40)
    } else {
        0.14
    };
    let bevel = if bevel.is_finite() {
        bevel.clamp(0.012, z * 0.8)
    } else {
        0.047
    };
    let radius = if radius.is_finite() {
        (bevel + 0.012).max(radius.min(0.2))
    } else {
        0.075
    };
    let q: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let rings = [
        ring(bevel, z, (0.0, 1.0), x, y, radius, segments),
        ring(
            bevel * (1.0 - q),
            z - bevel * (1.0 - q),
            (q, q),
            x,
            y,
            radius,
            segments,
        ),
        ring(0.0, z - bevel, (1.0, 0.0), x, y, radius, segments),
        ring(0.0, 0.006, (1.0, 0.0), x, y, radius, segments),
        ring(0.006, 0.0, (1.0, 0.0), x, y, radius, segments),
        ring(0.0, -0.006, (1.0, 0.0), x, y, radius, segments),
        ring(0.0, -z + bevel, (1.0, 0.0), x, y, radius, segments),
        ring(
            bevel * (1.0 - q),
            -z + bevel * (1.0 - q),
            (q, -q),
            x,
            y,
            radius,
            segments,
        ),
        ring(bevel, -z, (0.0, -1.0), x, y, radius, segments),
    ];
    let ring_count = 4 * (segments + 1);
    let mut out = Vec::with_capacity(18 * ring_count);
    let f = Sample {
        p: [0.0, 0.0, z],
        n: [0.0, 0.0, 1.0],
    };
    let b = Sample {
        p: [0.0, 0.0, -z],
        n: [0.0, 0.0, -1.0],
    };
    for i in 0..ring_count {
        let j = (i + 1) % ring_count;
        out.push(tri(
            &[f, rings[0][i], rings[0][j]],
            Surface::Front,
            x,
            y,
            z,
            bevel,
        ));
        out.push(tri(
            &[b, rings[8][j], rings[8][i]],
            Surface::Back,
            x,
            y,
            z,
            bevel,
        ));
    }
    let left_straight = 2 * (segments + 1) - 1;
    for k in 0..rings.len() - 1 {
        for i in 0..ring_count {
            let j = (i + 1) % ring_count;
            let a = rings[k][i];
            let bb = rings[k][j];
            let c = rings[k + 1][j];
            let d = rings[k + 1][i];
            let surface = if i == left_straight && (2..=5).contains(&k) {
                Surface::Spine
            } else {
                Surface::Edge
            };
            out.push(tri(&[a, d, c], surface, x, y, z, bevel));
            out.push(tri(&[a, c, bb], surface, x, y, z, bevel));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-5
    }

    fn count(mesh: &[Triangle], surface: Surface) -> usize {
        mesh.iter().filter(|t| t.surface == surface).count()
    }

    fn vertices(mesh: &[Triangle], surface: Surface) -> Vec<Vertex> {
        mesh.iter()
            .filter(|t| t.surface == surface)
            .flat_map(|t| t.vertices.iter().copied())
            .collect()
    }

    fn check_bounds_and_normals(mesh: &[Triangle], x: f32, y: f32, z: f32) {
        for t in mesh {
            for v in t.vertices {
                assert!(v.position[0].abs() <= x + 1e-6, "{:?}", v.position);
                assert!(v.position[1].abs() <= y + 1e-6, "{:?}", v.position);
                assert!(v.position[2].abs() <= z + 1e-6, "{:?}", v.position);
                let len = (v.normal[0] * v.normal[0]
                    + v.normal[1] * v.normal[1]
                    + v.normal[2] * v.normal[2])
                    .sqrt();
                assert!((len - 1.0).abs() <= 1e-4, "{:?}", v.normal);
            }
        }
    }

    fn check_closed(mesh: &[Triangle]) {
        let mut edges: HashMap<_, usize> = HashMap::new();
        let key = |p: &[f32; 3]| (p[0].to_bits(), p[1].to_bits(), p[2].to_bits());
        for t in mesh {
            for i in 0..3 {
                let a = key(&t.vertices[i].position);
                let b = key(&t.vertices[(i + 1) % 3].position);
                let e = if a <= b { (a, b) } else { (b, a) };
                *edges.entry(e).or_insert(0) += 1;
            }
        }
        assert_eq!(edges.len(), mesh.len() * 3 / 2);
        assert!(edges.values().all(|&n| n == 2));
    }

    #[test]
    fn default_counts_bounds_outward_and_closed() {
        let mesh = premium(4, 0.14, 1.0, 1.5, 0.047, 0.075);
        assert_eq!(mesh.len(), 360);
        assert_eq!(count(&mesh, Surface::Front), 20);
        assert_eq!(count(&mesh, Surface::Back), 20);
        assert_eq!(count(&mesh, Surface::Spine), 8);
        assert_eq!(count(&mesh, Surface::Edge), 312);
        check_bounds_and_normals(&mesh, 1.0, 1.5, 0.14);
        check_closed(&mesh);
        for t in &mesh {
            let c = [
                (t.vertices[0].position[0] + t.vertices[1].position[0] + t.vertices[2].position[0])
                    / 3.0,
                (t.vertices[0].position[1] + t.vertices[1].position[1] + t.vertices[2].position[1])
                    / 3.0,
                (t.vertices[0].position[2] + t.vertices[1].position[2] + t.vertices[2].position[2])
                    / 3.0,
            ];
            let n = t.vertices[0].normal;
            assert!(c[0] * n[0] + c[1] * n[1] + c[2] * n[2] > 0.0, "{:?}", t);
        }
    }

    #[test]
    fn front_and_back_uv_upright_and_reversed() {
        let mesh = premium(4, 0.14, 1.0, 1.5, 0.047, 0.075);
        for surface in [Surface::Front, Surface::Back] {
            let vs = vertices(&mesh, surface);
            let top = vs
                .iter()
                .max_by(|a, b| a.position[1].partial_cmp(&b.position[1]).unwrap())
                .unwrap();
            let bottom = vs
                .iter()
                .min_by(|a, b| a.position[1].partial_cmp(&b.position[1]).unwrap())
                .unwrap();
            assert!(near(top.uv[1], 0.0), "{:?}", top);
            assert!(near(bottom.uv[1], 1.0), "{:?}", bottom);
            for v in vs {
                let u = v.position[0] / (2.0 * (1.0 - 0.047)) + 0.5;
                let t = 0.5 - v.position[1] / (2.0 * (1.5 - 0.047));
                let expected_x = if surface == Surface::Front {
                    u
                } else {
                    1.0 - u
                };
                assert!(near(v.uv[0], expected_x) && near(v.uv[1], t), "{:?}", v);
            }
        }
        let front = mesh.first().unwrap();
        let back = mesh.get(1).unwrap();
        assert_eq!(front.surface, Surface::Front);
        assert_eq!(back.surface, Surface::Back);
        assert_eq!(front.vertices[0].position[0], back.vertices[0].position[0]);
        assert!(near(front.vertices[0].uv[0] + back.vertices[0].uv[0], 1.0));
        // Same ring point, front vs back: x/y equal, u mirrored.
        assert_eq!(front.vertices[1].position[0], back.vertices[2].position[0]);
        assert_eq!(front.vertices[1].position[1], back.vertices[2].position[1]);
        assert!(near(front.vertices[1].uv[0] + back.vertices[2].uv[0], 1.0));
    }

    #[test]
    fn edge_spine_uv_and_middle_groove() {
        let mesh = premium(4, 0.14, 1.0, 1.5, 0.047, 0.075);
        for v in vertices(&mesh, Surface::Edge) {
            assert!(near(v.uv[0], v.position[2] / (2.0 * 0.14) + 0.5), "{:?}", v);
            assert!(near(v.uv[1], 0.5 - v.position[1] / (2.0 * 1.5)), "{:?}", v);
        }
        let spine = vertices(&mesh, Surface::Spine);
        assert_eq!(spine.len(), 24);
        for v in spine {
            assert!(v.position[0] <= -0.99 + 1e-6, "{:?}", v.position);
            assert!(
                near(v.uv[0], (0.14 - v.position[2]) / (2.0 * 0.14)),
                "{:?}",
                v
            );
            assert!(near(v.uv[1], 0.5 - v.position[1] / (2.0 * 1.5)), "{:?}", v);
        }
        let all: Vec<Vertex> = mesh
            .iter()
            .flat_map(|t| t.vertices.iter().copied())
            .collect();
        for z in [0.006, 0.0, -0.006] {
            assert!(
                all.iter().any(|v| near(v.position[2], z)),
                "missing groove depth {}",
                z
            );
        }
    }

    #[test]
    fn clamps_segments_and_non_finite_inputs() {
        let mesh = premium(99, 10.0, 10.0, 10.0, 10.0, 10.0);
        assert_eq!(mesh.len(), 648);
        check_bounds_and_normals(&mesh, 2.0, 2.0, 0.40);
        check_closed(&mesh);

        let mesh = premium(
            0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
            f32::INFINITY,
        );
        assert_eq!(mesh.len(), 144);
        assert_eq!(count(&mesh, Surface::Spine), 8);
        check_bounds_and_normals(&mesh, 1.0, 1.5, 0.14);

        let mesh = premium(4, 0.01, 0.1, 0.1, 0.0, 0.0);
        assert_eq!(mesh.len(), 360);
        check_bounds_and_normals(&mesh, 0.5, 0.5, 0.07);
        check_closed(&mesh);
    }
}
