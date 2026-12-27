use super::cassette_mesh::{CassetteMesh, EXPORT_SCALE_MM};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

/// Exports a `CassetteMesh` verbatim to Wavefront `.obj` + `.mtl` scaled to physical millimeters.
pub fn export_obj_mtl(
    cassette: &CassetteMesh,
    obj_path: &Path,
    label_a_filename: Option<&str>,
    label_b_filename: Option<&str>,
) -> std::io::Result<()> {
    let mtl_path = obj_path.with_extension("mtl");
    let mtl_name = mtl_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("cassette.mtl");

    // 1. Write MTL
    {
        let mut w = BufWriter::new(File::create(&mtl_path)?);
        writeln!(w, "# Cassette Retro Player (Rust) - Wavefront MTL")?;
        let mut written = HashSet::new();
        for part in &cassette.mesh.parts {
            let m = &part.material;
            if !written.insert(m.name.clone()) {
                continue;
            }
            writeln!(w)?;
            writeln!(w, "newmtl {}", m.name)?;
            writeln!(
                w,
                "Ka {:.4} {:.4} {:.4}",
                m.color[0] * 0.2,
                m.color[1] * 0.2,
                m.color[2] * 0.2
            )?;
            writeln!(w, "Kd {:.4} {:.4} {:.4}", m.color[0], m.color[1], m.color[2])?;
            writeln!(w, "Ks {:.4} {:.4} {:.4}", m.ks, m.ks, m.ks)?;
            writeln!(w, "Ns {:.2}", m.shininess)?;
            writeln!(w, "d {:.4}", m.color[3])?;
            writeln!(w, "illum 2")?;
            match m.texture {
                super::TextureSlot::LabelA => {
                    if let Some(f) = label_a_filename {
                        writeln!(w, "map_Kd {f}")?;
                    }
                }
                super::TextureSlot::LabelB => {
                    if let Some(f) = label_b_filename {
                        writeln!(w, "map_Kd {f}")?;
                    }
                }
                _ => {}
            }
        }
    }

    // 2. Write OBJ
    {
        let mut w = BufWriter::new(File::create(obj_path)?);
        writeln!(w, "# Cassette Retro Player (Rust) - Compact Cassette 3D Mesh (units: mm)")?;
        writeln!(w, "mtllib {mtl_name}")?;

        let mut v_offset = 1u32;
        for part in &cassette.mesh.parts {
            if part.indices.is_empty() {
                continue;
            }
            writeln!(w)?;
            writeln!(w, "o {}", part.name)?;
            writeln!(w, "usemtl {}", part.material.name)?;
            for v in &part.vertices {
                writeln!(
                    w,
                    "v {:.4} {:.4} {:.4}",
                    v.pos[0] * EXPORT_SCALE_MM,
                    v.pos[1] * EXPORT_SCALE_MM,
                    v.pos[2] * EXPORT_SCALE_MM
                )?;
            }
            for v in &part.vertices {
                writeln!(w, "vt {:.5} {:.5}", v.uv[0], 1.0 - v.uv[1])?;
            }
            for v in &part.vertices {
                writeln!(w, "vn {:.5} {:.5} {:.5}", v.normal[0], v.normal[1], v.normal[2])?;
            }
            for tri in part.indices.chunks_exact(3) {
                let a = v_offset + tri[0];
                let b = v_offset + tri[1];
                let c = v_offset + tri[2];
                writeln!(w, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}")?;
            }
            v_offset += part.vertices.len() as u32;
        }
    }

    Ok(())
}
