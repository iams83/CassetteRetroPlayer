//! Procedural 3D cassette geometry, 2D label baking, Wavefront OBJ export, and wgpu rendering.

pub mod gpu;
pub mod label;
pub mod mesh;

pub use gpu::{CassetteGpuRenderer, GpuCassetteAsset, RenderTarget};
pub use label::{LabelBaker, RgbaBitmap, bake_window_glass_texture};
pub use mesh::cassette_mesh::CassetteMesh;
pub use mesh::obj_export::export_obj_mtl;

#[cfg(test)]
mod tests {
    use super::*;
    use crp_core::model::{CassetteDesign, CassetteDesignModel, CassetteSide, Side};

    #[test]
    fn builds_all_designs_and_5_shell_styles_without_nans() {
        assert_eq!(CassetteDesign::ALL.len(), 22);
        for &d in CassetteDesign::ALL {
            let mut model = CassetteDesignModel::default();
            model.design = d;
            let mut cm = CassetteMesh::build(&model, 0.35);
            assert!(!cm.mesh.parts.is_empty());
            for p in &cm.mesh.parts {
                for v in &p.vertices {
                    assert!(v.pos.iter().all(|f| f.is_finite()));
                    assert!(v.normal.iter().all(|f| f.is_finite()));
                }
            }
            assert!(cm.update_tape_packs(0.85));
        }
    }

    #[test]
    fn through_holes_are_open_at_zero_and_high_translucency() {
        let hole_centers = [
            (-158.5f32, 20.5f32),  // Left spool drive hole
            (158.5f32, 20.5f32),   // Right spool drive hole
            (-183.5f32, -213.5f32), // Left capstan hole
            (183.5f32, -213.5f32),  // Right capstan hole
            (-104.5f32, -198.5f32), // Left locator hole
            (104.5f32, -198.5f32),  // Right locator hole
        ];

        let point_in_tri = |px: f32, py: f32, a: [f32; 3], b: [f32; 3], c: [f32; 3]| -> bool {
            let s1 = (b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0]);
            let s2 = (c[0] - b[0]) * (py - b[1]) - (c[1] - b[1]) * (px - b[0]);
            let s3 = (a[0] - c[0]) * (py - c[1]) - (a[1] - c[1]) * (px - c[0]);
            (s1 >= 0.0 && s2 >= 0.0 && s3 >= 0.0) || (s1 <= 0.0 && s2 <= 0.0 && s3 <= 0.0)
        };

        for &d in CassetteDesign::ALL {
            for t in [0.0f32, 0.7f32] {
                let mut model = CassetteDesignModel::default();
                model.design = d;
                model.case_translucency = Some(t);
                let cm = CassetteMesh::build(&model, 0.4);
                for part in &cm.mesh.parts {
                    for tri in part.indices.chunks_exact(3) {
                        let a = part.vertices[tri[0] as usize].pos;
                        let b = part.vertices[tri[1] as usize].pos;
                        let c = part.vertices[tri[2] as usize].pos;
                        // Skip vertical wall triangles (projected area ~0 in XY)
                        let area = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs();
                        if area < 1e-2 {
                            continue;
                        }
                        for &(hx, hy) in &hole_centers {
                            assert!(
                                !point_in_tri(hx, hy, a, b, c),
                                "Part '{}' on {:?} (t={}) blocks through-hole at ({}, {})!",
                                part.name,
                                d,
                                t,
                                hx,
                                hy
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn bakes_all_label_textures_and_exports_obj() {
        let mut baker = LabelBaker::new();
        let mut side = CassetteSide::new(Side::A);
        side.header_line = "Synthwave Mix 1986".to_string();
        side.body_text = "Nightcall - Tech Noir - Sunset".to_string();

        for &d in CassetteDesign::ALL {
            let mut model = CassetteDesignModel::default();
            model.design = d;
            let bmp = baker.bake_label(&model, &side, 90);
            assert_eq!(bmp.rgba.len(), (bmp.width * bmp.height * 4) as usize);
        }

        let dir = tempfile::tempdir().unwrap();
        let obj_path = dir.path().join("test_cassette.obj");
        let cm = CassetteMesh::build(&CassetteDesignModel::default(), 0.5);
        export_obj_mtl(&cm, &obj_path, Some("a.png"), Some("b.png")).unwrap();
        assert!(obj_path.is_file());
        assert!(obj_path.with_extension("mtl").is_file());
    }
}
