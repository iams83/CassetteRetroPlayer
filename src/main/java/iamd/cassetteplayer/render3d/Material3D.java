package iamd.cassetteplayer.render3d;

import java.awt.Color;
import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;

/**
 * Physically-inspired surface material shared by the 3D software renderer and Wavefront MTL exporter.
 */
public final class Material3D
{
    public final String name;
    public float r, g, b;
    public float ks;          // specular reflectance strength (0..1)
    public float shininess;   // Blinn-Phong exponent
    public float alpha;       // opacity (1 = opaque, <1 = transparent)
    public float fresnel;     // Fresnel grazing boost (0..1)
    public float metallic;    // 0 = dielectric plastic/paper, 1 = tinted metallic specular

    public BufferedImage texture;
    public int[] texPixels;
    public int texWidth, texHeight;
    public String textureSuffix;

    public Material3D(String name, Color color, float ks, float shininess, float alpha, float fresnel, float metallic)
    {
        this.name = name;
        setColor(color);
        this.ks = ks;
        this.shininess = shininess;
        this.alpha = alpha;
        this.fresnel = fresnel;
        this.metallic = metallic;
    }

    public void setColor(Color color)
    {
        this.r = color.getRed() / 255f;
        this.g = color.getGreen() / 255f;
        this.b = color.getBlue() / 255f;
    }

    public void setTexture(BufferedImage image, String suffix)
    {
        this.texture = image;
        this.textureSuffix = suffix;
        if (image != null)
        {
            BufferedImage argb = image;
            if (image.getType() != BufferedImage.TYPE_INT_ARGB)
            {
                argb = new BufferedImage(image.getWidth(), image.getHeight(), BufferedImage.TYPE_INT_ARGB);
                argb.getGraphics().drawImage(image, 0, 0, null);
            }
            this.texture = argb;
            this.texWidth = argb.getWidth();
            this.texHeight = argb.getHeight();
            this.texPixels = ((DataBufferInt) argb.getRaster().getDataBuffer()).getData();
        }
        else
        {
            this.texPixels = null;
            this.texWidth = 0;
            this.texHeight = 0;
        }
    }

    /**
     * Bilinear texture sample at OBJ UV coordinates (u in [0,1] left->right, v in [0,1] bottom->top).
     * Writes premultiplied-free sRGB [0..1] into out[0..3] (r, g, b, a).
     */
    public void sampleTexture(float u, float v, float[] out)
    {
        if (texPixels == null || texWidth <= 0 || texHeight <= 0)
        {
            out[0] = r;
            out[1] = g;
            out[2] = b;
            out[3] = alpha;
            return;
        }

        float fx = Math.max(0f, Math.min(1f, u)) * (texWidth - 1);
        float fy = Math.max(0f, Math.min(1f, 1f - v)) * (texHeight - 1);

        int x0 = (int) fx;
        int y0 = (int) fy;
        int x1 = Math.min(x0 + 1, texWidth - 1);
        int y1 = Math.min(y0 + 1, texHeight - 1);

        float wx = fx - x0;
        float wy = fy - y0;
        float w00 = (1f - wx) * (1f - wy);
        float w10 = wx * (1f - wy);
        float w01 = (1f - wx) * wy;
        float w11 = wx * wy;

        int c00 = texPixels[y0 * texWidth + x0];
        int c10 = texPixels[y0 * texWidth + x1];
        int c01 = texPixels[y1 * texWidth + x0];
        int c11 = texPixels[y1 * texWidth + x1];

        float inv255 = 1f / 255f;
        out[0] = (((c00 >> 16) & 0xFF) * w00 + ((c10 >> 16) & 0xFF) * w10 + ((c01 >> 16) & 0xFF) * w01 + ((c11 >> 16) & 0xFF) * w11) * inv255;
        out[1] = (((c00 >>  8) & 0xFF) * w00 + ((c10 >>  8) & 0xFF) * w10 + ((c01 >>  8) & 0xFF) * w01 + ((c11 >>  8) & 0xFF) * w11) * inv255;
        out[2] = (( c00        & 0xFF) * w00 + ( c10        & 0xFF) * w10 + ( c01        & 0xFF) * w01 + ( c11        & 0xFF) * w11) * inv255;
        out[3] = (((c00 >>> 24) & 0xFF) * w00 + ((c10 >>> 24) & 0xFF) * w10 + ((c01 >>> 24) & 0xFF) * w01 + ((c11 >>> 24) & 0xFF) * w11) * inv255;
    }
}
