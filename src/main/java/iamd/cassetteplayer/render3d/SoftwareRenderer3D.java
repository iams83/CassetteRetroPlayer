package iamd.cassetteplayer.render3d;

import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.stream.IntStream;

/**
 * Pure Java 21 multithreaded perspective-correct Z-buffered 3D software renderer.
 * Supports 3-pass physical translucency for clear & smoked polycarbonate cassette shells:
 *  - Pass 0: Inner back-facing wall of translucent shells (behind internals, no opaque Z write)
 *  - Pass 1: Opaque geometry (spools, spinning guide rollers, running tape ribbon, labels, screws, opaque shells)
 *  - Pass 2: Front-facing translucent shells, beveled edges, and acrylic window glass (per-part Z-deduped)
 */
public final class SoftwareRenderer3D
{
    public static final float CAMERA_Z = 1850f;
    private static final float NEAR_CLIP = 120f;

    // Studio 3-point lighting (subtle, natural, physically consistent)
    private static final float L0_X = -520f, L0_Y = 640f, L0_Z = 1480f;
    private static final float L0_R = 0.80f, L0_G = 0.79f, L0_B = 0.77f;

    private static final float L1_X = 760f, L1_Y = -220f, L1_Z = 1200f;
    private static final float L1_R = 0.24f, L1_G = 0.26f, L1_B = 0.29f;

    private static final float L2_X = 160f, L2_Y = 760f, L2_Z = -480f;
    private static final float L2_R = 0.28f, L2_G = 0.29f, L2_B = 0.32f;

    private static final float AMB_SKY_R = 0.24f, AMB_SKY_G = 0.245f, AMB_SKY_B = 0.26f;
    private static final float AMB_GND_R = 0.14f, AMB_GND_G = 0.14f,  AMB_GND_B = 0.15f;

    public static final class RenderBuffer
    {
        public final int width, height;
        public final int[] pixels;
        public final float[] zbuf;
        public final float[] partZ; // per-part depth buffer so a translucent solid never double-blends itself

        public RenderBuffer(int width, int height)
        {
            this.width = Math.max(1, width);
            this.height = Math.max(1, height);
            this.pixels = new int[this.width * this.height];
            this.zbuf = new float[this.width * this.height];
            this.partZ = new float[this.width * this.height];
        }

        public void clear()
        {
            Arrays.fill(pixels, 0);
            Arrays.fill(zbuf, Float.POSITIVE_INFINITY);
        }

        public void copyRegionFrom(RenderBuffer src, int x0, int y0, int x1, int y1)
        {
            int cx0 = Math.max(0, x0), cy0 = Math.max(0, y0);
            int cx1 = Math.min(width, x1), cy1 = Math.min(height, y1);
            int len = cx1 - cx0;
            if (len <= 0)
                return;
            for (int y = cy0; y < cy1; y++)
            {
                int off = y * width + cx0;
                System.arraycopy(src.pixels, off, pixels, off, len);
                System.arraycopy(src.zbuf, off, zbuf, off, len);
            }
        }
    }

    public static BufferedImage renderToImage(
            Mesh3D mesh, int width, int height,
            float centerX, float centerY, float focal,
            float yawRad, float pitchRad, float spoolAngleRad,
            boolean supersample2x)
    {
        int w = Math.max(1, width);
        int h = Math.max(1, height);

        if (supersample2x)
        {
            RenderBuffer hi = new RenderBuffer(w * 2, h * 2);
            hi.clear();
            renderPass(mesh, hi, centerX * 2f, centerY * 2f, focal * 2f, yawRad, pitchRad, spoolAngleRad,
                    0, 0, w * 2, h * 2, true, true, true, true);
            return downsample2xToImage(hi, w, h);
        }

        BufferedImage out = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        int[] outPx = ((DataBufferInt) out.getRaster().getDataBuffer()).getData();
        RenderBuffer buf = new RenderBuffer(w, h);
        buf.clear();
        renderPass(mesh, buf, centerX, centerY, focal, yawRad, pitchRad, spoolAngleRad,
                0, 0, w, h, true, true, true, true);
        System.arraycopy(buf.pixels, 0, outPx, 0, outPx.length);
        return out;
    }

