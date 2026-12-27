package iamd.cassetteplayer.render3d;

import java.io.BufferedOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;

import javax.imageio.ImageIO;

/**
 * Exports the exact {@link Mesh3D} rendered on screen to standard Wavefront OBJ + MTL + PNG textures,
 * scaled to physical Compact Cassette millimeters (100.4 mm x 63.0 mm x 11.7 mm), ready to inspect
 * in Blender, Windows 3D Viewer, MeshLab, or any standard 3D application.
 */
public final class ObjExporter3D
{
    private ObjExporter3D() {}

    public static void export(Mesh3D mesh, File objFile, float spoolAngleRad) throws IOException
    {
        export(mesh, objFile, spoolAngleRad, CassetteMesh3D.EXPORT_SCALE_MM);
    }

    public static void export(Mesh3D mesh, File objFile, float spoolAngleRad, float scale) throws IOException
    {
        File parent = objFile.getAbsoluteFile().getParentFile();
        if (parent != null && !parent.exists())
            parent.mkdirs();

        String objName = objFile.getName();
        String baseName = objName.toLowerCase(Locale.ROOT).endsWith(".obj")
                ? objName.substring(0, objName.length() - 4)
                : objName;
        File mtlFile = new File(parent, baseName + ".mtl");

        // Collect unique materials in stable order and export their PNG textures
        Map<String, Material3D> materials = new LinkedHashMap<>();
        for (Mesh3D.Part part : mesh.parts)
        {
            if (part.indexCount == 0)
                continue;
            materials.putIfAbsent(part.material.name, part.material);
        }

        // 1. Write MTL + associated label/window PNG textures
        try (PrintWriter mtl = new PrintWriter(new BufferedOutputStream(new FileOutputStream(mtlFile)), false, StandardCharsets.UTF_8))
        {
            mtl.println("# CassetteRetroPlayer 3D Material Library");
            mtl.println("# Exported directly from the live 3D rendering mesh");
            mtl.println();

            for (Material3D mat : materials.values())
            {
                mtl.printf(Locale.ROOT, "newmtl %s%n", mat.name);
                mtl.printf(Locale.ROOT, "Ka %.4f %.4f %.4f%n", mat.r * 0.20f, mat.g * 0.20f, mat.b * 0.20f);
                if (mat.texture != null)
                {
                    // Diffuse color white when textured so map_Kd renders at true colors
                    mtl.println("Kd 1.0000 1.0000 1.0000");
                }
                else
                {
                    mtl.printf(Locale.ROOT, "Kd %.4f %.4f %.4f%n", mat.r, mat.g, mat.b);
                }
                float ksR = mat.ks * (1f - mat.metallic + mat.metallic * mat.r);
                float ksG = mat.ks * (1f - mat.metallic + mat.metallic * mat.g);
                float ksB = mat.ks * (1f - mat.metallic + mat.metallic * mat.b);
                mtl.printf(Locale.ROOT, "Ks %.4f %.4f %.4f%n", ksR, ksG, ksB);
                mtl.printf(Locale.ROOT, "Ns %.2f%n", mat.shininess);
                mtl.printf(Locale.ROOT, "d %.4f%n", mat.alpha);
                mtl.println(mat.alpha < 0.99f ? "illum 4" : "illum 2");

                if (mat.texture != null && mat.textureSuffix != null)
                {
                    String texFileName = baseName + mat.textureSuffix;
                    File texFile = new File(parent, texFileName);
                    ImageIO.write(mat.texture, "png", texFile);
                    mtl.println("map_Kd " + texFileName);
                }
                mtl.println();
            }
        }

        // 2. Write OBJ with exact vertex positions, UVs, normals, and per-part objects/materials
        try (PrintWriter obj = new PrintWriter(new BufferedOutputStream(new FileOutputStream(objFile)), false, StandardCharsets.UTF_8))
        {
            obj.println("# CassetteRetroPlayer 3D Compact Cassette");
            obj.println("# Units: millimeters (right-handed, +X right, +Y up, +Z Side A front)");
            obj.println("mtllib " + mtlFile.getName());
            obj.println();

            int vOffset = 1;
            int vtOffset = 1;
            int vnOffset = 1;

            for (Mesh3D.Part part : mesh.parts)
            {
                if (part.indexCount == 0)
                    continue;

                obj.println("o " + part.name);
                obj.println("g " + part.name);
                obj.println("usemtl " + part.material.name);
                obj.println("s 1");

                Mat4 local = null;
                if (part.dynamicSpin && spoolAngleRad != 0f)
                {
                    float angle = spoolAngleRad * part.spinMultiplier;
                    local = Mat4.multiply(
                            Mat4.translation(part.pivotX, part.pivotY, 0f),
                            Mat4.multiply(Mat4.rotationZ(angle), Mat4.translation(-part.pivotX, -part.pivotY, 0f)));
                }

                float[] pos = part.pos;
                float[] norm = part.norm;
                float[] uv = part.uv;
                int vc = part.vertexCount;

                for (int i = 0; i < vc; i++)
                {
                    int p3 = i * 3;
                    float x = pos[p3], y = pos[p3 + 1], z = pos[p3 + 2];
                    if (local != null)
                    {
                        float[] m = local.m;
                        float tx = m[0] * x + m[4] * y + m[8]  * z + m[12];
                        float ty = m[1] * x + m[5] * y + m[9]  * z + m[13];
                        float tz = m[2] * x + m[6] * y + m[10] * z + m[14];
                        x = tx; y = ty; z = tz;
                    }
                    obj.printf(Locale.ROOT, "v %.5f %.5f %.5f%n", x * scale, y * scale, z * scale);
                }

                for (int i = 0; i < vc; i++)
                {
                    int p2 = i * 2;
                    obj.printf(Locale.ROOT, "vt %.5f %.5f%n", uv[p2], uv[p2 + 1]);
                }

                for (int i = 0; i < vc; i++)
                {
                    int p3 = i * 3;
                    float nx = norm[p3], ny = norm[p3 + 1], nz = norm[p3 + 2];
                    if (local != null)
                    {
                        float[] m = local.m;
                        float tnx = m[0] * nx + m[4] * ny + m[8]  * nz;
                        float tny = m[1] * nx + m[5] * ny + m[9]  * nz;
                        float tnz = m[2] * nx + m[6] * ny + m[10] * nz;
                        nx = tnx; ny = tny; nz = tnz;
                    }
                    obj.printf(Locale.ROOT, "vn %.5f %.5f %.5f%n", nx, ny, nz);
                }

                int[] idx = part.indices;
                for (int t = 0; t < part.indexCount; t += 3)
                {
                    int a = idx[t];
                    int b = idx[t + 1];
                    int c = idx[t + 2];
                    obj.printf(Locale.ROOT, "f %d/%d/%d %d/%d/%d %d/%d/%d%n",
                            vOffset + a, vtOffset + a, vnOffset + a,
                            vOffset + b, vtOffset + b, vnOffset + b,
                            vOffset + c, vtOffset + c, vnOffset + c);
                }

                vOffset += vc;
                vtOffset += vc;
                vnOffset += vc;
                obj.println();
            }
        }
    }
}
