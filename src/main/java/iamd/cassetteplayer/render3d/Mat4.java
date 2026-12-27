package iamd.cassetteplayer.render3d;

/**
 * Lightweight 4x4 matrix (column-major OpenGL convention) for 3D transforms and perspective projection.
 */
public final class Mat4
{
    public final float[] m = new float[16];

    public Mat4()
    {
        m[0] = m[5] = m[10] = m[15] = 1f;
    }

    public static Mat4 identity()
    {
        return new Mat4();
    }

    public static Mat4 translation(float tx, float ty, float tz)
    {
        Mat4 r = new Mat4();
        r.m[12] = tx;
        r.m[13] = ty;
        r.m[14] = tz;
        return r;
    }

    public static Mat4 rotationY(float radians)
    {
        Mat4 r = new Mat4();
        float c = (float) Math.cos(radians);
        float s = (float) Math.sin(radians);
        r.m[0] = c;
        r.m[2] = -s;
        r.m[8] = s;
        r.m[10] = c;
        return r;
    }

    public static Mat4 rotationX(float radians)
    {
        Mat4 r = new Mat4();
        float c = (float) Math.cos(radians);
        float s = (float) Math.sin(radians);
        r.m[5] = c;
        r.m[6] = s;
        r.m[9] = -s;
        r.m[10] = c;
        return r;
    }

    public static Mat4 rotationZ(float radians)
    {
        Mat4 r = new Mat4();
        float c = (float) Math.cos(radians);
        float s = (float) Math.sin(radians);
        r.m[0] = c;
        r.m[1] = s;
        r.m[4] = -s;
        r.m[5] = c;
        return r;
    }

    public static Mat4 perspective(float fovYRad, float aspect, float near, float far)
    {
        Mat4 r = new Mat4();
        float f = 1f / (float) Math.tan(fovYRad * 0.5);
        r.m[0] = f / aspect;
        r.m[5] = f;
        r.m[10] = (far + near) / (near - far);
        r.m[11] = -1f;
        r.m[14] = (2f * far * near) / (near - far);
        r.m[15] = 0f;
        return r;
    }

    public static Mat4 multiply(Mat4 a, Mat4 b)
    {
        Mat4 r = new Mat4();
        for (int col = 0; col < 4; col++)
        {
            int c4 = col * 4;
            float b0 = b.m[c4], b1 = b.m[c4 + 1], b2 = b.m[c4 + 2], b3 = b.m[c4 + 3];
            r.m[c4]     = a.m[0] * b0 + a.m[4] * b1 + a.m[8]  * b2 + a.m[12] * b3;
            r.m[c4 + 1] = a.m[1] * b0 + a.m[5] * b1 + a.m[9]  * b2 + a.m[13] * b3;
            r.m[c4 + 2] = a.m[2] * b0 + a.m[6] * b1 + a.m[10] * b2 + a.m[14] * b3;
            r.m[c4 + 3] = a.m[3] * b0 + a.m[7] * b1 + a.m[11] * b2 + a.m[15] * b3;
        }
        return r;
    }
}