    /**
     * Renders translucent shell back-walls (Pass 0) + static opaque parts (Pass 1a) into {@code staticBuf}.
     */
    public static void renderStaticOpaque(
            Mesh3D mesh, RenderBuffer staticBuf,
            float centerX, float centerY, float focal,
            float yawRad, float pitchRad)
    {
        staticBuf.clear();
        renderPass(mesh, staticBuf, centerX, centerY, focal, yawRad, pitchRad, 0f,
                0, 0, staticBuf.width, staticBuf.height, true, true, false, false);
    }

    /**
     * Renders dynamic opaque parts (spools, spinning rollers, tape packs, running tape ribbon)
     * followed by front-facing translucent shells & acrylic window glass into {@code dstBuf}.
     */
    public static void renderDynamicAndGlass(
            Mesh3D mesh, RenderBuffer dstBuf,
            float centerX, float centerY, float focal,
            float yawRad, float pitchRad, float spoolAngleRad,
            int clipX0, int clipY0, int clipX1, int clipY1)
    {
        renderPass(mesh, dstBuf, centerX, centerY, focal, yawRad, pitchRad, spoolAngleRad,
                clipX0, clipY0, clipX1, clipY1, false, false, true, true);
    }

    public static BufferedImage downsample2xToImage(RenderBuffer hi, int outW, int outH)
    {
        BufferedImage out = new BufferedImage(outW, outH, BufferedImage.TYPE_INT_ARGB);
        int[] dst = ((DataBufferInt) out.getRaster().getDataBuffer()).getData();
        downsample2xRegion(hi, dst, outW, 0, 0, outW, outH);
        return out;
    }

    public static void downsample2xRegion(RenderBuffer hi, int[] dst, int dstW, int x0, int y0, int x1, int y1)
    {
        int hiW = hi.width;
        int[] src = hi.pixels;
        int cx0 = Math.max(0, x0);
        int cy0 = Math.max(0, y0);
        int cx1 = Math.min(dstW, x1);
        int cy1 = Math.min(dst.length / dstW, y1);

        for (int y = cy0; y < cy1; y++)
        {
            int sy0 = (y * 2) * hiW;
            int sy1 = sy0 + hiW;
            int dy = y * dstW;
            for (int x = cx0; x < cx1; x++)
            {
                int sx = x * 2;
                int p00 = src[sy0 + sx];
                int p10 = src[sy0 + sx + 1];
                int p01 = src[sy1 + sx];
                int p11 = src[sy1 + sx + 1];

                int a00 = (p00 >>> 24) & 0xFF;
                int a10 = (p10 >>> 24) & 0xFF;
                int a01 = (p01 >>> 24) & 0xFF;
                int a11 = (p11 >>> 24) & 0xFF;
                int aSum = a00 + a10 + a01 + a11;
                if (aSum == 0)
                {
                    dst[dy + x] = 0;
                    continue;
                }
                int r = (((p00 >> 16) & 0xFF) * a00 + ((p10 >> 16) & 0xFF) * a10 + ((p01 >> 16) & 0xFF) * a01 + ((p11 >> 16) & 0xFF) * a11) / aSum;
                int g = (((p00 >>  8) & 0xFF) * a00 + ((p10 >>  8) & 0xFF) * a10 + ((p01 >>  8) & 0xFF) * a01 + ((p11 >>  8) & 0xFF) * a11) / aSum;
                int b = (( p00        & 0xFF) * a00 + ( p10        & 0xFF) * a10 + ( p01        & 0xFF) * a01 + ( p11        & 0xFF) * a11) / aSum;
                int a = (aSum + 2) >> 2;
                dst[dy + x] = (a << 24) | (r << 16) | (g << 8) | b;
            }
        }
    }

