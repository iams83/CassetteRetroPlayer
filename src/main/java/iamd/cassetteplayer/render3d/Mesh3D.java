package iamd.cassetteplayer.render3d;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/**
 * Single-source-of-truth indexed 3D triangle mesh with positions, vertex normals, UVs, and material sub-parts.
 * Rendered directly by {@link SoftwareRenderer3D} and exported verbatim by {@link ObjExporter3D}.
 */
public final class Mesh3D
{
    public static final class Part
    {
        public final String name;
        public final Material3D material;
        public final boolean transparent;
        public final boolean backInterior;
        public final boolean dynamicSpin;
        public final float pivotX, pivotY;
        public final float spinMultiplier;

        public float[] pos;
        public float[] norm;
        public float[] uv;
        public int[] indices;
        public int vertexCount;
        public int indexCount;

        public Part(String name, Material3D material, boolean transparent, boolean backInterior,
                    boolean dynamicSpin, float pivotX, float pivotY, float spinMultiplier)
        {
            this.name = name;
            this.material = material;
            this.transparent = transparent;
            this.backInterior = backInterior;
            this.dynamicSpin = dynamicSpin;
            this.pivotX = pivotX;
            this.pivotY = pivotY;
            this.spinMultiplier = spinMultiplier;
            this.pos = new float[256 * 3];
            this.norm = new float[256 * 3];
            this.uv = new float[256 * 2];
            this.indices = new int[512 * 3];
        }

        public void clear()
        {
            vertexCount = 0;
            indexCount = 0;
        }

        public int addVertex(float x, float y, float z, float nx, float ny, float nz, float u, float v)
        {
            int idx = vertexCount++;
            if (vertexCount * 3 > pos.length)
            {
                pos = Arrays.copyOf(pos, pos.length * 2);
                norm = Arrays.copyOf(norm, norm.length * 2);
                uv = Arrays.copyOf(uv, uv.length * 2);
            }
            float len = (float) Math.sqrt(nx * nx + ny * ny + nz * nz);
            if (len > 1e-7f)
            {
                nx /= len;
                ny /= len;
                nz /= len;
            }
            int p3 = idx * 3;
            pos[p3] = x;
            pos[p3 + 1] = y;
            pos[p3 + 2] = z;
            norm[p3] = nx;
            norm[p3 + 1] = ny;
            norm[p3 + 2] = nz;
            int p2 = idx * 2;
            uv[p2] = u;
            uv[p2 + 1] = v;
            return idx;
        }

        public void addTriangle(int a, int b, int c)
        {
            if (indexCount + 3 > indices.length)
                indices = Arrays.copyOf(indices, indices.length * 2);
            indices[indexCount++] = a;
            indices[indexCount++] = b;
            indices[indexCount++] = c;
        }

        /**
         * Adds a flat-shaded triangle whose normal is derived from its CCW winding order.
         */
        public void addFlatTriangle(
                float x0, float y0, float z0, float u0, float v0,
                float x1, float y1, float z1, float u1, float v1,
                float x2, float y2, float z2, float u2, float v2)
        {
            float e1x = x1 - x0, e1y = y1 - y0, e1z = z1 - z0;
            float e2x = x2 - x0, e2y = y2 - y0, e2z = z2 - z0;
            float nx = e1y * e2z - e1z * e2y;
            float ny = e1z * e2x - e1x * e2z;
            float nz = e1x * e2y - e1y * e2x;
            float len = (float) Math.sqrt(nx * nx + ny * ny + nz * nz);
            if (len < 1e-7f)
                return;
            nx /= len;
            ny /= len;
            nz /= len;
            int i0 = addVertex(x0, y0, z0, nx, ny, nz, u0, v0);
            int i1 = addVertex(x1, y1, z1, nx, ny, nz, u1, v1);
            int i2 = addVertex(x2, y2, z2, nx, ny, nz, u2, v2);
            addTriangle(i0, i1, i2);
        }

        /**
         * Adds a flat-shaded quad (v0, v1, v2, v3 in CCW order).
         */
        public void addFlatQuad(
                float x0, float y0, float z0,
                float x1, float y1, float z1,
                float x2, float y2, float z2,
                float x3, float y3, float z3)
        {
            float e1x = x1 - x0, e1y = y1 - y0, e1z = z1 - z0;
            float e2x = x2 - x0, e2y = y2 - y0, e2z = z2 - z0;
            float nx = e1y * e2z - e1z * e2y;
            float ny = e1z * e2x - e1x * e2z;
            float nz = e1x * e2y - e1y * e2x;
            float len = (float) Math.sqrt(nx * nx + ny * ny + nz * nz);
            if (len < 1e-7f)
                return;
            nx /= len;
            ny /= len;
            nz /= len;
            int i0 = addVertex(x0, y0, z0, nx, ny, nz, 0f, 0f);
            int i1 = addVertex(x1, y1, z1, nx, ny, nz, 1f, 0f);
            int i2 = addVertex(x2, y2, z2, nx, ny, nz, 1f, 1f);
            int i3 = addVertex(x3, y3, z3, nx, ny, nz, 0f, 1f);
            addTriangle(i0, i1, i2);
            addTriangle(i0, i2, i3);
        }

        /**
         * Adds a smooth-shaded quad from 4 vertices with explicit vertex normals.
         */
        public void addSmoothQuad(
                float x0, float y0, float z0, float nx0, float ny0, float nz0,
                float x1, float y1, float z1, float nx1, float ny1, float nz1,
                float x2, float y2, float z2, float nx2, float ny2, float nz2,
                float x3, float y3, float z3, float nx3, float ny3, float nz3)
        {
            int i0 = addVertex(x0, y0, z0, nx0, ny0, nz0, 0f, 0f);
            int i1 = addVertex(x1, y1, z1, nx1, ny1, nz1, 1f, 0f);
            int i2 = addVertex(x2, y2, z2, nx2, ny2, nz2, 1f, 1f);
            int i3 = addVertex(x3, y3, z3, nx3, ny3, nz3, 0f, 1f);
            addTriangle(i0, i1, i2);
            addTriangle(i0, i2, i3);
        }

        /**
         * Adds a quad between two vertices of ring A and two vertices of ring B,
         * computing outward normals automatically with smooth horizontal normals along the ring.
         */
        public void addQuadIndices(int a0, int a1, int b1, int b0)
        {
            addTriangle(a0, a1, b1);
            addTriangle(a0, b1, b0);
        }
    }

    public final List<Part> parts = new ArrayList<>();

    public Part addPart(String name, Material3D material, boolean transparent)
    {
        return addPart(name, material, transparent, false);
    }

    public Part addPart(String name, Material3D material, boolean transparent, boolean backInterior)
    {
        Part p = new Part(name, material, transparent, backInterior, false, 0f, 0f, 0f);
        parts.add(p);
        return p;
    }

    public Part addSpinningPart(String name, Material3D material, float pivotX, float pivotY)
    {
        return addSpinningPart(name, material, pivotX, pivotY, 1.0f);
    }

    public Part addSpinningPart(String name, Material3D material, float pivotX, float pivotY, float spinMultiplier)
    {
        Part p = new Part(name, material, false, false, true, pivotX, pivotY, spinMultiplier);
        parts.add(p);
        return p;
    }

    public int getTotalTriangles()
    {
        int total = 0;
        for (Part p : parts)
            total += p.indexCount / 3;
        return total;
    }
}
