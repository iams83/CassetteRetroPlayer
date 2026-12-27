package iamd.cassetteplayer;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.GradientPaint;
import java.awt.Graphics2D;
import java.awt.LinearGradientPaint;
import java.awt.font.GlyphVector;
import java.awt.geom.AffineTransform;
import java.awt.geom.Line2D;
import java.awt.geom.Path2D;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.util.ArrayList;

import iamd.cassetteplayer.model.CassetteDesignDataModel;
import iamd.ui.ScopedAffineTransform;

public enum CassetteDesign
{
    BASIC(1, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            g2.setColor(dataModel.getLabelColor()[0]);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 32, 32)));
            
            g2.setColor(dataModel.getLabelColor()[0].darker().darker());
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(5, 5, w - 10, h - 10, 32, 32)));

            g2.setColor(dataModel.getLabelColor()[0]);
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 20, w, 80)));

            int lateralDecentering = 8;

            paintSideLetter(g2, tx2, (100 - lateralDecentering) * w / 100, 63 * h / 100, cassetteSide, dataModel, null);

            g2.setColor(dataModel.getTextColor());
            
            paintQuality(g2, tx2, lateralDecentering * w / 100, 52 * h / 100, cassetteSide, dataModel);

            paintDuration(g2, tx2, w / 2, 90 * h / 100, cassetteSide, dataModel);
            
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),
    
    RAINBOW(2, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            g2.setColor(dataModel.getLabelColor()[0]);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 32, 32)));
            
            g2.setColor(dataModel.getLabelColor()[1]);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(5, 5, w - 10, h - 10, 32, 32)));

            double bandSize = 128;
            
            Color[] colors = new Color[] 
            { 
                new Color(234, 83, 112), 
                new Color(238, 122, 81), 
                new Color(239, 234, 110), 
                new Color(37, 128, 67), 
                new Color(32, 139, 202)
            };
            
            for (int i = 0; i < 5; i ++)
            {
                g2.setColor(colors[i]);
                
                g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(
                        5, 120 + 1. * i * bandSize / colors.length, 
                        w - 10, bandSize / colors.length)));
            }
            
            g2.setColor(dataModel.getLabelColor()[0]);
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 20, w, 80)));
            
            int lateralDecentering = 8;

            paintSideLetter(g2, tx2, (100 - lateralDecentering) * w / 100, 63 * h / 100, cassetteSide, dataModel, dataModel.getLabelColor()[1]);

            paintQuality(g2, tx2, lateralDecentering * w / 100, 85 * h / 100, cassetteSide, dataModel);

            g2.setColor(dataModel.getTextColor());
            
            paintDuration(g2, tx2, (90 - lateralDecentering) * w / 100, 90 * h / 100, cassetteSide, dataModel);
            
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),
    
    PLAIN(2, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            g2.setColor(dataModel.getLabelColor()[0]);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 32, 32)));
            
            g2.setColor(dataModel.getLabelColor()[1]);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(5, 5, w - 10, h - 10, 32, 32)));

            g2.setColor(dataModel.getLabelColor()[0]);
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 120, w, 128)));

            int lateralDecentering = 8;

            paintSideLetter(g2, tx2, (100 - lateralDecentering) * w / 100, 63 * h / 100, cassetteSide, dataModel, dataModel.getLabelColor()[0]);

            paintQuality(g2, tx2, lateralDecentering * w / 100, 52 * h / 100, cassetteSide, dataModel);

            paintDuration(g2, tx2, w / 2, 90 * h / 100, cassetteSide, dataModel);
            
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** Wide panoramic smoked acrylic window with bold colored top title bar showing both full 3D tape packs. */
    CHROME_90(2, ShellStyle.WIDE_WINDOW, LabelShape.FULL, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color primary = dataModel.getLabelColor()[0];
            Color accent = distinctAccent(primary, dataModel.getLabelColor()[1], new Color(0xe8901c));
            Color darkBody = new Color(0x1f2228);
            Color bandColor = luminance(primary) > 0.78 ? accent : primary;
            Color ink = contrastText(bandColor);

            g2.setColor(darkBody);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 28, 28)));

            // Bold colored top bar above the panoramic window
            fillVerticalGradient(g2, tx2, new RoundRectangle2D.Double(14, 10, w - 28, 78, 12, 12),
                    lighten(bandColor, 0.10), darken(bandColor, 0.84));
            paintWritingLines(g2, tx2, 28, w - 28, new double[] { 46, 72 }, mix(bandColor, ink, 0.25));

            // Bottom strip beneath the wide panoramic window
            g2.setColor(bandColor);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(22, 272, 42, 34, 8, 8)));
            paintBadgeText(g2, tx2, 43, 296, cassetteSide.getSide().name(), ink, 22f, true);

            String mins = "C-" + Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2);
            paintBadgeText(g2, tx2, w - 58, 296, mins, lighten(bandColor, 0.25), 20f, true);
            paintDurationColored(g2, tx2, w / 2, 296, cassetteSide, dataModel, new Color(0xd8dde4));

            g2.setColor(ink);
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** Iconic figure-8 double-circle panoramic window with antique gold trim and upper-left A/B badge. */
    GOLD_STUDIO(2, ShellStyle.OVAL_WINDOW, LabelShape.MINIMAL_OVAL, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color primary = dataModel.getLabelColor()[0];
            Color gold = distinctAccent(primary, dataModel.getLabelColor()[1], new Color(0xc79a38));
            Color dark = new Color(0x1f2024);

            fillVerticalGradient(g2, tx2, new RoundRectangle2D.Double(0, 0, w, h, 28, 28),
                    darken(gold, 0.72), darken(gold, 0.45));

            // Crisp upper-left side badge
            g2.setColor(dark);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(20, 10, 46, 40, 8, 8)));
            paintBadgeText(g2, tx2, 43, 38, cassetteSide.getSide().name(), Color.WHITE, 26f, true);

            paintHeaderOnly(g2, tx2, w, 36, cassetteSide, dataModel, contrastText(darken(gold, 0.60)));
            paintBadgeText(g2, tx2, w - 56, 35, "XL-II", lighten(gold, 0.42), 18f, true);
        }
    }),

    /** Bold angled racing slashes slicing diagonally across the cassette with crisp top-left 60/90 badge. */
    DIAGONAL_90(2, ShellStyle.STANDARD, LabelShape.FULL, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color paper = luminance(dataModel.getLabelColor()[0]) > 0.45 ? dataModel.getLabelColor()[0] : new Color(0xf4efe4);
            Color accent = distinctAccent(paper, dataModel.getLabelColor()[1], new Color(0xd62828));
            Color deep = new Color(0x1b1c20);

            g2.setColor(paper);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 28, 28)));

            double[][] slashes = {
                { -20, 40 },
                {  42, 86 },
                { 450, 504 },
                { 518, 580 },
                { 592, 624 },
            };
            Color[] slashColors = { deep, accent, accent, deep, accent };
            for (int i = 0; i < slashes.length; i++)
            {
                Path2D p = new Path2D.Double();
                double x0 = slashes[i][0], x1 = slashes[i][1];
                p.moveTo(x0 + 95, 0);
                p.lineTo(x1 + 95, 0);
                p.lineTo(x1 - 75, h);
                p.lineTo(x0 - 75, h);
                p.closePath();
                g2.setColor(slashColors[i]);
                g2.fill(tx2.createTransformedShape(p));
            }

            // Clean writing card at top center
            g2.setColor(new Color(paper.getRed(), paper.getGreen(), paper.getBlue(), 242));
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(104, 10, w - 208, 96, 12, 12)));
            paintWritingLines(g2, tx2, 116, w - 116, new double[] { 46, 72, 95 }, mix(paper, deep, 0.22));

            // Bold top-left "60"/"90" badge
            String minNum = String.valueOf(Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2));
            g2.setColor(paper);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(14, 10, 76, 54, 10, 10)));
            paintBadgeText(g2, tx2, 52, 49, minNum, deep, 34f, true);

            // Side badge on right wing
            g2.setColor(deep);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(w - 86, 146, 64, 74, 10, 10)));
            paintCenteredText(g2, tx2, w - 54, 204, cassetteSide.getSide().name(), Color.WHITE, dataModel.getSideFont());

            // Bottom duration pill
            g2.setColor(deep);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(w / 2 - 92, 268, 184, 34, 10, 10)));
            paintDurationColored(g2, tx2, w / 2, 291, cassetteSide, dataModel, Color.WHITE);

            g2.setColor(dataModel.getTextColor());
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** Smoked semitransparent polycarbonate shell revealing bottom guide rollers & running tape + vintage banded label. */
    TECH_GRID(2, ShellStyle.SMOKED_CLEAR, LabelShape.CENTER_BAND, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color base = dataModel.getLabelColor()[0];
            Color accent = distinctAccent(base, dataModel.getLabelColor()[1], new Color(0xc79d4b));
            Color dark = new Color(0x1f1c18);
            Color warmBand = luminance(base) > 0.72 ? accent : base;

            fillVerticalGradient(g2, tx2, new RoundRectangle2D.Double(0, 0, w, h, 18, 18),
                    lighten(warmBand, 0.14), darken(warmBand, 0.78));

            g2.setColor(dark);
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 100, w, 8)));
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 222, w, h - 222)));
            g2.setColor(lighten(accent, 0.25));
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 110, w, 4)));
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 216, w, 4)));

            paintWritingLines(g2, tx2, 26, w - 26, new double[] { 44, 70, 92 }, mix(warmBand, dark, 0.30));

            paintBadgeText(g2, tx2, 48, 250, cassetteSide.getSide().name(), lighten(accent, 0.35), 26f, true);
            String mins = "C-" + Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2);
            paintBadgeText(g2, tx2, w - 64, 250, mins, Color.WHITE, 20f, true);
            paintDurationColored(g2, tx2, w / 2, 250, cassetteSide, dataModel, new Color(0xe4dfd4));

            g2.setColor(contrastText(warmBand));
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** 80s/90s Synthwave Equalizer cassette: deep navy body, neon horizontal bars & yellow LED dot row. */
    NEON_90(2, ShellStyle.STANDARD, LabelShape.FULL, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color primary = dataModel.getLabelColor()[0];
            Color neonYellow = distinctAccent(primary, dataModel.getLabelColor()[1], new Color(0xf4d03f));
            Color navy = luminance(primary) > 0.65 ? new Color(0x143d59) : darken(primary, 0.55);
            Color coral = new Color(0xf06595);

            fillVerticalGradient(g2, tx2, new RoundRectangle2D.Double(0, 0, w, h, 28, 28),
                    lighten(navy, 0.08), darken(navy, 0.72));

            // Horizontal equalizer stripes flanking the center window
            for (int row = 0; row < 5; row++)
            {
                double y = 128 + row * 22;
                g2.setColor(row % 2 == 0 ? neonYellow : lighten(neonYellow, 0.35));
                g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, y, w, 10)));
            }

            // Glowing yellow LED-style dot bar beneath the window
            for (int d = 0; d < 8; d++)
            {
                double dx = 228 + d * 30;
                g2.setColor(neonYellow);
                g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(dx, 266, 16, 16, 4, 4)));
            }

            String minNum = String.valueOf(Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2));
            paintBadgeText(g2, tx2, 54, 52, minNum, Color.WHITE, 34f, true);

            g2.setColor(coral);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(w - 82, 16, 62, 50, 12, 12)));
            paintBadgeText(g2, tx2, w - 51, 52, cassetteSide.getSide().name(), Color.WHITE, 32f, true);

            paintWritingLines(g2, tx2, 106, w - 102, new double[] { 46, 72, 98 }, new Color(255, 255, 255, 75));
            paintDurationColored(g2, tx2, w / 2, 306, cassetteSide, dataModel, Color.WHITE);

            g2.setColor(Color.WHITE);
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** Crystal semitransparent polycarbonate shell + pop horizontal center-band sticker revealing rollers & tape! */
    METAL_PRO(2, ShellStyle.CRYSTAL_CLEAR, LabelShape.CENTER_BAND, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color base = dataModel.getLabelColor()[0];
            Color accent = distinctAccent(base, dataModel.getLabelColor()[1], new Color(0xe86b99));
            Color bandBg = luminance(base) > 0.78 ? accent : base;
            Color ink = contrastText(bandBg);

            fillVerticalGradient(g2, tx2, new RoundRectangle2D.Double(0, 0, w, h, 20, 20),
                    lighten(bandBg, 0.08), darken(bandBg, 0.88));

            // Crisp white writing block in upper band
            g2.setColor(new Color(255, 255, 255, 232));
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(28, 10, w - 56, 82, 12, 12)));
            paintWritingLines(g2, tx2, 42, w - 42, new double[] { 44, 70 }, mix(bandBg, Color.DARK_GRAY, 0.25));

            // Bold left "A"/"B" white square + "90" mark underneath
            g2.setColor(Color.WHITE);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(20, 114, 62, 62, 10, 10)));
            paintBadgeText(g2, tx2, 51, 160, cassetteSide.getSide().name(), bandBg, 38f, true);

            String minNum = String.valueOf(Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2));
            paintBadgeText(g2, tx2, 51, 214, minNum, ink, 25f, true);

            // Three crisp white horizontal bars on the right wing
            g2.setColor(Color.WHITE);
            for (int r = 0; r < 3; r++)
                g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(w - 86, 126 + r * 24, 66, 12, 6, 6)));

            paintDurationColored(g2, tx2, w / 2, 248, cassetteSide, dataModel, ink);

            g2.setColor(new Color(0x1b1e24));
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** Retro Sunburst Rays cassette: golden upper sky with radiating crimson beams & solid lower band. */
    SUNBURST_90(2, ShellStyle.STANDARD, LabelShape.FULL, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color gold = luminance(dataModel.getLabelColor()[0]) > 0.55 ? dataModel.getLabelColor()[0] : new Color(0xf4c44e);
            Color crimson = distinctAccent(gold, dataModel.getLabelColor()[1], new Color(0xb51f24));
            Color darkInk = new Color(0x1f1916);

            g2.setColor(gold);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 28, 28)));

            // Radiating red sunburst rays fanning outward from the tape window
            double cx = w / 2.0, cy = 185.0;
            g2.setColor(crimson);
            int numRays = 14;
            for (int i = 0; i < numRays; i++)
            {
                double a0 = Math.PI + (i * Math.PI / numRays);
                double a1 = a0 + (Math.PI / numRays) * 0.48;
                Path2D ray = new Path2D.Double();
                ray.moveTo(cx, cy);
                ray.lineTo(cx + 520 * Math.cos(a0), cy + 520 * Math.sin(a0));
                ray.lineTo(cx + 520 * Math.cos(a1), cy + 520 * Math.sin(a1));
                ray.closePath();
                g2.fill(tx2.createTransformedShape(ray));
            }

            g2.setColor(crimson);
            g2.fill(tx2.createTransformedShape(new Rectangle2D.Double(0, 185, w, h - 185)));

            // Clean golden writing panel centered over upper rays
            g2.setColor(new Color(gold.getRed(), gold.getGreen(), gold.getBlue(), 238));
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(132, 12, w - 264, 92, 10, 10)));
            paintWritingLines(g2, tx2, 144, w - 144, new double[] { 46, 72, 95 }, mix(gold, crimson, 0.35));

            paintBadgeText(g2, tx2, 165, 50, cassetteSide.getSide().name(), darkInk, 34f, true);
            String minNum = String.valueOf(Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2));
            paintBadgeText(g2, tx2, 54, 286, minNum, Color.WHITE, 32f, true);

            g2.setColor(Color.WHITE);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(170, 272, w - 340, 10, 5, 5)));
            paintDurationColored(g2, tx2, w / 2, 308, cassetteSide, dataModel, Color.WHITE);

            g2.setColor(darkInk);
            paintHeaderAndBodyText(g2, tx2, w, cassetteSide, dataModel);
        }
    }),

    /** Pure translucent crystal shell with slim top title strip — 85% see-through showing reels, rollers & tape! */
    CRYSTAL_CLEAR(2, ShellStyle.CRYSTAL_CLEAR, LabelShape.TOP_STRIP, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color stripBg = luminance(dataModel.getLabelColor()[0]) > 0.50 ? dataModel.getLabelColor()[0] : new Color(0xf7f5fb);
            Color badgeBg = distinctAccent(stripBg, dataModel.getLabelColor()[1], new Color(0x8c3b9c));

            g2.setColor(stripBg);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 14, 14)));
            g2.setStroke(new BasicStroke((float) Math.max(1.2, 2.8 * tx2.getScaleX())));
            g2.setColor(badgeBg);
            g2.draw(tx2.createTransformedShape(new RoundRectangle2D.Double(2, 2, w - 4, h - 4, 12, 12)));

            g2.setColor(badgeBg);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(8, 8, 56, h - 16, 8, 8)));
            paintBadgeText(g2, tx2, 36, h * 0.72, cassetteSide.getSide().name(), contrastText(badgeBg), 32f, true);

            String minNum = String.valueOf(Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2));
            paintBadgeText(g2, tx2, w - 40, h * 0.70, minNum, badgeBg, 24f, true);

            paintHeaderOnly(g2, tx2, w, h * 0.66, cassetteSide, dataModel, dataModel.getTextColor());
        }
    }),

    /** Jet-black / high-contrast figure-8 panoramic double-circle window showcasing both full 3D tape packs. */
    PANORAMA_80(2, ShellStyle.OVAL_WINDOW, LabelShape.MINIMAL_OVAL, new PaintingAlgorithmIfz()
    {
        @Override
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w,
                double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
        {
            Color primary = dataModel.getLabelColor()[0];
            Color accent = distinctAccent(primary, dataModel.getLabelColor()[1], new Color(0x3a86ff));
            Color dark = new Color(0x16181d);

            g2.setColor(dark);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(0, 0, w, h, 28, 28)));

            g2.setColor(accent);
            g2.fill(tx2.createTransformedShape(new RoundRectangle2D.Double(20, 10, 46, 40, 8, 8)));
            paintBadgeText(g2, tx2, 43, 38, cassetteSide.getSide().name(), contrastText(accent), 26f, true);

            paintHeaderOnly(g2, tx2, w, 36, cassetteSide, dataModel, Color.WHITE);
            String mins = "C-" + Math.max(60, (cassetteSide.getDurationAsSecs() / 60) * 2);
            paintBadgeText(g2, tx2, w - 54, 35, mins, lighten(accent, 0.30), 18f, true);
        }
    }),

    ;

    public enum ShellStyle
    {
        STANDARD,
        WIDE_WINDOW,
        OVAL_WINDOW,
        CRYSTAL_CLEAR,
        SMOKED_CLEAR;

        public boolean isTranslucentShell()
        {
            return this == CRYSTAL_CLEAR || this == SMOKED_CLEAR;
        }
    }

    public enum LabelShape
    {
        FULL,
        CENTER_BAND,
        TOP_STRIP,
        MINIMAL_OVAL
    }

    public interface PaintingAlgorithmIfz
    {
        public void paintLabel(Graphics2D g2, AffineTransform tx2, double w, double h, CassetteSide cassetteSide, CassetteDesignDataModel dataModel);
    }

    final public int numColors;
    final public ShellStyle shellStyle;
    final public LabelShape labelShape;
    final public PaintingAlgorithmIfz algorithm;

    CassetteDesign(int numColors, PaintingAlgorithmIfz algorithm)
    {
        this(numColors, ShellStyle.STANDARD, LabelShape.FULL, algorithm);
    }

    CassetteDesign(int numColors, ShellStyle shellStyle, LabelShape labelShape, PaintingAlgorithmIfz algorithm)
    {
        this.numColors = numColors;
        this.shellStyle = shellStyle;
        this.labelShape = labelShape;
        this.algorithm = algorithm;
    }

    // ---- Helpers for 90s designs ----

    static private double luminance(Color c)
    {
        return (0.299 * c.getRed() + 0.587 * c.getGreen() + 0.114 * c.getBlue()) / 255.0;
    }

    static private Color contrastText(Color bg)
    {
        return luminance(bg) > 0.58 ? new Color(0x181a1f) : new Color(0xf5f5f5);
    }

    static private Color distinctAccent(Color base, Color chosen, Color fallback)
    {
        if (chosen == null)
            return fallback;
        int dist = Math.abs(base.getRed() - chosen.getRed())
                + Math.abs(base.getGreen() - chosen.getGreen())
                + Math.abs(base.getBlue() - chosen.getBlue());
        return dist < 40 ? fallback : chosen;
    }

    static private Color mix(Color a, Color b, double t)
    {
        int r = (int) Math.round(a.getRed() * (1 - t) + b.getRed() * t);
        int g = (int) Math.round(a.getGreen() * (1 - t) + b.getGreen() * t);
        int bl = (int) Math.round(a.getBlue() * (1 - t) + b.getBlue() * t);
        return new Color(Math.max(0, Math.min(255, r)), Math.max(0, Math.min(255, g)), Math.max(0, Math.min(255, bl)));
    }

    static private Color darken(Color c, double factor)
    {
        return new Color(
                Math.max(0, (int) Math.round(c.getRed() * factor)),
                Math.max(0, (int) Math.round(c.getGreen() * factor)),
                Math.max(0, (int) Math.round(c.getBlue() * factor)));
    }

    static private Color lighten(Color c, double amount)
    {
        return mix(c, Color.WHITE, amount);
    }

    static private void fillVerticalGradient(Graphics2D g2, AffineTransform tx2, java.awt.Shape shape, Color top, Color bottom)
    {
        java.awt.Shape s = tx2.createTransformedShape(shape);
        Rectangle2D b = s.getBounds2D();
        g2.setPaint(new GradientPaint((float) b.getMinX(), (float) b.getMinY(), top, (float) b.getMinX(), (float) b.getMaxY(), bottom));
        g2.fill(s);
    }

    static private void paintWritingLines(Graphics2D g2, AffineTransform tx2, double x0, double x1, double[] ys, Color color)
    {
        g2.setColor(color);
        g2.setStroke(new BasicStroke((float) Math.max(0.6, 1.2 * tx2.getScaleX())));
        for (double y : ys)
            g2.draw(tx2.createTransformedShape(new Line2D.Double(x0, y, x1, y)));
    }

    static private void paintCenteredText(Graphics2D g2, AffineTransform tx2, double x, double y, String text, Color color, Font font)
    {
        if (text == null || text.isEmpty())
            return;
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(x, y);
            g2.setFont(font);
            g2.setColor(color);
            FontMetrics fm = g2.getFontMetrics();
            g2.drawString(text, -fm.stringWidth(text) / 2, 0);
        }
    }

    static private void paintBadgeText(Graphics2D g2, AffineTransform tx2, double x, double y, String text, Color color, float size, boolean bold)
    {
        paintCenteredText(g2, tx2, x, y, text, color, new Font(Font.SANS_SERIF, bold ? Font.BOLD : Font.PLAIN, Math.round(size)));
    }

    static private void paintHeaderOnly(Graphics2D g2, AffineTransform tx2, double w, double baselineY,
            CassetteSide cassetteSide, CassetteDesignDataModel dataModel, Color color)
    {
        if (cassetteSide.getHeaderLine() == null || cassetteSide.getHeaderLine().isEmpty())
            return;
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(w / 2, 0);
            g2.setFont(dataModel.getHeaderFont());
            g2.setColor(color);
            FontMetrics fm = g2.getFontMetrics();
            String printLine = trimStringWidth((int) (0.64 * w), 1, fm, cassetteSide.getHeaderLine()).get(0);
            if (printLine != null)
                g2.drawString(printLine, -fm.stringWidth(printLine) / 2, (int) Math.round(baselineY));
        }
    }

    static private void paintDurationColored(Graphics2D g2, AffineTransform tx2,
            double x, double y, CassetteSide cassetteSide, CassetteDesignDataModel dataModel, Color color)
    {
        g2.setColor(color);
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(x, y);
            g2.setFont(dataModel.getDetailsFont().deriveFont(18.f));
            FontMetrics fm = g2.getFontMetrics();
            String msg = "2 x " + (cassetteSide.getDurationAsSecs() / 60) + " min.";
            g2.drawString(msg, -fm.stringWidth(msg) / 2, 0);
        }
    }

    // ---- Shared original helpers ----

    static private void paintHeaderAndBodyText(Graphics2D g2, AffineTransform tx2, double w,
            CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
    {
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(w / 2, 0);
            
            int maxStringWidth = (int) (.92 * w);
            
            if (cassetteSide.getBodyText() != null)
            {
                g2.setFont(dataModel.getBodyTextFont());
                
                FontMetrics fm = g2.getFontMetrics();
                
                int row = 0;
                
                ArrayList<String> lines = trimStringWidth(maxStringWidth, 2, fm, cassetteSide.getBodyText());
                
                for (String line : lines)
                {
                    g2.drawString(line, (int) - fm.stringWidth(line) / 2, 65 + (lines.size() == 1 ? 10 : 0) + 25 * row);
                    
                    row ++;
                }
            }
            
            if (cassetteSide.getHeaderLine() != null)
            {
                g2.setFont(dataModel.getHeaderFont());
                
                FontMetrics fm = g2.getFontMetrics(dataModel.getHeaderFont());
                
                String printLine = trimStringWidth(maxStringWidth, 1, fm, cassetteSide.getHeaderLine()).get(0);
                
                if (printLine != null)
                    g2.drawString(printLine, (int) - fm.stringWidth(printLine) / 2, 40);
            }
        }
    }
    
    static private void paintSideLetter(Graphics2D g2, AffineTransform tx2,
            double x, double y, CassetteSide cassetteSide, CassetteDesignDataModel dataModel, Color innerColor)
    {
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(x, y);
            g2.setFont(dataModel.getSideFont());
            
            FontMetrics fm = g2.getFontMetrics();
            
            g2.translate(- fm.stringWidth(cassetteSide.getSide().name()) / 2, 0);

            if (innerColor != null)
            {
                GlyphVector letterGlyph = dataModel.getSideFont().createGlyphVector(g2.getFontRenderContext(), cassetteSide.getSide().name());
                
                g2.setColor(dataModel.getCaseColor());
                g2.fill(letterGlyph.getOutline());
    
                g2.setColor(dataModel.getTextColor());
                g2.draw(letterGlyph.getOutline());
            }
            else
            {
                g2.setColor(dataModel.getTextColor());
                g2.drawString(cassetteSide.getSide().name(), 0, 0);
            }
        }
    }        

    static private void paintQuality(Graphics2D g2, AffineTransform tx2,
            double x, double y, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
    {
        g2.setColor(dataModel.getTextColor());
        
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(x, y);
            g2.setFont(dataModel.getDetailsFont());
            
            FontMetrics fm = g2.getFontMetrics(dataModel.getDetailsFont());
            
            String[] messages = new String[] { cassetteSide.getChannelQuality(), cassetteSide.getQualityBitRate() };
            
            int i = 0;
            
            for (String line : messages)
            {
                if (line != null)
                    g2.drawString(line, - fm.stringWidth(line) / 2, 20 * i);
                
                i ++;
            }
        }
    }     

    static private void paintDuration(Graphics2D g2, AffineTransform tx2,
            double x, double y, CassetteSide cassetteSide, CassetteDesignDataModel dataModel)
    {
        g2.setColor(dataModel.getTextColor());
        
        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
        {
            g2.transform(tx2);
            g2.translate(x, y);
            g2.setFont(dataModel.getDetailsFont().deriveFont(20.f));
            
            FontMetrics fm = g2.getFontMetrics();
            
            String[] messages = new String[] { "2 x " + (cassetteSide.getDurationAsSecs() / 60) + " min." };
            
            int i = 0;
            
            for (String line : messages)
            {
                if (line != null)
                    g2.drawString(line, - fm.stringWidth(line) / 2, 20 * i);
                
                i ++;
            }
        }
    }
    
    static private ArrayList<String> trimStringWidth(int maxWidth, int numRows, FontMetrics fm, String text)
    {
        String firstLine = text;
        
        if (fm.stringWidth(firstLine) > maxWidth)
        {
            if (numRows <= 1)
            {
                for (int i = firstLine.length() - 1; 
                    canBeBroken(firstLine.charAt(i)) || fm.stringWidth(firstLine.trim() + "...") > maxWidth; i --)
                {
                    firstLine = firstLine.substring(0, i);
                }
                
                firstLine = firstLine.trim() + "...";
            }
            else
            {
                String remainingText = "";
                
                for (int i = firstLine.length() - 1; 
                    canBeBroken(firstLine.charAt(i)) || fm.stringWidth(firstLine.trim()) > maxWidth; 
                    i --)
                {
                    remainingText = firstLine.charAt(i) + remainingText;
                    firstLine = firstLine.substring(0, i);
                }
                
                firstLine = firstLine.trim();
                ArrayList<String> restOfLines = trimStringWidth(maxWidth, numRows - 1, fm, remainingText);
                restOfLines.add(0, firstLine);
                return restOfLines;
            }
        }
        
        ArrayList<String> lines = new ArrayList<String>();
        lines.add(firstLine);
        return lines;
    }

    private static boolean canBeBroken(char c)
    {
        return Character.isAlphabetic(c) || c == '\'';
    }
}