    // -------------------------------------------------------------------------
    // Core Multithreaded 3-Pass Rasterization Pipeline
    // -------------------------------------------------------------------------

    private static final class PreparedPart
    {
        final Mesh3D.Part part;
        final float[] wx, wy, wz;
        final float[] nx, ny, nz;
        final float[] sx, sy, invD;

        PreparedPart(Mesh3D.Part part, float[] wx, float[] wy, float[] wz,
                     float[] nx, float[] ny, float[] nz,
                     float[] sx, float[] sy, float[] invD)
        {
            this.part = part;
            this.wx = wx; this.wy = wy; this.wz = wz;
            this.nx = nx; this.ny = ny; this.nz = nz;
            this.sx = sx; this.sy = sy; this.invD = invD;
        }
    }

    private static void renderPass(
            Mesh3D mesh, RenderBuffer buf,
            float centerX, float centerY, float focal,
            float yawRad, float pitchRad, float spoolAngleRad,
            int clipX0, int clipY0, int clipX1, int clipY1,
            boolean drawTransBack, boolean drawStaticOpaque, boolean drawDynamicOpaque, boolean drawTransFront)
    {
        int rx0 = Math.max(0, clipX0);
        int ry0 = Math.max(0, clipY0);
        int rx1 = Math.min(buf.width, clipX1);
        int ry1 = Math.min(buf.height, clipY1);
        if (rx0 >= rx1 || ry0 >= ry1)
            return;

        Mat4 baseModel = Mat4.multiply(Mat4.rotationX(pitchRad), Mat4.rotationY(yawRad));

        List<PreparedPart> backList   = new ArrayList<>(4);
        List<PreparedPart> opaqueList = new ArrayList<>(mesh.parts.size());
        List<PreparedPart> transList  = new ArrayList<>(6);

        for (Mesh3D.Part part : mesh.parts)
        {
            if (part.indexCount == 0)
                continue;
            boolean isDynamic = part.dynamicSpin
                    || part.name.startsWith("tape_pack_")
                    || part.name.equals("tape_ribbon");

            boolean wantBack = part.transparent && part.backInterior && drawTransBack;
            boolean wantFront = part.transparent && drawTransFront;
            boolean wantOpaque = !part.transparent && (isDynamic ? drawDynamicOpaque : drawStaticOpaque);
            if (!wantBack && !wantFront && !wantOpaque)
                continue;

            Mat4 model = baseModel;
            if (part.dynamicSpin && spoolAngleRad != 0f)
            {
                float angle = spoolAngleRad * part.spinMultiplier;
                Mat4 localSpin = Mat4.multiply(
                        Mat4.translation(part.pivotX, part.pivotY, 0f),
                        Mat4.multiply(Mat4.rotationZ(angle), Mat4.translation(-part.pivotX, -part.pivotY, 0f)));
                model = Mat4.multiply(baseModel, localSpin);
            }

            PreparedPart pp = transformPart(part, model, centerX, centerY, focal);
            if (wantBack)
                backList.add(pp);
            if (wantOpaque)
                opaqueList.add(pp);
            if (wantFront)
                transList.add(pp);
        }

        int regionH = ry1 - ry0;
        int strips = (regionH >= 96 && (rx1 - rx0) >= 96) ? Math.min(8, Math.max(2, Runtime.getRuntime().availableProcessors())) : 1;

        if (strips == 1)
        {
            rasterizeStrip(backList, opaqueList, transList, buf, rx0, ry0, rx1, ry1);
        }
        else
        {
            IntStream.range(0, strips).parallel().forEach(s ->
            {
                int sy0 = ry0 + (regionH * s) / strips;
                int sy1 = ry0 + (regionH * (s + 1)) / strips;
                if (sy0 < sy1)
                    rasterizeStrip(backList, opaqueList, transList, buf, rx0, sy0, rx1, sy1);
            });
        }
    }

