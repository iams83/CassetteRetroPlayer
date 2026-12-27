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
    fn builds_all_12_designs_and_5_shell_styles_without_nans() {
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
    fn bakes_all_12_label_textures_and_exports_obj() {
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
