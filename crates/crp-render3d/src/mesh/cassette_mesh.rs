use super::{DynamicTransform, Material3D, Mesh3D, MeshPart, TextureSlot, Vertex3D};
use crp_core::model::{CassetteDesignModel, LabelShape, RgbColor, ShellStyle};
use glam::Vec3;
use std::f32::consts::{PI, TAU};

pub const SHELL_HALF_W: f32 = 385.0;
pub const SHELL_HALF_H: f32 = 241.5;
pub const SHELL_CORNER_R: f32 = 26.0;

pub const Z_SHELL: f32 = 34.0;
pub const Z_SHELL_BEVEL: f32 = 29.5;
pub const Z_TRAP: f32 = 44.5;
pub const Z_TRAP_BEVEL: f32 = 41.5;
pub const Z_LABEL: f32 = 34.45;
pub const Z_WINDOW_GLASS: f32 = 29.5;

pub const SPOOL_X: f32 = 158.5;
pub const SPOOL_Y: f32 = 241.5 - 221.0; // +20.5
pub const SPOOL_HOLE_R: f32 = 44.5;
pub const TAPE_MIN_R: f32 = 90.0;
pub const TAPE_MAX_R: f32 = 160.0;

pub const ROLLER_X: f32 = 316.0;
pub const ROLLER_Y: f32 = 241.5 - 434.0; // -192.5
pub const ROLLER_BARREL_R: f32 = 17.5;
pub const ROLLER_FLANGE_R: f32 = 22.0;
pub const ROLLER_SPIN_MULT: f32 = 2.8;

pub const LABEL_HALF_W: f32 = 340.0;
pub const LABEL_Y_TOP: f32 = 241.5 - 38.0; // +203.5
pub const LABEL_Y_BOT: f32 = 241.5 - 357.0; // -115.5

pub const WIN_HALF_W: f32 = 79.0;
pub const WIN_Y_TOP: f32 = 241.5 - 182.0; // +59.5
pub const WIN_Y_BOT: f32 = 241.5 - 263.0; // -21.5

pub const WIDE_WIN_HALF_W: f32 = 282.0;
pub const WIDE_WIN_CY: f32 = 241.5 - 216.0; // +25.5
pub const WIDE_WIN_HALF_H: f32 = 82.0;

pub const SCREW_CENTERS: [[f32; 2]; 5] = [
    [0.0, 241.5 - 408.0],
    [360.0, 241.5 - 23.0],
    [-360.0, 241.5 - 23.0],
    [360.0, 241.5 - 460.0],
    [-360.0, 241.5 - 460.0],
];

/// Physical mm scale factor: a standard Compact Cassette is 100.4 mm wide.
pub const EXPORT_SCALE_MM: f32 = 100.4 / (2.0 * SHELL_HALF_W);

pub struct CassetteMesh {
    pub shell_style: ShellStyle,
    pub label_shape: LabelShape,
    pub mesh: Mesh3D,
    tape_left_part: usize,
    tape_right_part: usize,
    tape_ribbon_part: usize,
    last_left_r: f32,
    last_right_r: f32,
}

