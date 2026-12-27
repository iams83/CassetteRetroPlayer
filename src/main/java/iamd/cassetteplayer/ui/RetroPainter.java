package iamd.cassetteplayer.ui;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.GradientPaint;
import java.awt.Graphics2D;
import java.awt.RadialGradientPaint;
import java.awt.RenderingHints;
import java.awt.geom.AffineTransform;

/**
 * Background of the player (anthracite redesign contributed by ro0tf1sh).
 * Same interface as the original class (RETRO_COLORS, paintBackground).
 */
public class RetroPainter {
    /** The five colours of the original, unchanged, in case other parts of the program read them. */
    static final Color[] RETRO_COLORS = {
        new Color(37, 159, 164), new Color(124, 238, 228), new Color(234, 85, 117),
        new Color(86, 206, 158), new Color(234, 217, 99)
    };
    /** The stripes of the cassette label: pink, orange, yellow, green, blue. */
    private static final Color[] ETIKETT = {
        new Color(232, 82, 120), new Color(240, 128, 80), new Color(244, 232, 108),
        new Color(36, 140, 72), new Color(34, 142, 208)
    };

    public RetroPainter() {
    }

    /**
     * Contributed by ro0tf1sh: background is rendered once per size and cached to cut CPU usage during playback.
     */
    static private final java.util.LinkedHashMap<Long, java.awt.image.BufferedImage> CACHE = new java.util.LinkedHashMap<Long, java.awt.image.BufferedImage>(8, 0.75f, true) {
        @Override
        protected boolean removeEldestEntry(java.util.Map.Entry<Long, java.awt.image.BufferedImage> eldest) {
            return size() > 3;
        }
    };

    public static void paintBackground(Graphics2D g, Dimension d) {
        int w = d.width, h = d.height;
        if (w <= 0 || h <= 0) {
            return;
        }
        java.awt.image.BufferedImage image;
        synchronized (CACHE) {
            long key = ((long) w << 32) | h;
            image = CACHE.get(key);
            if (image == null) {
                java.awt.GraphicsConfiguration configuration = g.getDeviceConfiguration();
                image = configuration != null ? configuration.createCompatibleImage(w, h)
                        : new java.awt.image.BufferedImage(w, h, java.awt.image.BufferedImage.TYPE_INT_RGB);
                Graphics2D g2 = image.createGraphics();
                g2.setRenderingHints(g.getRenderingHints());
                render(g2, w, h);
                g2.dispose();
                CACHE.put(key, image);
            }
        }
        g.drawImage(image, 0, 0, null);
    }

    static private void render(Graphics2D g, int w, int h) {
        Object alt = g.getRenderingHint(RenderingHints.KEY_ANTIALIASING);
        java.awt.Paint altFarbe = g.getPaint();
        java.awt.Stroke altStrich = g.getStroke();
        AffineTransform altLage = g.getTransform();
        g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);

        // Ground: anthracite, a little lighter at the top
        g.setPaint(new GradientPaint(0, 0, new Color(52, 55, 60), 0, h, new Color(27, 29, 32)));
        g.fillRect(0, 0, w, h);
        // soft light behind the cassette
        float r = Math.max(w, h) * 0.75f;
        g.setPaint(new RadialGradientPaint(w / 2f, h * 0.42f, r, new float[] {0f, 1f},
                new Color[] {new Color(255, 255, 255, 26), new Color(255, 255, 255, 0)}));
        g.fillRect(0, 0, w, h);

        // slanted as in the original (minus 18 degrees around the centre)
        g.translate(w / 2, h / 2);
        g.rotate(-Math.PI / 10);
        g.translate(-w / 2, -h / 2);
        int lang = (int) Math.hypot(w, h);
        // fine lines like brushed metal
        g.setStroke(new BasicStroke(1f));
        g.setColor(new Color(255, 255, 255, 7));
        for (int x = -lang; x < w + lang; x += 14) {
            g.drawLine(x, -lang, x, h + lang);
        }
        // a narrow band in the colours of the label, right of the centre
        int breite = Math.max(5, w / 110);
        int x0 = (int) (w * 0.70);
        for (int i = 0; i < ETIKETT.length; i++) {
            Color c = ETIKETT[i];
            g.setColor(new Color(c.getRed(), c.getGreen(), c.getBlue(), 215));
            g.fillRect(x0 + i * breite, -lang, breite, h + 2 * lang);
        }
        // dark shadow next to the band for depth
        g.setPaint(new GradientPaint(x0 + ETIKETT.length * breite, 0, new Color(0, 0, 0, 70),
                x0 + ETIKETT.length * breite + 4 * breite, 0, new Color(0, 0, 0, 0)));
        g.fillRect(x0 + ETIKETT.length * breite, -lang, 4 * breite, h + 2 * lang);

        g.setTransform(altLage);
        g.setStroke(altStrich);
        g.setPaint(altFarbe);
        if (alt != null) {
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, alt);
        }
    }
}