    private static PreparedPart transformPart(Mesh3D.Part part, Mat4 model, float centerX, float centerY, float focal)
    {
        int vc = part.vertexCount;
        float[] wx = new float[vc], wy = new float[vc], wz = new float[vc];
        float[] nx = new float[vc], ny = new float[vc], nz = new float[vc];
        float[] sx = new float[vc], sy = new float[vc], invD = new float[vc];

        float[] m = model.m;
        float m0 = m[0], m1 = m[1], m2 = m[2];
        float m4 = m[4], m5 = m[5], m6 = m[6];
        float m8 = m[8], m9 = m[9], m10 = m[10];
        float m12 = m[12], m13 = m[13], m14 = m[14];

        float[] pos = part.pos;
        float[] nrm = part.norm;

        for (int i = 0; i < vc; i++)
        {
            int p3 = i * 3;
            float px = pos[p3], py = pos[p3 + 1], pz = pos[p3 + 2];
            float twx = m0 * px + m4 * py + m8  * pz + m12;
            float twy = m1 * px + m5 * py + m9  * pz + m13;
            float twz = m2 * px + m6 * py + m10 * pz + m14;

            wx[i] = twx;
            wy[i] = twy;
            wz[i] = twz;

            float onx = nrm[p3], ony = nrm[p3 + 1], onz = nrm[p3 + 2];
            nx[i] = m0 * onx + m4 * ony + m8  * onz;
            ny[i] = m1 * onx + m5 * ony + m9  * onz;
            nz[i] = m2 * onx + m6 * ony + m10 * onz;

            float depth = CAMERA_Z - twz;
            if (depth < NEAR_CLIP)
                depth = NEAR_CLIP;
            float id = 1f / depth;
            invD[i] = id;
            sx[i] = centerX + twx * focal * id;
            sy[i] = centerY - twy * focal * id;
        }

        return new PreparedPart(part, wx, wy, wz, nx, ny, nz, sx, sy, invD);
    }

    private static final int MODE_OPAQUE = 0;
    private static final int MODE_TRANS_FRONT = 1;
    private static final int MODE_TRANS_BACK = 2;

    private static void rasterizeStrip(
            List<PreparedPart> backList,
            List<PreparedPart> opaqueList,
            List<PreparedPart> transList,
            RenderBuffer buf,
            int rx0, int ry0, int rx1, int ry1)
    {
        float[] texSample = new float[4];

        // Pass 0: Inner back-facing wall of translucent polycarbonate shells (no opaque Z write)
        if (!backList.isEmpty())
        {
            clearPartZStrip(buf, rx0, ry0, rx1, ry1);
            for (int p = 0; p < backList.size(); p++)
                rasterizePart(backList.get(p), buf, rx0, ry0, rx1, ry1, MODE_TRANS_BACK, texSample);
        }

        // Pass 1: Opaque geometry (writes Z-buffer)
        for (int p = 0; p < opaqueList.size(); p++)
            rasterizePart(opaqueList.get(p), buf, rx0, ry0, rx1, ry1, MODE_OPAQUE, texSample);

        // Pass 2: Front-facing translucent parts (each part deduplicated with partZ so bevels never double-blend)
        for (int p = 0; p < transList.size(); p++)
        {
            clearPartZStrip(buf, rx0, ry0, rx1, ry1);
            rasterizePart(transList.get(p), buf, rx0, ry0, rx1, ry1, MODE_TRANS_FRONT, texSample);
        }
    }

    private static void clearPartZStrip(RenderBuffer buf, int rx0, int ry0, int rx1, int ry1)
    {
        int w = buf.width;
        float[] pz = buf.partZ;
        for (int y = ry0; y < ry1; y++)
            Arrays.fill(pz, y * w + rx0, y * w + rx1, Float.POSITIVE_INFINITY);
    }