impl CassetteMesh {
    pub fn build(design: &CassetteDesignModel, progress_side_a: f32) -> Self {
        let shell_style = design.design.shell_style();
        let label_shape = design.design.label_shape();
        let translucency = design.effective_translucency();
        let translucent = translucency > 0.01;
        let crystal_boost = ((translucency - 0.55) / 0.45).clamp(0.0, 1.0);

        let case_col = design.case_color;
        let trap_col = design.trapezoid_color();
        let spool_col = design.spool_color;

        let eff_case = if crystal_boost > 0.0 {
            case_col.lighten(0.32 * crystal_boost)
        } else {
            case_col
        };
        let eff_trap = if crystal_boost > 0.0 {
            trap_col.lighten(0.28 * crystal_boost)
        } else {
            trap_col
        };

        let shell_alpha = design.shell_alpha();
        let trap_alpha = if translucent {
            (shell_alpha + 0.07).min(0.96)
        } else {
            1.0
        };
        let shell_ks = 0.22 + (0.60 - 0.22) * translucency;
        let shell_shin = 42.0 + (132.0 - 42.0) * translucency;
        let shell_fres = 0.05 + (0.36 - 0.05) * translucency;

        let mat_shell = Material3D::new(
            "shell_plastic",
            eff_case.to_f32_rgb(),
            shell_alpha,
            shell_ks,
            shell_shin,
            shell_fres,
            0.0,
        );
        let mat_trap = Material3D::new(
            "trapezoid_plastic",
            eff_trap.to_f32_rgb(),
            trap_alpha,
            shell_ks,
            shell_shin,
            shell_fres,
            0.0,
        );
        let mat_cavity = Material3D::new(
            "inner_cavity",
            RgbColor::from_hex(0x1B1C20).to_f32_rgb(),
            1.0,
            0.06,
            16.0,
            0.0,
            0.0,
        );
        let mat_win_back = Material3D::new(
            "window_backing",
            if shell_style == ShellStyle::OvalWindow {
                RgbColor::from_hex(0xDFE8F0).to_f32_rgb()
            } else {
                RgbColor::from_hex(0xC9C5BB).to_f32_rgb()
            },
            1.0,
            0.06,
            16.0,
            0.0,
            0.0,
        );
        let mat_label_a = Material3D::new("label_side_a", [1.0, 1.0, 1.0], 1.0, 0.04, 16.0, 0.01, 0.0)
            .with_texture(TextureSlot::LabelA);
        let mat_label_b = Material3D::new("label_side_b", [1.0, 1.0, 1.0], 1.0, 0.04, 16.0, 0.01, 0.0)
            .with_texture(TextureSlot::LabelB);

        let glass_alpha = if shell_style == ShellStyle::WideWindow {
            0.22
        } else {
            0.16
        };
        let glass_rgb = if shell_style == ShellStyle::WideWindow {
            RgbColor::from_hex(0x98A8B8).to_f32_rgb()
        } else {
            RgbColor::from_hex(0xEEF4FA).to_f32_rgb()
        };
        let mut mat_glass =
            Material3D::new("acrylic_glass", glass_rgb, glass_alpha, 0.65, 160.0, 0.28, 0.0);
        if shell_style == ShellStyle::Standard {
            mat_glass = mat_glass.with_texture(TextureSlot::WindowGlass);
        }

        let mat_screw = Material3D::new(
            "metal_screw",
            RgbColor::from_hex(0x9CA1A8).to_f32_rgb(),
            1.0,
            0.68,
            92.0,
            0.12,
            0.75,
        );
        let mat_screw_slot = Material3D::new(
            "screw_slot",
            RgbColor::from_hex(0x2A2D32).to_f32_rgb(),
            1.0,
            0.12,
            24.0,
            0.0,
            0.30,
        );
        let mat_spool = Material3D::new(
            "spool_plastic",
            spool_col.to_f32_rgb(),
            1.0,
            0.26,
            48.0,
            0.04,
            0.0,
        );
        let mat_spool_rib = Material3D::new(
            "spool_rib",
            spool_col.scale(0.56).to_f32_rgb(),
            1.0,
            0.18,
            32.0,
            0.02,
            0.0,
        );
        let mat_spool_marker = Material3D::new(
            "spool_marker",
            RgbColor::from_hex(0xD63031).to_f32_rgb(),
            1.0,
            0.24,
            44.0,
            0.03,
            0.0,
        );
        let mat_roller = Material3D::new(
            "guide_roller",
            RgbColor::from_hex(0xEBE8E0).to_f32_rgb(),
            1.0,
            0.30,
            56.0,
            0.04,
            0.0,
        );
        let mat_roller_rib = Material3D::new(
            "guide_roller_rib",
            RgbColor::from_hex(0x9B9890).to_f32_rgb(),
            1.0,
            0.20,
            32.0,
            0.02,
            0.0,
        );
        let mat_copper = Material3D::new(
            "pressure_spring",
            RgbColor::from_hex(0xB87333).to_f32_rgb(),
            1.0,
            0.65,
            84.0,
            0.10,
            0.80,
        );
        let mat_tape = Material3D::new(
            "magnetic_tape",
            RgbColor::from_hex(0x3B2A21).to_f32_rgb(),
            1.0,
            0.22,
            40.0,
            0.04,
            0.0,
        );

        let mut mesh = Mesh3D::default();

        // 1. Internal cavity & backing (opaque)
        build_internal_cavity(&mut mesh, shell_style, translucent, mat_cavity, mat_win_back);
        build_guide_rollers(&mut mesh, mat_roller, mat_roller_rib);
        build_pressure_pad(&mut mesh, mat_copper);

        // 2. Dynamic rotating toothed spools
        build_spool(
            &mut mesh,
            "spool_left",
            -SPOOL_X,
            SPOOL_Y,
            DynamicTransform::LeftSpool,
            mat_spool.clone(),
            mat_spool_rib.clone(),
            mat_spool_marker.clone(),
        );
        build_spool(
            &mut mesh,
            "spool_right",
            SPOOL_X,
            SPOOL_Y,
            DynamicTransform::RightSpool,
            mat_spool,
            mat_spool_rib,
            mat_spool_marker,
        );

        // 3. Dynamic wound magnetic tape packs & running tape ribbon
        let tape_left_part = mesh.add_part(MeshPart::new(
            "tape_pack_left",
            mat_tape.clone(),
            DynamicTransform::Static,
            false,
        ));
        let tape_right_part = mesh.add_part(MeshPart::new(
            "tape_pack_right",
            mat_tape.clone(),
            DynamicTransform::Static,
            false,
        ));
        let tape_ribbon_part = mesh.add_part(MeshPart::new(
            "tape_ribbon",
            mat_tape,
            DynamicTransform::Static,
            false,
        ));

        // 4. Opaque stickers & 5 metallic screws
        build_labels(&mut mesh, label_shape, shell_style, mat_label_a, mat_label_b);
        build_screws(&mut mesh, mat_screw, mat_screw_slot);

        // 5. Outer housing, lateral grips, trapezoid, and acrylic window glass
        build_main_shell(&mut mesh, shell_style, mat_shell.clone(), translucent);
        build_lateral_grips(&mut mesh, mat_shell, translucent);
        build_trapezoid(&mut mesh, mat_trap, translucent);
        if !translucent {
            build_window_glass(&mut mesh, shell_style, mat_glass);
        }

        let mut cm = Self {
            shell_style,
            label_shape,
            mesh,
            tape_left_part,
            tape_right_part,
            tape_ribbon_part,
            last_left_r: -1.0,
            last_right_r: -1.0,
        };
        cm.update_tape_packs(progress_side_a);
        cm
    }

    /// Rebuilds the wound magnetic tape cylinders & running tangent tape ribbon when radius changes.
    pub fn update_tape_packs(&mut self, progress_side_a: f32) -> bool {
        let p = progress_side_a.clamp(0.0, 1.0);
        let right_r = TAPE_MIN_R + (TAPE_MAX_R - TAPE_MIN_R) * p;
        let left_r = TAPE_MAX_R - (TAPE_MAX_R - TAPE_MIN_R) * p;

        if (left_r - self.last_left_r).abs() < 0.35 && (right_r - self.last_right_r).abs() < 0.35 {
            return false;
        }
        self.last_left_r = left_r;
        self.last_right_r = right_r;

        self.mesh.parts[self.tape_left_part].vertices.clear();
        self.mesh.parts[self.tape_left_part].indices.clear();
        self.mesh.parts[self.tape_right_part].vertices.clear();
        self.mesh.parts[self.tape_right_part].indices.clear();
        self.mesh.parts[self.tape_ribbon_part].vertices.clear();
        self.mesh.parts[self.tape_ribbon_part].indices.clear();

        build_tape_pack_cylinder(
            &mut self.mesh.parts[self.tape_left_part],
            -SPOOL_X,
            SPOOL_Y,
            TAPE_MIN_R,
            left_r,
        );
        build_tape_pack_cylinder(
            &mut self.mesh.parts[self.tape_right_part],
            SPOOL_X,
            SPOOL_Y,
            TAPE_MIN_R,
            right_r,
        );
        build_running_tape_ribbon(&mut self.mesh.parts[self.tape_ribbon_part], left_r, right_r);
        true
    }
}

