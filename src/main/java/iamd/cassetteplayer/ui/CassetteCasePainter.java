package iamd.cassetteplayer.ui;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.geom.Line2D;
import java.awt.geom.Path2D;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.util.ArrayList;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.Cassette.Side;
import iamd.cassetteplayer.CassetteSide;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The inlay card of the cassette case: the name on the spine, both sides with every track and
 * its length. The track under the head is marked.
 */
final public class CassetteCasePainter
{
    private CassetteCasePainter() { }

    static final private Color PAPER = new Color(0xf7f2e4), INK = new Color(0x1d1d1f), FAINT = new Color(0x8a8578), MARK = new Color(0xc0262d);

    static public void paint(Graphics2D g, Dimension size, Cassette cassette)
    {
        Graphics2D g2 = (Graphics2D) g.create();

        try
        {
            g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
            g2.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g2.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON);

            // The deck steps back
            g2.setColor(new Color(0, 0, 0, 150));
            g2.fillRect(0, 0, size.width, size.height);

            double width = Math.min(size.width - 24, 980), height = Math.min(size.height - 24, 640);

            if (width < 200 || height < 120)
                return;

            double x = (size.width - width) / 2, y = (size.height - height) / 2;
            Shape card = new RoundRectangle2D.Double(x, y, width, height, 10, 10);

            g2.setColor(new Color(0, 0, 0, 90));
            g2.fill(new RoundRectangle2D.Double(x + 5, y + 7, width, height, 10, 10));
            g2.setColor(PAPER);
            g2.fill(card);

            Shape oldClip = g2.getClip();

            g2.clip(card);

            // Spine in the colours of the cassette
            Color[] labelColors = cassette.getDesignDataModel().getLabelColor();
            Color spine = cassette.getDesignDataModel().getCaseColor();
            Color accent = labelColors != null && labelColors.length > 0 ? labelColors[0] : PAPER;
            double spineWidth = Math.max(34, Math.min(54, width * 0.055));

            g2.setColor(spine);
            g2.fill(new Rectangle2D.Double(x, y, spineWidth, height));
            g2.setColor(accent);
            g2.fill(new Rectangle2D.Double(x + spineWidth - 5, y, 5, height));

            CassetteSide sideA = cassette.getCassetteSide(Side.A), sideB = cassette.getCassetteSide(Side.B);
            String name = sideA.getHeaderLine() != null && !sideA.getHeaderLine().isEmpty() ? sideA.getHeaderLine() : "Cassette";

            // Name on the spine, read from below as on a shelf
            Graphics2D rotated = (Graphics2D) g2.create();

            rotated.setFont(new Font(Font.SANS_SERIF, Font.BOLD, (int) Math.round(spineWidth * 0.36)));
            rotated.setColor(brightness(spine) > 0.6 ? INK : Color.WHITE);
            rotated.translate(x + spineWidth / 2 + rotated.getFontMetrics().getAscent() * 0.33 - 2, y + height - 14);
            rotated.rotate(-Math.PI / 2);
            rotated.drawString(fit(rotated.getFontMetrics(), name, height - 28), 0, 0);
            rotated.dispose();

            double left = x + spineWidth + 22, right = x + width - 22;
            double titleSize = Math.max(14, Math.min(26, height * 0.05));

            g2.setFont(new Font(Font.SANS_SERIF, Font.BOLD, (int) Math.round(titleSize)));
            g2.setColor(INK);

            String total = DeckPanel.time(getMusicSeconds(sideA)) + " + " + DeckPanel.time(getMusicSeconds(sideB));
            Font small = new Font(Font.SANS_SERIF, Font.PLAIN, (int) Math.round(titleSize * 0.55));
            double totalWidth = g2.getFontMetrics(small).stringWidth(total);

            g2.drawString(fit(g2.getFontMetrics(), name, right - left - totalWidth - 16), (float) left, (float) (y + 18 + titleSize));
            g2.setFont(small);
            g2.setColor(FAINT);
            g2.drawString(total, (float) (right - totalWidth), (float) (y + 18 + titleSize));

            double top = y + 18 + titleSize + 14;

            g2.setColor(INK);
            g2.setStroke(new BasicStroke(1.5f));
            g2.draw(new Line2D.Double(left, top, right, top));

            double gap = 28, columnWidth = (right - left - gap) / 2;

            paintSide(g2, cassette, sideA, left, top + 8, columnWidth, y + height - 16 - (top + 8));
            paintSide(g2, cassette, sideB, left + columnWidth + gap, top + 8, columnWidth, y + height - 16 - (top + 8));

            g2.setColor(new Color(0, 0, 0, 40));
            g2.setStroke(new BasicStroke(1f));
            g2.draw(new Line2D.Double(left + columnWidth + gap / 2, top + 10, left + columnWidth + gap / 2, y + height - 16));

            g2.setClip(oldClip);
        }
        finally
        {
            g2.dispose();
        }
    }

    static private void paintSide(Graphics2D g2, Cassette cassette, CassetteSide side, double x, double y, double width, double height)
    {
        ArrayList<MP3FilePlayerWrapper> tracks = side.getAudioPlayersWithNoNoise();
        boolean isCurrentSide = cassette.getCurrentSide() == side.getSide();
        int current = isCurrentSide ? side.getCurrentTrackIndex() : -1;

        // The writing shrinks until every track has its line
        double line = Math.max(9, Math.min(24, (height - 30) / Math.max(1, tracks.size())));
        int fontSize = (int) Math.max(7, Math.round(line * 0.66));

        g2.setFont(new Font(Font.SANS_SERIF, Font.BOLD, Math.max(10, Math.min(15, fontSize + 1))));
        g2.setColor(isCurrentSide ? MARK : INK);
        g2.drawString("SIDE " + side.getSide(), (float) x, (float) (y + 14));

        Font time = new Font(Font.MONOSPACED, Font.PLAIN, fontSize);
        String sideLength = DeckPanel.time(getMusicSeconds(side));

        g2.setFont(time);
        g2.setColor(FAINT);
        g2.drawString(sideLength, (float) (x + width - g2.getFontMetrics().stringWidth(sideLength)), (float) (y + 14));

        Font plain = new Font(Font.SANS_SERIF, Font.PLAIN, fontSize), bold = new Font(Font.SANS_SERIF, Font.BOLD, fontSize);
        double baseline = y + 30 + line * 0.7;
        double numberWidth = g2.getFontMetrics(time).stringWidth("00") + 8;

        for (int i = 0; i < tracks.size(); i ++, baseline += line)
        {
            MP3FilePlayerWrapper track = tracks.get(i);
            boolean isCurrent = i == current;
            String length = track.getTrackLengthAsString();
            String artist = track.getArtist(), title = track.getTitle();
            String text = (artist != null && !artist.isEmpty() ? artist + " \u2013 " : "") + (title != null && !title.isEmpty() ? title : track.file.getName());

            if (isCurrent)
            {
                // A small arrow: this one is playing
                Path2D arrow = new Path2D.Double();

                arrow.moveTo(x - 11, baseline - fontSize * 0.75);
                arrow.lineTo(x - 3, baseline - fontSize * 0.36);
                arrow.lineTo(x - 11, baseline + fontSize * 0.03);
                arrow.closePath();

                g2.setColor(MARK);
                g2.fill(arrow);
            }

            g2.setFont(time);
            g2.setColor(isCurrent ? MARK : FAINT);
            g2.drawString(String.format("%02d", i + 1), (float) x, (float) baseline);

            double lengthWidth = g2.getFontMetrics().stringWidth(length);

            g2.drawString(length, (float) (x + width - lengthWidth), (float) baseline);

            g2.setFont(isCurrent ? bold : plain);
            g2.setColor(isCurrent ? MARK : INK);
            g2.drawString(fit(g2.getFontMetrics(), text, width - numberWidth - lengthWidth - 10), (float) (x + numberWidth), (float) baseline);
        }

        if (tracks.isEmpty())
        {
            g2.setFont(plain);
            g2.setColor(FAINT);
            g2.drawString("(empty)", (float) x, (float) baseline);
        }
    }

    /** Length of the music on a side, without the blank tape that fills the shorter side. */
    static private double getMusicSeconds(CassetteSide side)
    {
        double seconds = 0;

        for (MP3FilePlayerWrapper track : side.getAudioPlayersWithNoNoise())
            seconds += track.getTrackLength();

        return seconds;
    }

    static private double brightness(Color color)
    {
        return (0.299 * color.getRed() + 0.587 * color.getGreen() + 0.114 * color.getBlue()) / 255;
    }

    static private String fit(FontMetrics metrics, String text, double width)
    {
        return DeckPanel.fit(metrics, text, width);
    }
}