    private static void rasterizePart(
            PreparedPart pp, RenderBuffer buf,
            int rx0, int ry0, int rx1, int ry1,
            int mode, float[] texSample)
    {
        Mesh3D.Part part = pp.part;
        Material3D mat = part.material;
        boolean hasTex = mat.texPixels != null;
        int[] indices = part.indices;
        int ic = part.indexCount;
        float[] uv = part.uv;

        float[] wxA = pp.wx, wyA = pp.wy, wzA = pp.wz;
        float[] nxA = pp.nx, nyA = pp.ny, nzA = pp.nz;
        float[] sxA = pp.sx, syA = pp.sy, invDA = pp.invD;

        int[] pixels = buf.pixels;
        float[] zbuf = buf.zbuf;
        float[] partZ = buf.partZ;
        int bufW = buf.width;

        float matR = mat.r, matG = mat.g, matB = mat.b;
        float matKs = mat.ks, matShin = mat.shininess, matAlpha = mat.alpha;
        float matFresnel = mat.fresnel, matMetal = mat.metallic;
        boolean backFace = (mode == MODE_TRANS_BACK);

        for (int t = 0; t < ic; t += 3)
        {
            int i0 = indices[t];
            int i1 = indices[t + 1];
            int i2 = indices[t + 2];

            if (backFace)
            {
                // Flip winding so back-facing triangles become positive-coverage in the same edge-function math
                int tmp = i1; i1 = i2; i2 = tmp;
            }

            float x0 = sxA[i0], y0 = syA[i0];
            float x1 = sxA[i1], y1 = syA[i1];
            float x2 = sxA[i2], y2 = syA[i2];

            float area2D = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
            if (area2D >= -1e-4f)
                continue;

            int minX = Math.max(rx0, (int) Math.floor(Math.min(x0, Math.min(x1, x2))));
            int maxX = Math.min(rx1 - 1, (int) Math.ceil(Math.max(x0, Math.max(x1, x2))));
            int minY = Math.max(ry0, (int) Math.floor(Math.min(y0, Math.min(y1, y2))));
            int maxY = Math.min(ry1 - 1, (int) Math.ceil(Math.max(y0, Math.max(y1, y2))));
            if (minX > maxX || minY > maxY)
                continue;

            float invArea = 1f / area2D;

            float id0 = invDA[i0], id1 = invDA[i1], id2 = invDA[i2];

            float wx0d = wxA[i0] * id0, wx1d = wxA[i1] * id1, wx2d = wxA[i2] * id2;
            float wy0d = wyA[i0] * id0, wy1d = wyA[i1] * id1, wy2d = wyA[i2] * id2;
            float wz0d = wzA[i0] * id0, wz1d = wzA[i1] * id1, wz2d = wzA[i2] * id2;

            float nSign = backFace ? -1f : 1f;
            float nx0d = nSign * nxA[i0] * id0, nx1d = nSign * nxA[i1] * id1, nx2d = nSign * nxA[i2] * id2;
            float ny0d = nSign * nyA[i0] * id0, ny1d = nSign * nyA[i1] * id1, ny2d = nSign * nyA[i2] * id2;
            float nz0d = nSign * nzA[i0] * id0, nz1d = nSign * nzA[i1] * id1, nz2d = nSign * nzA[i2] * id2;

            float u0d = 0f, u1d = 0f, u2d = 0f, v0d = 0f, v1d = 0f, v2d = 0f;
            if (hasTex)
            {
                u0d = uv[i0 * 2] * id0; v0d = uv[i0 * 2 + 1] * id0;
                u1d = uv[i1 * 2] * id1; v1d = uv[i1 * 2 + 1] * id1;
                u2d = uv[i2 * 2] * id2; v2d = uv[i2 * 2 + 1] * id2;
            }

            float e0dx = y1 - y2, e0dy = x2 - x1;
            float e1dx = y2 - y0, e1dy = x0 - x2;
            float e2dx = y0 - y1, e2dy = x1 - x0;

            float startPx = minX + 0.5f;
            float startPy = minY + 0.5f;

            float rowE0 = (x2 - x1) * (startPy - y1) - (y2 - y1) * (startPx - x1);
            float rowE1 = (x0 - x2) * (startPy - y2) - (y0 - y2) * (startPx - x2);
            float rowE2 = (x1 - x0) * (startPy - y0) - (y1 - y0) * (startPx - x0);

            for (int y = minY; y <= maxY; y++)
            {
                float e0 = rowE0;
                float e1 = rowE1;
                float e2 = rowE2;
                int rowOff = y * bufW;

                for (int x = minX; x <= maxX; x++)
                {
                    if (e0 <= 0f && e1 <= 0f && e2 <= 0f)
                    {
                        float w0 = e0 * invArea;
                        float w1 = e1 * invArea;
                        float w2 = 1f - w0 - w1;

                        float invD = w0 * id0 + w1 * id1 + w2 * id2;
                        float depth = 1f / invD;

                        int pIdx = rowOff + x;
                        boolean passDepth = (mode == MODE_OPAQUE)
                                ? (depth < zbuf[pIdx])
                                : (depth < zbuf[pIdx] && depth < partZ[pIdx]);

                        if (passDepth)
                        {
                            float pwx = (w0 * wx0d + w1 * wx1d + w2 * wx2d) * depth;
                            float pwy = (w0 * wy0d + w1 * wy1d + w2 * wy2d) * depth;
                            float pwz = (w0 * wz0d + w1 * wz1d + w2 * wz2d) * depth;

                            float pnx = (w0 * nx0d + w1 * nx1d + w2 * nx2d) * depth;
                            float pny = (w0 * ny0d + w1 * ny1d + w2 * ny2d) * depth;
                            float pnz = (w0 * nz0d + w1 * nz1d + w2 * nz2d) * depth;
                            float nLen = (float) Math.sqrt(pnx * pnx + pny * pny + pnz * pnz);
                            if (nLen > 1e-6f)
                            {
                                float invN = 1f / nLen;
                                pnx *= invN; pny *= invN; pnz *= invN;
                            }

                            float dr = matR, dg = matG, db = matB, alpha = matAlpha;
                            if (hasTex)
                            {
                                float u = (w0 * u0d + w1 * u1d + w2 * u2d) * depth;
                                float v = (w0 * v0d + w1 * v1d + w2 * v2d) * depth;
                                mat.sampleTexture(u, v, texSample);
                                dr = texSample[0];
                                dg = texSample[1];
                                db = texSample[2];
                                if (mode != MODE_OPAQUE)
                                    alpha = Math.max(matAlpha, texSample[3]);
                            }

                            float vx = -pwx, vy = -pwy, vz = CAMERA_Z - pwz;
                            float invV = 1f / (float) Math.sqrt(vx * vx + vy * vy + vz * vz);
                            vx *= invV; vy *= invV; vz *= invV;

                            float ndotv = Math.max(0f, pnx * vx + pny * vy + pnz * vz);
                            float oneMinusV = 1f - ndotv;
                            float fres = matFresnel * (oneMinusV * oneMinusV * oneMinusV);

                            float hemi = pny * 0.5f + 0.5f;
                            float diffR = AMB_GND_R + (AMB_SKY_R - AMB_GND_R) * hemi;
                            float diffG = AMB_GND_G + (AMB_SKY_G - AMB_GND_G) * hemi;
                            float diffB = AMB_GND_B + (AMB_SKY_B - AMB_GND_B) * hemi;
                            float specR = 0f, specG = 0f, specB = 0f;

                            // Light 0 (Key)
                            {
                                float lx = L0_X - pwx, ly = L0_Y - pwy, lz = L0_Z - pwz;
                                float invL = 1f / (float) Math.sqrt(lx * lx + ly * ly + lz * lz);
                                lx *= invL; ly *= invL; lz *= invL;
                                float ndotl = pnx * lx + pny * ly + pnz * lz;
                                if (ndotl > 0f)
                                {
                                    diffR += ndotl * L0_R;
                                    diffG += ndotl * L0_G;
                                    diffB += ndotl * L0_B;

                                    float hx = lx + vx, hy = ly + vy, hz = lz + vz;
                                    float invH = 1f / (float) Math.sqrt(hx * hx + hy * hy + hz * hz);
                                    float ndoth = pnx * (hx * invH) + pny * (hy * invH) + pnz * (hz * invH);
                                    if (ndoth > 0f)
                                    {
                                        float sp = fastPow(ndoth, matShin) * (matKs + fres);
                                        specR += sp * L0_R;
                                        specG += sp * L0_G;
                                        specB += sp * L0_B;
                                    }
                                }
                            }

                            // Light 1 (Fill)
                            {
                                float lx = L1_X - pwx, ly = L1_Y - pwy, lz = L1_Z - pwz;
                                float invL = 1f / (float) Math.sqrt(lx * lx + ly * ly + lz * lz);
                                lx *= invL; ly *= invL; lz *= invL;
                                float ndotl = pnx * lx + pny * ly + pnz * lz;
                                if (ndotl > 0f)
                                {
                                    diffR += ndotl * L1_R;
                                    diffG += ndotl * L1_G;
                                    diffB += ndotl * L1_B;

                                    float hx = lx + vx, hy = ly + vy, hz = lz + vz;
                                    float invH = 1f / (float) Math.sqrt(hx * hx + hy * hy + hz * hz);
                                    float ndoth = pnx * (hx * invH) + pny * (hy * invH) + pnz * (hz * invH);
                                    if (ndoth > 0f)
                                    {
                                        float sp = fastPow(ndoth, matShin) * (matKs + fres);
                                        specR += sp * L1_R;
                                        specG += sp * L1_G;
                                        specB += sp * L1_B;
                                    }
                                }
                            }

                            // Light 2 (Rim)
                            {
                                float lx = L2_X - pwx, ly = L2_Y - pwy, lz = L2_Z - pwz;
                                float invL = 1f / (float) Math.sqrt(lx * lx + ly * ly + lz * lz);
                                lx *= invL; ly *= invL; lz *= invL;
                                float ndotl = pnx * lx + pny * ly + pnz * lz;
                                if (ndotl > 0f)
                                {
                                    diffR += ndotl * L2_R;
                                    diffG += ndotl * L2_G;
                                    diffB += ndotl * L2_B;

                                    float hx = lx + vx, hy = ly + vy, hz = lz + vz;
                                    float invH = 1f / (float) Math.sqrt(hx * hx + hy * hy + hz * hz);
                                    float ndoth = pnx * (hx * invH) + pny * (hy * invH) + pnz * (hz * invH);
                                    if (ndoth > 0f)
                                    {
                                        float sp = fastPow(ndoth, matShin * 0.75f) * (matKs + fres);
                                        specR += sp * L2_R;
                                        specG += sp * L2_G;
                                        specB += sp * L2_B;
                                    }
                                }
                            }

                            float spTintR = 1f - matMetal + matMetal * dr;
                            float spTintG = 1f - matMetal + matMetal * dg;
                            float spTintB = 1f - matMetal + matMetal * db;

                            float envR = fres * 0.48f;
                            float envG = fres * 0.50f;
                            float envB = fres * 0.54f;

                            if (mode == MODE_OPAQUE)
                            {
                                zbuf[pIdx] = depth;
                                float outR = softClip(dr * diffR + specR * spTintR + envR);
                                float outG = softClip(dg * diffG + specG * spTintG + envG);
                                float outB = softClip(db * diffB + specB * spTintB + envB);
                                pixels[pIdx] = 0xFF000000
                                        | ((int) (outR * 255f + 0.5f) << 16)
                                        | ((int) (outG * 255f + 0.5f) << 8)
                                        |  (int) (outB * 255f + 0.5f);
                            }
                            else if (mode == MODE_TRANS_BACK)
                            {
                                partZ[pIdx] = depth;
                                // Rear interior wall of translucent polycarbonate shell
                                float backA = Math.min(0.90f, alpha * 0.62f + fres * 0.25f);
                                float outR = softClip(dr * diffR * 0.88f + specR * 0.35f);
                                float outG = softClip(dg * diffG * 0.88f + specG * 0.35f);
                                float outB = softClip(db * diffB * 0.88f + specB * 0.35f);
                                pixels[pIdx] = ((int) (backA * 255f + 0.5f) << 24)
                                        | ((int) (outR * 255f + 0.5f) << 16)
                                        | ((int) (outG * 255f + 0.5f) << 8)
                                        |  (int) (outB * 255f + 0.5f);
                            }
                            else
                            {
                                partZ[pIdx] = depth;
                                // Front translucent polycarbonate or clear acrylic glass
                                float effAlpha = Math.min(0.90f, alpha + fres * 0.85f);
                                int dst = pixels[pIdx];
                                int dstA = (dst >>> 24) & 0xFF;

                                float litR = dr * diffR;
                                float litG = dg * diffG;
                                float litB = db * diffB;

                                if (dstA == 0)
                                {
                                    float outR = softClip(litR + specR + envR);
                                    float outG = softClip(litG + specG + envG);
                                    float outB = softClip(litB + specB + envB);
                                    pixels[pIdx] = ((int) (effAlpha * 255f + 0.5f) << 24)
                                            | ((int) (outR * 255f + 0.5f) << 16)
                                            | ((int) (outG * 255f + 0.5f) << 8)
                                            |  (int) (outB * 255f + 0.5f);
                                }
                                else
                                {
                                    float dstAf = dstA * (1f / 255f);
                                    float dstR = ((dst >> 16) & 0xFF) * (1f / 255f);
                                    float dstG = ((dst >>  8) & 0xFF) * (1f / 255f);
                                    float dstB = ( dst        & 0xFF) * (1f / 255f);

                                    float outAf = effAlpha + dstAf * (1f - effAlpha);
                                    float invOutA = outAf > 1e-4f ? (1f / outAf) : 1f;
                                    float blendR = softClip(((litR + specR + envR) * effAlpha + dstR * dstAf * (1f - effAlpha)) * invOutA);
                                    float blendG = softClip(((litG + specG + envG) * effAlpha + dstG * dstAf * (1f - effAlpha)) * invOutA);
                                    float blendB = softClip(((litB + specB + envB) * effAlpha + dstB * dstAf * (1f - effAlpha)) * invOutA);

                                    // Add crisp unattenuated specular reflection on top of glass/clear plastic
                                    blendR = softClip(blendR + specR * (1f - effAlpha) * 0.85f + envR * 0.5f);
                                    blendG = softClip(blendG + specG * (1f - effAlpha) * 0.85f + envG * 0.5f);
                                    blendB = softClip(blendB + specB * (1f - effAlpha) * 0.85f + envB * 0.5f);

                                    pixels[pIdx] = ((int) (Math.min(1f, outAf) * 255f + 0.5f) << 24)
                                            | ((int) (blendR * 255f + 0.5f) << 16)
                                            | ((int) (blendG * 255f + 0.5f) << 8)
                                            |  (int) (blendB * 255f + 0.5f);
                                }
                            }
                        }
                    }
                    e0 += e0dx;
                    e1 += e1dx;
                    e2 += e2dx;
                }
                rowE0 += e0dy;
                rowE1 += e1dy;
                rowE2 += e2dy;
            }
        }
    }

    private static float softClip(float c)
    {
        if (c <= 0f) return 0f;
        if (c <= 0.85f) return c;
        float over = c - 0.85f;
        return 0.85f + 0.15f * (over / (over + 0.15f));
    }

    private static float fastPow(float x, float exp)
    {
        if (x <= 0f) return 0f;
        if (x >= 1f) return 1f;
        if (exp == 16f)  { float x2 = x*x; float x4 = x2*x2; float x8 = x4*x4; return x8*x8; }
        if (exp == 32f)  { float x2 = x*x; float x4 = x2*x2; float x8 = x4*x4; float x16 = x8*x8; return x16*x16; }
        if (exp == 48f)  { float x2 = x*x; float x4 = x2*x2; float x8 = x4*x4; float x16 = x8*x8; return x16*x16*x16; }
        return (float) Math.pow(x, exp);
    }
}