fn rounded_rect_ring(cx: f32, cy: f32, hw: f32, hh: f32, r: f32, corner_segs: usize) -> Vec<[f32; 2]> {
    let r = r.min(hw).min(hh);
    let mut pts = Vec::with_capacity(corner_segs * 4 + 4);
    let corners = [
        (cx + hw - r, cy + hh - r, 0.0f32),
        (cx - hw + r, cy + hh - r, PI * 0.5),
        (cx - hw + r, cy - hh + r, PI),
        (cx + hw - r, cy - hh + r, PI * 1.5),
    ];
    for (kx, ky, start_a) in corners {
        for i in 0..=corner_segs {
            let a = start_a + (PI * 0.5) * (i as f32 / corner_segs as f32);
            pts.push([kx + r * a.cos(), ky + r * a.sin()]);
        }
    }
    pts
}

fn circle_ring(cx: f32, cy: f32, r: f32, segs: usize, ccw: bool) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity(segs);
    for i in 0..segs {
        let frac = i as f32 / segs as f32;
        let a = if ccw { frac * TAU } else { -frac * TAU };
        pts.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
    pts
}

fn ellipse_ring(cx: f32, cy: f32, rx: f32, ry: f32, segs: usize, ccw: bool) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity(segs);
    for i in 0..segs {
        let frac = i as f32 / segs as f32;
        let a = if ccw { frac * TAU } else { -frac * TAU };
        pts.push([cx + rx * a.cos(), cy + ry * a.sin()]);
    }
    pts
}

/// Triangulates a 2D polygon with holes onto `z` using `earcutr`, emitting outward-facing triangles.
fn add_extruded_plate_face(
    part: &mut MeshPart,
    outer: &[[f32; 2]],
    holes: &[Vec<[f32; 2]>],
    z: f32,
    normal_z: f32,
) {
    let mut coords: Vec<f64> = Vec::with_capacity((outer.len() + holes.iter().map(Vec::len).sum::<usize>()) * 2);
    let mut hole_indices: Vec<usize> = Vec::with_capacity(holes.len());

    for p in outer {
        coords.push(p[0] as f64);
        coords.push(p[1] as f64);
    }
    for hole in holes {
        hole_indices.push(coords.len() / 2);
        for p in hole {
            coords.push(p[0] as f64);
            coords.push(p[1] as f64);
        }
    }

    let Ok(tris) = earcutr::earcut(&coords, &hole_indices, 2) else {
        return;
    };

    let base = part.vertices.len() as u32;
    let count = coords.len() / 2;
    for i in 0..count {
        let x = coords[2 * i] as f32;
        let y = coords[2 * i + 1] as f32;
        part.vertices.push(Vertex3D::new(
            [x, y, z],
            [0.0, 0.0, normal_z],
            [(x + SHELL_HALF_W) / (2.0 * SHELL_HALF_W), 1.0 - (y + SHELL_HALF_H) / (2.0 * SHELL_HALF_H)],
        ));
    }
    for tri in tris.chunks_exact(3) {
        if normal_z >= 0.0 {
            part.indices
                .extend_from_slice(&[base + tri[0] as u32, base + tri[1] as u32, base + tri[2] as u32]);
        } else {
            part.indices
                .extend_from_slice(&[base + tri[0] as u32, base + tri[2] as u32, base + tri[1] as u32]);
        }
    }
}

/// Connects two closed rings `ring0` (at `z0`) and `ring1` (at `z1`) with smooth outward normals.
fn add_ring_strip(part: &mut MeshPart, ring0: &[[f32; 2]], z0: f32, ring1: &[[f32; 2]], z1: f32, flip_winding: bool) {
    let n = ring0.len().min(ring1.len());
    if n < 3 {
        return;
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let p00 = Vec3::new(ring0[i][0], ring0[i][1], z0);
        let p10 = Vec3::new(ring0[j][0], ring0[j][1], z0);
        let p11 = Vec3::new(ring1[j][0], ring1[j][1], z1);
        let p01 = Vec3::new(ring1[i][0], ring1[i][1], z1);
        let mut norm = (p10 - p00).cross(p01 - p00);
        if flip_winding {
            norm = -norm;
        }
        let norm = norm.normalize_or_zero().to_array();
        let v00 = Vertex3D::new(p00.to_array(), norm, [0.0, 0.0]);
        let v10 = Vertex3D::new(p10.to_array(), norm, [1.0, 0.0]);
        let v11 = Vertex3D::new(p11.to_array(), norm, [1.0, 1.0]);
        let v01 = Vertex3D::new(p01.to_array(), norm, [0.0, 1.0]);
        if flip_winding {
            part.add_quad(v00, v01, v11, v10);
        } else {
            part.add_quad(v00, v10, v11, v01);
        }
    }
}

fn add_box(part: &mut MeshPart, x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32) {
    let faces = [
        // +Z
        ([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], [0.0, 0.0, 1.0]),
        // -Z
        ([x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [0.0, 0.0, -1.0]),
        // +Y
        ([x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0], [0.0, 1.0, 0.0]),
        // -Y
        ([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], [0.0, -1.0, 0.0]),
        // +X
        ([x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [1.0, 0.0, 0.0]),
        // -X
        ([x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [-1.0, 0.0, 0.0]),
    ];
    for (a, b, c, d, n) in faces {
        part.add_quad(
            Vertex3D::new(a, n, [0.0, 0.0]),
            Vertex3D::new(b, n, [1.0, 0.0]),
            Vertex3D::new(c, n, [1.0, 1.0]),
            Vertex3D::new(d, n, [0.0, 1.0]),
        );
    }
}

fn add_hollow_cylinder(
    part: &mut MeshPart,
    cx: f32,
    cy: f32,
    r_inner: f32,
    r_outer: f32,
    z0: f32,
    z1: f32,
    segs: usize,
) {
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());

        let ox0 = cx + r_outer * c0;
        let oy0 = cy + r_outer * s0;
        let ox1 = cx + r_outer * c1;
        let oy1 = cy + r_outer * s1;
        let ix0 = cx + r_inner * c0;
        let iy0 = cy + r_inner * s0;
        let ix1 = cx + r_inner * c1;
        let iy1 = cy + r_inner * s1;

        // Front cap (+Z)
        part.add_quad(
            Vertex3D::new([ix0, iy0, z1], [0.0, 0.0, 1.0], [0.0, 0.0]),
            Vertex3D::new([ox0, oy0, z1], [0.0, 0.0, 1.0], [1.0, 0.0]),
            Vertex3D::new([ox1, oy1, z1], [0.0, 0.0, 1.0], [1.0, 1.0]),
            Vertex3D::new([ix1, iy1, z1], [0.0, 0.0, 1.0], [0.0, 1.0]),
        );
        // Back cap (-Z)
        part.add_quad(
            Vertex3D::new([ix0, iy0, z0], [0.0, 0.0, -1.0], [0.0, 0.0]),
            Vertex3D::new([ix1, iy1, z0], [0.0, 0.0, -1.0], [0.0, 1.0]),
            Vertex3D::new([ox1, oy1, z0], [0.0, 0.0, -1.0], [1.0, 1.0]),
            Vertex3D::new([ox0, oy0, z0], [0.0, 0.0, -1.0], [1.0, 0.0]),
        );
        // Outer wall
        let no0 = [c0, s0, 0.0];
        let no1 = [c1, s1, 0.0];
        part.add_quad(
            Vertex3D::new([ox0, oy0, z0], no0, [0.0, 0.0]),
            Vertex3D::new([ox1, oy1, z0], no1, [1.0, 0.0]),
            Vertex3D::new([ox1, oy1, z1], no1, [1.0, 1.0]),
            Vertex3D::new([ox0, oy0, z1], no0, [0.0, 1.0]),
        );
        // Inner wall
        if r_inner > 0.5 {
            let ni0 = [-c0, -s0, 0.0];
            let ni1 = [-c1, -s1, 0.0];
            part.add_quad(
                Vertex3D::new([ix0, iy0, z1], ni0, [0.0, 1.0]),
                Vertex3D::new([ix1, iy1, z1], ni1, [1.0, 1.0]),
                Vertex3D::new([ix1, iy1, z0], ni1, [1.0, 0.0]),
                Vertex3D::new([ix0, iy0, z0], ni0, [0.0, 0.0]),
            );
        }
    }
}

fn build_internal_cavity(
    mesh: &mut Mesh3D,
    shell_style: ShellStyle,
    translucent: bool,
    mat_cavity: Material3D,
    mat_win_back: Material3D,
) {
    let mut cavity = MeshPart::new("inner_cavity", mat_cavity, DynamicTransform::Static, false);
    let spool_holes = vec![
        circle_ring(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1.5, 24, false),
        circle_ring(SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1.5, 24, false),
    ];

    if !translucent {
        // Dark interior wall behind the viewing window, with BOTH spool drive holes cleanly cut out!
        let cav_outer = vec![
            [-310.0, -120.0],
            [310.0, -120.0],
            [310.0, 150.0],
            [-310.0, 150.0],
        ];
        add_extruded_plate_face(&mut cavity, &cav_outer, &spool_holes, 10.0, 1.0);
        add_extruded_plate_face(&mut cavity, &cav_outer, &spool_holes, -10.0, -1.0);
    } else {
        // Subtle slim internal chassis rail visible inside translucent polycarbonate shells
        add_box(&mut cavity, -330.0, 330.0, -215.0, -185.0, -24.0, 24.0);
    }
    mesh.add_part(cavity);

    if !translucent {
        let mut back = MeshPart::new("window_backing", mat_win_back, DynamicTransform::Static, false);
        match shell_style {
            ShellStyle::WideWindow => {
                let outer = rounded_rect_ring(0.0, WIDE_WIN_CY, WIDE_WIN_HALF_W - 4.0, WIDE_WIN_HALF_H - 4.0, 24.0, 6);
                add_extruded_plate_face(&mut back, &outer, &spool_holes, 14.0, 1.0);
                add_extruded_plate_face(&mut back, &outer, &spool_holes, -14.0, -1.0);
            }
            ShellStyle::OvalWindow => {
                let outer = ellipse_ring(0.0, SPOOL_Y, 270.0, 76.0, 36, true);
                add_extruded_plate_face(&mut back, &outer, &spool_holes, 14.0, 1.0);
                add_extruded_plate_face(&mut back, &outer, &spool_holes, -14.0, -1.0);
            }
            ShellStyle::Standard => {
                // Standard narrow center window lies strictly between the two spools
                let cy = (WIN_Y_TOP + WIN_Y_BOT) * 0.5;
                let hh = (WIN_Y_TOP - WIN_Y_BOT) * 0.5 + 2.0;
                add_box(&mut back, -(WIN_HALF_W + 2.0), WIN_HALF_W + 2.0, cy - hh, cy + hh, -14.0, 14.0);
            }
            ShellStyle::CrystalClear | ShellStyle::SmokedClear => {
                // Crystal/Smoked shells set to 0% translucency have no center viewing window; no backing needed
            }
        }
        mesh.add_part(back);
    }
}

fn build_guide_rollers(mesh: &mut Mesh3D, mat_roller: Material3D, mat_rib: Material3D) {
    for (name, x, transform) in [
        ("roller_left", -ROLLER_X, DynamicTransform::LeftRoller),
        ("roller_right", ROLLER_X, DynamicTransform::RightRoller),
    ] {
        let mut body = MeshPart::new(name, mat_roller.clone(), transform, false);
        add_hollow_cylinder(&mut body, x, ROLLER_Y, 6.0, ROLLER_BARREL_R, -24.0, 24.0, 20);
        add_hollow_cylinder(&mut body, x, ROLLER_Y, 6.0, ROLLER_FLANGE_R, 20.0, 25.5, 20);
        add_hollow_cylinder(&mut body, x, ROLLER_Y, 6.0, ROLLER_FLANGE_R, -25.5, -20.0, 20);
        mesh.add_part(body);

        let mut ribs = MeshPart::new(format!("{name}_ribs"), mat_rib.clone(), transform, false);
        for k in 0..4 {
            let a = (k as f32 / 4.0) * TAU;
            let dx = a.cos() * 14.0;
            let dy = a.sin() * 14.0;
            add_box(&mut ribs, x + dx - 2.2, x + dx + 2.2, ROLLER_Y + dy - 2.2, ROLLER_Y + dy + 2.2, -26.0, 26.0);
        }
        mesh.add_part(ribs);
    }
}

fn build_pressure_pad(mesh: &mut Mesh3D, mat_copper: Material3D) {
    let mut pad = MeshPart::new("pressure_pad", mat_copper, DynamicTransform::Static, false);
    add_box(&mut pad, -32.0, 32.0, -236.0, -222.0, -18.0, 18.0);
    add_box(&mut pad, -14.0, 14.0, -228.0, -214.0, -12.0, 12.0);
    mesh.add_part(pad);
}

#[allow(clippy::too_many_arguments)]
fn build_spool(
    mesh: &mut Mesh3D,
    name: &str,
    cx: f32,
    cy: f32,
    transform: DynamicTransform,
    mat_spool: Material3D,
    mat_rib: Material3D,
    mat_marker: Material3D,
) {
    let mut hub = MeshPart::new(name, mat_spool, transform, false);
    // Main white toothed reel ring
    add_hollow_cylinder(&mut hub, cx, cy, SPOOL_HOLE_R, TAPE_MIN_R - 2.0, -24.0, 24.0, 32);
    // 6 inner drive teeth
    for t in 0..6 {
        let a = (t as f32 / 6.0) * TAU;
        let r0 = SPOOL_HOLE_R - 11.5;
        let r1 = SPOOL_HOLE_R + 3.0;
        let hw = 5.2;
        let (ca, sa) = (a.cos(), a.sin());
        let (px, py) = (-sa * hw, ca * hw);
        let p0 = [cx + r0 * ca - px, cy + r0 * sa - py];
        let p1 = [cx + r0 * ca + px, cy + r0 * sa + py];
        let p2 = [cx + r1 * ca + px, cy + r1 * sa + py];
        let p3 = [cx + r1 * ca - px, cy + r1 * sa - py];
        for (z, nz) in [(24.5, 1.0), (-24.5, -1.0)] {
            let v0 = Vertex3D::new([p0[0], p0[1], z], [0.0, 0.0, nz], [0.0, 0.0]);
            let v1 = Vertex3D::new([p1[0], p1[1], z], [0.0, 0.0, nz], [1.0, 0.0]);
            let v2 = Vertex3D::new([p2[0], p2[1], z], [0.0, 0.0, nz], [1.0, 1.0]);
            let v3 = Vertex3D::new([p3[0], p3[1], z], [0.0, 0.0, nz], [0.0, 1.0]);
            if nz > 0.0 {
                hub.add_quad(v0, v1, v2, v3);
            } else {
                hub.add_quad(v0, v3, v2, v1);
            }
        }
        add_ring_strip(&mut hub, &[p0, p1, p2, p3], -24.5, &[p0, p1, p2, p3], 24.5, false);
    }
    mesh.add_part(hub);

    // Spokes / ribs for visible rotation
    let mut ribs = MeshPart::new(format!("{name}_ribs"), mat_rib, transform, false);
    for t in 0..6 {
        let a = (t as f32 / 6.0) * TAU + PI / 6.0;
        let r0 = SPOOL_HOLE_R + 5.0;
        let r1 = TAPE_MIN_R - 7.0;
        let hw = 4.0;
        let (ca, sa) = (a.cos(), a.sin());
        let (px, py) = (-sa * hw, ca * hw);
        let p0 = [cx + r0 * ca - px, cy + r0 * sa - py];
        let p1 = [cx + r0 * ca + px, cy + r0 * sa + py];
        let p2 = [cx + r1 * ca + px, cy + r1 * sa + py];
        let p3 = [cx + r1 * ca - px, cy + r1 * sa - py];
        for (z, nz) in [(25.0, 1.0), (-25.0, -1.0)] {
            let v0 = Vertex3D::new([p0[0], p0[1], z], [0.0, 0.0, nz], [0.0, 0.0]);
            let v1 = Vertex3D::new([p1[0], p1[1], z], [0.0, 0.0, nz], [1.0, 0.0]);
            let v2 = Vertex3D::new([p2[0], p2[1], z], [0.0, 0.0, nz], [1.0, 1.0]);
            let v3 = Vertex3D::new([p3[0], p3[1], z], [0.0, 0.0, nz], [0.0, 1.0]);
            if nz > 0.0 {
                ribs.add_quad(v0, v1, v2, v3);
            } else {
                ribs.add_quad(v0, v3, v2, v1);
            }
        }
    }
    mesh.add_part(ribs);

    // Iconic red rotation reference notch
    let mut marker = MeshPart::new(format!("{name}_marker"), mat_marker, transform, false);
    add_box(
        &mut marker,
        cx + SPOOL_HOLE_R + 8.0,
        cx + TAPE_MIN_R - 8.0,
        cy - 6.0,
        cy + 6.0,
        -25.5,
        25.5,
    );
    mesh.add_part(marker);
}

fn build_tape_pack_cylinder(part: &mut MeshPart, cx: f32, cy: f32, r_inner: f32, r_outer: f32) {
    let inner = (r_inner - 2.0).max(SPOOL_HOLE_R + 4.0);
    if r_outer <= inner + 0.2 {
        return;
    }
    add_hollow_cylinder(part, cx, cy, inner, r_outer, -15.5, 15.5, 44);
}

fn build_running_tape_ribbon(part: &mut MeshPart, left_r: f32, right_r: f32) {
    let z_half = 13.5f32;
    let thick = 3.5f32;
    let rr = ROLLER_BARREL_R + 0.6;

    // 1. Exact outer-left external tangent: left tape pack (-SPOOL_X, SPOOL_Y, left_r) -> left guide roller (-ROLLER_X, ROLLER_Y, rr)
    let dx_l = (-ROLLER_X - (-SPOOL_X)) as f64;
    let dy_l = (ROLLER_Y - SPOOL_Y) as f64;
    let dist_l = dx_l.hypot(dy_l).max(1e-4);
    let theta_l = dy_l.atan2(dx_l);
    let alpha_l = (((left_r - rr) as f64) / dist_l).clamp(-1.0, 1.0).acos();
    let norm_angle_l = theta_l - alpha_l;

    // 2. Exact outer-right external tangent: right tape pack (+SPOOL_X, SPOOL_Y, right_r) -> right guide roller (+ROLLER_X, ROLLER_Y, rr)
    let dx_r = (ROLLER_X - SPOOL_X) as f64;
    let dy_r = (ROLLER_Y - SPOOL_Y) as f64;
    let dist_r = dx_r.hypot(dy_r).max(1e-4);
    let theta_r = dy_r.atan2(dx_r);
    let alpha_r = (((right_r - rr) as f64) / dist_r).clamp(-1.0, 1.0).acos();
    let norm_angle_r = theta_r + alpha_r;

    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(32);

    // Exact tangent departure point on left tape pack
    pts.push([
        -SPOOL_X + left_r * norm_angle_l.cos() as f32,
        SPOOL_Y + left_r * norm_angle_l.sin() as f32,
    ]);

    // Wrap smoothly around the outer-bottom of the left guide roller: norm_angle_l -> -PI/2
    let start_l = norm_angle_l;
    let mut end_l = -std::f64::consts::FRAC_PI_2;
    while end_l <= start_l {
        end_l += std::f64::consts::TAU;
    }
    let arc_steps = 10usize;
    for i in 0..=arc_steps {
        let a = start_l + (end_l - start_l) * (i as f64 / arc_steps as f64);
        pts.push([
            -ROLLER_X + rr * a.cos() as f32,
            ROLLER_Y + rr * a.sin() as f32,
        ]);
    }

    // Bottom horizontal run tangent to both guide rollers -> wrap around right roller: -PI/2 -> norm_angle_r
    let start_r = -std::f64::consts::FRAC_PI_2;
    let mut end_r = norm_angle_r;
    while end_r <= start_r {
        end_r += std::f64::consts::TAU;
    }
    for i in 0..=arc_steps {
        let a = start_r + (end_r - start_r) * (i as f64 / arc_steps as f64);
        pts.push([
            ROLLER_X + rr * a.cos() as f32,
            ROLLER_Y + rr * a.sin() as f32,
        ]);
    }

    // Exact tangent arrival point on right tape pack
    pts.push([
        SPOOL_X + right_r * norm_angle_r.cos() as f32,
        SPOOL_Y + right_r * norm_angle_r.sin() as f32,
    ]);

    // Extrude continuous polyline into a solid 3D ribbon strip
    let n = pts.len();
    let mut inner_side = vec![[0.0f32; 2]; n];
    let mut outer_side = vec![[0.0f32; 2]; n];

    for i in 0..n {
        let prev = pts[i.saturating_sub(1)];
        let curr = pts[i];
        let next = pts[(i + 1).min(n - 1)];
        let tx = next[0] - prev[0];
        let ty = next[1] - prev[1];
        let t_len = (tx * tx + ty * ty).sqrt();
        let (tx, ty) = if t_len < 1e-5 {
            (1.0, 0.0)
        } else {
            (tx / t_len, ty / t_len)
        };
        // Outward normal to the right of travel direction (downward along bottom run, outward along flanks)
        let nx = ty;
        let ny = -tx;
        inner_side[i] = [curr[0] - nx * (thick * 0.35), curr[1] - ny * (thick * 0.35)];
        outer_side[i] = [curr[0] + nx * (thick * 0.65), curr[1] + ny * (thick * 0.65)];
    }

    for i in 0..(n - 1) {
        let [ix0, iy0] = inner_side[i];
        let [ix1, iy1] = inner_side[i + 1];
        let [ox0, oy0] = outer_side[i];
        let [ox1, oy1] = outer_side[i + 1];

        // Front edge (+Z)
        part.add_quad(
            Vertex3D::new([ix0, iy0, z_half], [0.0, 0.0, 1.0], [0.0, 0.0]),
            Vertex3D::new([ox0, oy0, z_half], [0.0, 0.0, 1.0], [1.0, 0.0]),
            Vertex3D::new([ox1, oy1, z_half], [0.0, 0.0, 1.0], [1.0, 1.0]),
            Vertex3D::new([ix1, iy1, z_half], [0.0, 0.0, 1.0], [0.0, 1.0]),
        );
        // Back edge (-Z)
        part.add_quad(
            Vertex3D::new([ix0, iy0, -z_half], [0.0, 0.0, -1.0], [0.0, 0.0]),
            Vertex3D::new([ix1, iy1, -z_half], [0.0, 0.0, -1.0], [0.0, 1.0]),
            Vertex3D::new([ox1, oy1, -z_half], [0.0, 0.0, -1.0], [1.0, 1.0]),
            Vertex3D::new([ox0, oy0, -z_half], [0.0, 0.0, -1.0], [1.0, 0.0]),
        );
        // Outer broad face of magnetic tape
        let out_n = Vec3::new(oy1 - oy0, -(ox1 - ox0), 0.0).normalize_or_zero().to_array();
        part.add_quad(
            Vertex3D::new([ox0, oy0, z_half], out_n, [0.0, 0.0]),
            Vertex3D::new([ox0, oy0, -z_half], out_n, [0.0, 1.0]),
            Vertex3D::new([ox1, oy1, -z_half], out_n, [1.0, 1.0]),
            Vertex3D::new([ox1, oy1, z_half], out_n, [1.0, 0.0]),
        );
        // Inner broad face of magnetic tape
        let in_n = [-out_n[0], -out_n[1], 0.0];
        part.add_quad(
            Vertex3D::new([ix0, iy0, -z_half], in_n, [0.0, 1.0]),
            Vertex3D::new([ix0, iy0, z_half], in_n, [0.0, 0.0]),
            Vertex3D::new([ix1, iy1, z_half], in_n, [1.0, 0.0]),
            Vertex3D::new([ix1, iy1, -z_half], in_n, [1.0, 1.0]),
        );
    }
}

fn build_labels(
    mesh: &mut Mesh3D,
    label_shape: LabelShape,
    shell_style: ShellStyle,
    mat_a: Material3D,
    mat_b: Material3D,
) {
    let z = Z_LABEL;
    let (y_bot, y_top) = match label_shape {
        LabelShape::Full => (LABEL_Y_BOT, LABEL_Y_TOP),
        LabelShape::MinimalOval => (LABEL_Y_TOP - 82.0, LABEL_Y_TOP),
        LabelShape::CenterBand => (LABEL_Y_BOT + 18.0, LABEL_Y_TOP - 12.0),
        LabelShape::TopStrip => (LABEL_Y_TOP - 96.0, LABEL_Y_TOP),
    };

    let outer = rounded_rect_ring(
        0.0,
        (y_top + y_bot) * 0.5,
        LABEL_HALF_W,
        (y_top - y_bot) * 0.5,
        14.0,
        5,
    );
    let mut holes: Vec<Vec<[f32; 2]>> = Vec::new();
    match label_shape {
        LabelShape::Full => {
            if shell_style == ShellStyle::WideWindow {
                holes.push(rounded_rect_ring(0.0, WIDE_WIN_CY, WIDE_WIN_HALF_W, WIDE_WIN_HALF_H, 28.0, 6));
            } else {
                holes.push(rounded_rect_ring(
                    0.0,
                    (WIN_Y_TOP + WIN_Y_BOT) * 0.5,
                    WIN_HALF_W,
                    (WIN_Y_TOP - WIN_Y_BOT) * 0.5,
                    12.0,
                    4,
                ));
                holes.push(circle_ring(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 3.0, 24, false));
                holes.push(circle_ring(SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 3.0, 24, false));
            }
        }
        LabelShape::CenterBand => {
            holes.push(rounded_rect_ring(0.0, SPOOL_Y, 246.0, 68.0, 42.0, 6));
        }
        LabelShape::MinimalOval | LabelShape::TopStrip => {}
    }

    // Helper to build one side's textured sticker with exact UV mapping onto (LABEL_HALF_W, y_bot..y_top)
    let make_side = |name: &str, mat: Material3D, z_pos: f32, nz: f32, flip_u: bool| -> MeshPart {
        let mut p = MeshPart::new(name, mat, DynamicTransform::Static, false);
        add_extruded_plate_face(&mut p, &outer, &holes, z_pos, nz);
        for v in &mut p.vertices {
            let mut u = (v.pos[0] + LABEL_HALF_W) / (2.0 * LABEL_HALF_W);
            if flip_u {
                u = 1.0 - u;
            }
            let vv = (y_top - v.pos[1]) / (y_top - y_bot);
            v.uv = [u.clamp(0.0, 1.0), vv.clamp(0.0, 1.0)];
        }
        p
    };

    mesh.add_part(make_side("label_side_a", mat_a, z, 1.0, false));
    mesh.add_part(make_side("label_side_b", mat_b, -z, -1.0, true));
}

fn build_screws(mesh: &mut Mesh3D, mat_screw: Material3D, mat_slot: Material3D) {
    let mut heads = MeshPart::new("screws", mat_screw, DynamicTransform::Static, false);
    let mut slots = MeshPart::new("screw_slots", mat_slot, DynamicTransform::Static, false);

    for [sx, sy] in SCREW_CENTERS {
        for sign in [1.0f32, -1.0f32] {
            let z_base = sign * (Z_SHELL - 1.5);
            let z_top = sign * (Z_SHELL + 1.2);
            let (z0, z1) = if sign > 0.0 {
                (z_base, z_top)
            } else {
                (z_top, z_base)
            };
            add_hollow_cylinder(&mut heads, sx, sy, 0.0, 11.0, z0, z1, 14);

            // Cross slot on head
            let z_slot0 = sign * (Z_SHELL + 0.6);
            let z_slot1 = sign * (Z_SHELL + 1.5);
            let (sz0, sz1) = if sign > 0.0 {
                (z_slot0, z_slot1)
            } else {
                (z_slot1, z_slot0)
            };
            add_box(&mut slots, sx - 6.5, sx + 6.5, sy - 1.4, sy + 1.4, sz0, sz1);
            add_box(&mut slots, sx - 1.4, sx + 1.4, sy - 6.5, sy + 6.5, sz0, sz1);
        }
    }
    mesh.add_part(heads);
    mesh.add_part(slots);
}

fn build_main_shell(
    mesh: &mut Mesh3D,
    shell_style: ShellStyle,
    mat_shell: Material3D,
    translucent: bool,
) {
    let mut shell = MeshPart::new("main_shell", mat_shell, DynamicTransform::Static, translucent);

    let outer = rounded_rect_ring(0.0, 0.0, SHELL_HALF_W, SHELL_HALF_H, SHELL_CORNER_R, 6);
    let inner_bevel = rounded_rect_ring(0.0, 0.0, SHELL_HALF_W - 5.5, SHELL_HALF_H - 5.5, SHELL_CORNER_R - 4.0, 6);

    let mut holes: Vec<Vec<[f32; 2]>> = Vec::new();
    match shell_style {
        ShellStyle::Standard => {
            holes.push(rounded_rect_ring(
                0.0,
                (WIN_Y_TOP + WIN_Y_BOT) * 0.5,
                WIN_HALF_W,
                (WIN_Y_TOP - WIN_Y_BOT) * 0.5,
                12.0,
                4,
            ));
            holes.push(circle_ring(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 2.0, 24, false));
            holes.push(circle_ring(SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 2.0, 24, false));
        }
        ShellStyle::WideWindow => {
            holes.push(rounded_rect_ring(
                0.0,
                WIDE_WIN_CY,
                WIDE_WIN_HALF_W,
                WIDE_WIN_HALF_H,
                28.0,
                6,
            ));
        }
        ShellStyle::OvalWindow => {
            holes.push(ellipse_ring(0.0, SPOOL_Y, 275.0, 82.0, 36, false));
        }
        ShellStyle::CrystalClear | ShellStyle::SmokedClear => {
            holes.push(circle_ring(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1.5, 24, false));
            holes.push(circle_ring(SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1.5, 24, false));
        }
    }

    // Front (+Z) & Back (-Z) flat plates
    add_extruded_plate_face(&mut shell, &inner_bevel, &holes, Z_SHELL, 1.0);
    add_extruded_plate_face(&mut shell, &inner_bevel, &holes, -Z_SHELL, -1.0);

    // Outer perimeter bevels + side walls
    add_ring_strip(&mut shell, &outer, Z_SHELL_BEVEL, &inner_bevel, Z_SHELL, false);
    add_ring_strip(&mut shell, &outer, -Z_SHELL_BEVEL, &outer, Z_SHELL_BEVEL, false);
    add_ring_strip(&mut shell, &inner_bevel, -Z_SHELL, &outer, -Z_SHELL_BEVEL, false);

    // Cutout inner walls (so spool holes & window openings have solid thickness!)
    for hole in &holes {
        add_ring_strip(&mut shell, hole, -Z_SHELL, hole, Z_SHELL, true);
    }

    mesh.add_part(shell);
}

fn build_lateral_grips(mesh: &mut Mesh3D, mat_shell: Material3D, translucent: bool) {
    let mut grips = MeshPart::new("lateral_grips", mat_shell, DynamicTransform::Static, translucent);
    for side in [-1.0f32, 1.0f32] {
        let x0 = if side < 0.0 { -SHELL_HALF_W - 3.5 } else { SHELL_HALF_W };
        let x1 = if side < 0.0 { -SHELL_HALF_W } else { SHELL_HALF_W + 3.5 };
        for i in 0..7 {
            let y = -135.0 + i as f32 * 14.0;
            add_box(&mut grips, x0, x1, y, y + 6.0, -Z_SHELL_BEVEL + 3.0, Z_SHELL_BEVEL - 3.0);
        }
    }
    mesh.add_part(grips);
}

fn build_trapezoid(mesh: &mut Mesh3D, mat_trap: Material3D, translucent: bool) {
    let mut trap = MeshPart::new("trapezoid", mat_trap, DynamicTransform::Static, translucent);
    // Raised lower head-access trapezoid on both front & back
    let outer: Vec<[f32; 2]> = vec![
        [-255.0, -SHELL_HALF_H],
        [255.0, -SHELL_HALF_H],
        [226.0, -SHELL_HALF_H + 92.0],
        [-226.0, -SHELL_HALF_H + 92.0],
    ];
    let inner: Vec<[f32; 2]> = vec![
        [-248.0, -SHELL_HALF_H + 4.0],
        [248.0, -SHELL_HALF_H + 4.0],
        [220.0, -SHELL_HALF_H + 87.0],
        [-220.0, -SHELL_HALF_H + 87.0],
    ];
    // Iconic capstan & locator holes
    let holes = vec![
        circle_ring(-150.0, -SHELL_HALF_H + 42.0, 17.0, 16, false),
        circle_ring(150.0, -SHELL_HALF_H + 42.0, 17.0, 16, false),
        circle_ring(-82.0, -SHELL_HALF_H + 54.0, 12.0, 14, false),
        circle_ring(82.0, -SHELL_HALF_H + 54.0, 12.0, 14, false),
    ];

    // Front raised trapezoid
    add_extruded_plate_face(&mut trap, &inner, &holes, Z_TRAP, 1.0);
    add_ring_strip(&mut trap, &outer, Z_SHELL, &inner, Z_TRAP, false);
    // Back raised trapezoid
    add_extruded_plate_face(&mut trap, &inner, &holes, -Z_TRAP, -1.0);
    add_ring_strip(&mut trap, &inner, -Z_TRAP, &outer, -Z_SHELL, false);

    // Capstan hole inner walls
    for hole in &holes {
        add_ring_strip(&mut trap, hole, -Z_TRAP, hole, Z_TRAP, true);
    }

    mesh.add_part(trap);
}

fn build_window_glass(mesh: &mut Mesh3D, shell_style: ShellStyle, mat_glass: Material3D) {
    if matches!(shell_style, ShellStyle::CrystalClear | ShellStyle::SmokedClear) {
        return;
    }
    let mut glass = MeshPart::new("window_glass", mat_glass, DynamicTransform::Static, false);
    let spool_holes = vec![
        circle_ring(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1.5, 24, false),
        circle_ring(SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1.5, 24, false),
    ];
    let (ring, holes, hw, cy, hh) = match shell_style {
        ShellStyle::WideWindow => (
            rounded_rect_ring(0.0, WIDE_WIN_CY, WIDE_WIN_HALF_W, WIDE_WIN_HALF_H, 28.0, 6),
            spool_holes,
            WIDE_WIN_HALF_W,
            WIDE_WIN_CY,
            WIDE_WIN_HALF_H,
        ),
        ShellStyle::OvalWindow => (
            ellipse_ring(0.0, SPOOL_Y, 275.0, 82.0, 36, true),
            spool_holes,
            275.0,
            SPOOL_Y,
            82.0,
        ),
        _ => {
            let cy = (WIN_Y_TOP + WIN_Y_BOT) * 0.5;
            let hh = (WIN_Y_TOP - WIN_Y_BOT) * 0.5;
            (
                rounded_rect_ring(0.0, cy, WIN_HALF_W, hh, 12.0, 4),
                Vec::new(),
                WIN_HALF_W,
                cy,
                hh,
            )
        }
    };

    for (z, nz) in [(Z_WINDOW_GLASS, 1.0), (-Z_WINDOW_GLASS, -1.0)] {
        let start_v = glass.vertices.len();
        add_extruded_plate_face(&mut glass, &ring, &holes, z, nz);
        for v in &mut glass.vertices[start_v..] {
            v.uv = [
                ((v.pos[0] + hw) / (2.0 * hw)).clamp(0.0, 1.0),
                (((cy + hh) - v.pos[1]) / (2.0 * hh)).clamp(0.0, 1.0),
            ];
        }
    }
    mesh.add_part(glass);
}
