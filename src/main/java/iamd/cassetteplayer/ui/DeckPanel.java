package iamd.cassetteplayer.ui;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.GradientPaint;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.Shape;
import java.awt.event.ActionEvent;
import java.awt.event.ActionListener;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.geom.Ellipse2D;
import java.awt.geom.Line2D;
import java.awt.geom.Path2D;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.util.ArrayList;

import javax.swing.JComponent;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.ToolTipManager;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.CassetteSide;
import iamd.cassetteplayer.audio.LevelMeter;
import iamd.cassetteplayer.audio.TapeMachine;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.cassetteplayer.model.DeckSettings;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The front panel of the deck between the cassette and the transport keys: tape counter with
 * reset key, time, two level meters, the title under the head and the switches. Everything is painted, the
 * panel is designed for a width of {@link #REF_WIDTH} and scales with the window.
 */
@SuppressWarnings("serial")
public class DeckPanel extends JComponent
{
    public interface Listener
    {
        /** Wind to the start of the next (+1) or of this or the previous (-1) track and play. */
        public void onSearchTrack(int direction);

        /** A switch was moved. */
        public void onSettingsChanged();

        /** A key of the panel was pressed (for the click of the mechanism). */
        public void onKeyPressed();

        /** Show or hide the case of the cassette with its track list. */
        public void onCaseKey();

        /** The record key: start a take, or end the running one. */
        default public void onRecordKey() { }

        /** The find key: search a track in all cassettes. */
        default public void onFindKey() { }
    }

    static final public int REF_WIDTH = 960, REF_HEIGHT = 132;
    static final private double MIN_SCALE = 0.45, MAX_SCALE = 1.35;

    /** Level that puts the needle on 0 VU, in dB below full scale. Loud modern masters sit around here. */
    static final private double ZERO_VU_DB = -11;
    /** A VU meter needs about 300 ms to reach its reading. */
    static final private double NEEDLE_SECONDS = 0.075;

    static final private Color PANEL_TOP = new Color(0x2e3035), PANEL_BOTTOM = new Color(0x1c1d20);
    static final private Color TEXT = new Color(0xb9bcc2), TEXT_DIM = new Color(0x7d8088);
    static final protected Color AMBER = new Color(0xffb000), RED = new Color(0xe5484d), GREEN = new Color(0x53d769);
    static final private Color KEY = new Color(0x3a3c42), KEY_DARK = new Color(0x121315);
    static final private Color FACE_TOP = new Color(0xf4ecd2), FACE_BOTTOM = new Color(0xe2d5ab);

    /** A place on the panel that reacts to the mouse. Collected anew with every repaint. */
    static private class Hit
    {
        final Shape shape;
        final Runnable action;
        final String tip;

        Hit(Shape shape, String tip, Runnable action)
        {
            this.shape = shape;
            this.tip = tip;
            this.action = action;
        }
    }

    final private ArrayList<Listener> listeners = new ArrayList<Listener>();
    final private ArrayList<Hit> hits = new ArrayList<Hit>();

    final protected CassetteLibraryDataModel libraryDataModel;
    final protected CassettePlayerDataModel playerDataModel;
    final protected DeckSettings settings;
    final protected TapeMachine tapeMachine;
    private java.util.function.BooleanSupplier caseShown = null;
    private iamd.cassetteplayer.audio.Recorder recorder = null;

    private double scale = 1, offsetX = 0;

    /** Needle positions, 0 = rest, 1 = 0 VU. */
    final private double[] needle = new double[2];
    final private long[] peakUntil = new long[2];
    private long lastTick = System.nanoTime();

    // Contributed by ro0tf1sh: partial repainting of counter/VU region (20 FPS) and full repaint every 0.4s
    static final private double FAST_WIDTH = 532;
    static final private int SLOW_EVERY = 8;
    private int slowTicks = 0;
    private boolean partial = false;
    final private double[] paintedNeedle = { -1, -1 };
    final private boolean[] paintedPeak = new boolean[2];
    private double paintedCounter = Double.NaN;

    private java.awt.Rectangle getFastRegion()
    {
        return new java.awt.Rectangle(0, 0, (int) Math.floor(this.offsetX + FAST_WIDTH * this.scale), this.getHeight());
    }

    private boolean hasMoved()
    {
        long now = System.nanoTime();

        for (int channel = 0; channel < 2; channel ++)
        {
            if (Math.abs(this.needle[channel] - this.paintedNeedle[channel]) > 0.002 || (now < this.peakUntil[channel]) != this.paintedPeak[channel])
                return true;
        }

        return !(Math.abs(this.getCounter() - this.paintedCounter) < 0.004);
    }

    private CassetteSide counterSide = null;
    private double counterZero = 0;

    public DeckPanel(CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel, DeckSettings settings, TapeMachine tapeMachine)
    {
        this.tapeMachine = tapeMachine;
        this.libraryDataModel = libraryDataModel;
        this.playerDataModel = playerDataModel;
        this.settings = settings;

        this.setFocusable(false);
        this.setOpaque(true);

        ToolTipManager.sharedInstance().registerComponent(this);

        this.addMouseListener(new MouseAdapter()
        {
            @Override
            public void mousePressed(MouseEvent e)
            {
                if (!SwingUtilities.isLeftMouseButton(e))
                    return;

                Hit hit = findHit(e);

                if (hit != null && hit.action != null)
                {
                    for (Listener listener : listeners)
                        listener.onKeyPressed();

                    hit.action.run();
                    repaint();
                }
            }
        });

        // 20 pictures a second: the needles are damped like real ones, more would not be seen
        Timer timer = new Timer(50, new ActionListener()
        {
            @Override
            public void actionPerformed(ActionEvent e)
            {
                tick();
            }
        });

        timer.setRepeats(true);
        timer.start();
    }

    public void addListener(Listener listener)
    {
        this.listeners.add(listener);
    }

    protected void fireSettingsChanged()
    {
        for (Listener listener : this.listeners)
            listener.onSettingsChanged();
    }

    private Hit findHit(MouseEvent e)
    {
        double x = (e.getX() - this.offsetX) / this.scale, y = e.getY() / this.scale;

        for (Hit hit : this.hits)
        {
            if (hit.shape.contains(x, y))
                return hit;
        }

        return null;
    }

    @Override
    public String getToolTipText(MouseEvent e)
    {
        Hit hit = findHit(e);

        // The tip itself stays English: keys are found by it (press). Shown is its translation.
        return hit != null ? iamd.cassetteplayer.Texts.sentences(hit.tip) : null;
    }

    private double getScaleFor(int width)
    {
        return Math.max(MIN_SCALE, Math.min(MAX_SCALE, 1. * width / REF_WIDTH));
    }

    @Override
    public Dimension getPreferredSize()
    {
        int width = this.getParent() != null && this.getParent().getWidth() > 0 ? this.getParent().getWidth() : REF_WIDTH;

        return new Dimension(width, (int) Math.ceil(REF_HEIGHT * getScaleFor(width)));
    }

    private void tick()
    {
        long now = System.nanoTime();
        double seconds = Math.min(0.2, (now - this.lastTick) / 1e9);

        this.lastTick = now;

        if (!this.isShowing())
            return;

        this.advance(seconds);

        // The height follows the width of the window
        if (this.getHeight() != this.getPreferredSize().height)
            this.revalidate();

        if (++ this.slowTicks >= SLOW_EVERY)
        {
            this.slowTicks = 0;
            this.repaint();
        }
        else if (this.hasMoved())
            this.repaint(this.getFastRegion());
    }

    /** Moves the needles on by this time. Separate from the timer so a test can call it. */
    public void advance(double seconds)
    {
        long now = System.nanoTime();
        double follow = 1 - Math.exp(-seconds / NEEDLE_SECONDS);

        for (int channel = 0; channel < 2; channel ++)
        {
            double target = Math.min(1.6, Math.pow(10, (LevelMeter.getLevelDb(channel) - ZERO_VU_DB) / 20));

            this.needle[channel] += (target - this.needle[channel]) * follow;

            if (this.needle[channel] > Math.pow(10, 3. / 20))
                this.peakUntil[channel] = now + 350_000_000L;
        }
    }

    /** Position of the needle of a channel for a test: 0 = rest, 1 = 0 VU. */
    public double getNeedle(int channel)
    {
        return this.needle[channel];
    }

    // ---------------------------------------------------------------- counter

    /**
     * Reading of a mechanical tape counter: it counts the turns of the take-up reel, which runs fast while
     * the reel is empty and slow when it is full. So the counter is not a clock, as on a real deck.
     *
     * @param position seconds from the start of the side
     * @param duration length of the side in seconds
     */
    static public double getCounterReading(double position, double duration)
    {
        if (duration <= 0 || position <= 0)
            return 0;

        // Hub 11 mm, full reel 25 mm, 4.76 cm/s. The thickness of the tape follows from the length of the side.
        final double hub = 0.011, full = 0.025, speed = 0.0476;
        double thickness = Math.PI * (full * full - hub * hub) / (speed * duration);
        double radius = Math.sqrt(hub * hub + speed * thickness * Math.min(position, duration) / Math.PI);

        // The counter is geared down: one count for two turns
        return (radius - hub) / thickness / 2;
    }

    private CassetteSide getSide()
    {
        Cassette cassette = this.libraryDataModel.getCurrentCassette();

        return cassette != null ? cassette.getCurrentCassetteSide() : null;
    }

    /** What the counter shows, 0 to 999.99. It wraps like the real thing: below zero comes 999. */
    public double getCounter()
    {
        CassetteSide side = getSide();

        if (side == null)
            return 0;

        // Another cassette or the other side: the counter starts anew
        if (side != this.counterSide)
        {
            this.counterSide = side;
            this.counterZero = 0;
        }

        double reading = getCounterReading(side.getPositionSeconds() + getTakeSeconds(), side.getDurationSeconds() + getTakeSeconds()) - this.counterZero;

        return ((reading % 1000) + 1000) % 1000;
    }

    /** The counter without its wrap at 999: negative before the place where it was set to 000. */
    public double getCounterUnwrapped()
    {
        getCounter();

        CassetteSide side = getSide();

        return side == null ? 0 : getCounterReading(side.getPositionSeconds() + getTakeSeconds(), side.getDurationSeconds() + getTakeSeconds()) - this.counterZero;
    }

    public void resetCounter()
    {
        CassetteSide side = getSide();

        if (side != null)
        {
            this.counterSide = side;
            this.counterZero = getCounterReading(side.getPositionSeconds() + getTakeSeconds(), side.getDurationSeconds() + getTakeSeconds());
        }
    }

    // ---------------------------------------------------------------- painting

    private java.awt.image.BufferedImage frame = null;

    /**
     * Contributed by ro0tf1sh: paint front panel into an off-screen HiDPI-aware buffer to reduce CPU usage.
     */
    @Override
    protected void paintComponent(Graphics g)
    {
        int width = this.getWidth(), height = this.getHeight();

        if (width <= 0 || height <= 0)
            return;

        java.awt.GraphicsConfiguration configuration = ((Graphics2D) g).getDeviceConfiguration();
        double pixels = configuration == null ? 1 : Math.max(1, configuration.getDefaultTransform().getScaleX());
        int frameWidth = (int) Math.ceil(width * pixels), frameHeight = (int) Math.ceil(height * pixels);
        java.awt.Rectangle asked = g.getClipBounds();

        if (this.frame == null || this.frame.getWidth() != frameWidth || this.frame.getHeight() != frameHeight)
        {
            this.frame = new java.awt.image.BufferedImage(frameWidth, frameHeight, java.awt.image.BufferedImage.TYPE_INT_RGB);
            asked = null;
        }

        Graphics2D g2 = this.frame.createGraphics();

        try
        {
            g2.scale(pixels, pixels);
            g2.setClip(asked != null ? asked : new java.awt.Rectangle(0, 0, width, height));
            g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
            g2.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g2.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);
            g2.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON);

            g2.setPaint(new GradientPaint(0, 0, PANEL_TOP, 0, getHeight(), PANEL_BOTTOM));
            g2.fillRect(0, 0, getWidth(), getHeight());
            g2.setColor(new Color(255, 255, 255, 28));
            g2.drawLine(0, 0, getWidth(), 0);
            g2.setColor(new Color(0, 0, 0, 120));
            g2.drawLine(0, getHeight() - 1, getWidth(), getHeight() - 1);

            this.scale = getScaleFor(getWidth());
            this.offsetX = Math.max(0, (getWidth() - REF_WIDTH * this.scale) / 2);

            g2.translate(this.offsetX, 0);
            g2.scale(this.scale, this.scale);

            this.partial = asked != null && asked.width < this.getWidth() && this.getFastRegion().contains(asked);

            if (!this.partial)
                this.hits.clear();

            paintCounter(g2, 16, 8);
            paintMeter(g2, 192, 8, 0, "L");
            paintMeter(g2, 362, 8, 1, "R");

            if (!this.partial)
            {
                paintDisplay(g2, 540, 8, 404, 30);
                paintSwitches(g2, 540, 44, 404);
            }

            long now = System.nanoTime();

            for (int channel = 0; channel < 2; channel ++)
            {
                this.paintedNeedle[channel] = this.needle[channel];
                this.paintedPeak[channel] = now < this.peakUntil[channel];
            }

            this.paintedCounter = this.getCounter();
        }
        finally
        {
            g2.dispose();
        }

        g.drawImage(this.frame, 0, 0, width, height, null);
    }

    static private Font font(int size, boolean bold)
    {
        return new Font(Font.SANS_SERIF, bold ? Font.BOLD : Font.PLAIN, size);
    }

    protected void label(Graphics2D g2, String text, double x, double y)
    {
        g2.setFont(font(9, true));
        g2.setColor(TEXT_DIM);
        g2.drawString(text, (float) x, (float) y);
    }

    private void inset(Graphics2D g2, Shape shape, Color fill)
    {
        g2.setColor(fill);
        g2.fill(shape);
        g2.setStroke(new BasicStroke(1.2f));
        g2.setColor(new Color(0, 0, 0, 170));
        g2.draw(shape);
    }

    private void paintCounter(Graphics2D g2, double x, double y)
    {
        label(g2, "COUNTER", x, y + 9);

        double value = getCounter();
        int whole = (int) Math.floor(value);
        double roll = value - whole;
        int[] digits = { whole / 100 % 10, whole / 10 % 10, whole % 10 };
        // A wheel turns only while the wheel to its right passes from 9 to 0
        double[] rolls = { digits[1] == 9 && digits[2] == 9 ? roll : 0, digits[2] == 9 ? roll : 0, roll };

        double wheelWidth = 26, wheelHeight = 38, top = y + 16;

        inset(g2, new RoundRectangle2D.Double(x - 3, top - 3, 3 * wheelWidth + 10, wheelHeight + 6, 6, 6), KEY_DARK);

        Shape oldClip = g2.getClip();

        for (int i = 0; i < 3; i ++)
        {
            Rectangle2D wheel = new Rectangle2D.Double(x + 2 + i * wheelWidth, top, wheelWidth - 2, wheelHeight);

            g2.setClip(oldClip);
            g2.clip(wheel);
            g2.setPaint(new GradientPaint(0, (float) top, new Color(0x8f8a78), 0, (float) (top + wheelHeight / 2), new Color(0xf7f2e2), true));
            g2.fill(wheel);

            g2.setFont(font(28, true));
            g2.setColor(i == 2 ? new Color(0xb32025) : new Color(0x1a1a1a));

            FontMetrics metrics = g2.getFontMetrics();

            for (int step = 0; step < 2; step ++)
            {
                String digit = String.valueOf((digits[i] + step) % 10);
                double baseline = top + wheelHeight / 2 + metrics.getAscent() * 0.36 + (step - rolls[i]) * wheelHeight;

                g2.drawString(digit, (float) (wheel.getCenterX() - metrics.stringWidth(digit) / 2.), (float) baseline);
            }
        }

        g2.setClip(oldClip);

        // Reset key
        Shape key = new Ellipse2D.Double(x + 3 * wheelWidth + 18, top + 6, 26, 26);

        g2.setPaint(new GradientPaint(0, (float) (top + 6), new Color(0x5b5e66), 0, (float) (top + 32), new Color(0x26272b)));
        g2.fill(key);
        g2.setColor(KEY_DARK);
        g2.setStroke(new BasicStroke(1.5f));
        g2.draw(key);
        label(g2, "RESET", x + 3 * wheelWidth + 14, top + 46);

        if (!this.partial) this.hits.add(new Hit(key, "Counter reset: sets the counter to 000 at this place of the tape", new Runnable()
        {
            @Override
            public void run()
            {
                resetCounter();
            }
        }));

        key(g2, x + 134, y + 70, 36, 18, "MEM", this.settings.isMemoryStop(), true, "Memory stop: rewinding stops where the counter reads 000", new Runnable()
        {
            @Override
            public void run()
            {
                settings.setMemoryStop(!settings.isMemoryStop());
                fireSettingsChanged();
            }
        });

        // Time: played and what is left of this side
        CassetteSide side = getSide();
        double remaining = side != null ? Math.max(0, side.getDurationSeconds() - side.getPositionSeconds()) : 0;
        double position = side != null ? side.getPositionSeconds() + getTakeSeconds() : 0;

        g2.setFont(new Font(Font.MONOSPACED, Font.BOLD, 15));
        g2.setColor(AMBER);
        g2.drawString(time(position), (float) x, (float) (y + 84));
        g2.setColor(TEXT);
        g2.drawString("-" + time(remaining), (float) (x + 66), (float) (y + 84));
        label(g2, "TIME", x, y + 98);
        label(g2, "REMAINING", x + 66, y + 98);
    }

    static public String time(double seconds)
    {
        int whole = (int) Math.floor(seconds + 1e-6);

        return String.format("%02d:%02d", whole / 60, whole % 60);
    }

    private void paintMeter(Graphics2D g2, double x, double y, int channel, String name)
    {
        double width = 160, height = 116;
        Shape face = new RoundRectangle2D.Double(x, y, width, height, 8, 8);

        inset(g2, new RoundRectangle2D.Double(x - 3, y - 3, width + 6, height + 6, 10, 10), KEY_DARK);
        g2.setPaint(new GradientPaint(0, (float) y, FACE_TOP, 0, (float) (y + height), FACE_BOTTOM));
        g2.fill(face);

        Shape oldClip = g2.getClip();

        g2.clip(face);

        // The needle turns around a point below the face
        double pivotX = x + width / 2, pivotY = y + height + 30, radius = 118;
        double sweep = Math.toRadians(32);
        double fullScale = Math.pow(10, 3. / 20);

        g2.setStroke(new BasicStroke(1.4f));

        int[] marks = { -20, -10, -7, -5, -3, -2, -1, 0, 1, 2, 3 };

        for (int mark : marks)
        {
            double angle = -sweep + 2 * sweep * Math.pow(10, mark / 20.) / fullScale;
            double sin = Math.sin(angle), cos = Math.cos(angle);

            g2.setColor(mark >= 0 ? RED.darker() : new Color(0x2a2a2a));
            g2.draw(new Line2D.Double(pivotX + sin * radius, pivotY - cos * radius, pivotX + sin * (radius + (mark % 5 == 0 || mark == -7 || mark >= 0 ? 9 : 6)), pivotY - cos * (radius + (mark % 5 == 0 || mark == -7 || mark >= 0 ? 9 : 6))));

            if (mark == -20 || mark == -10 || mark == -5 || mark == -3 || mark == 0 || mark == 3)
            {
                String text = mark > 0 ? "+" + mark : String.valueOf(Math.abs(mark));

                g2.setFont(font(9, true));
                g2.drawString(text, (float) (pivotX + sin * (radius + 16) - g2.getFontMetrics().stringWidth(text) / 2.), (float) (pivotY - cos * (radius + 16) + 3));
            }
        }

        // Red zone from 0 to +3
        double zero = -sweep + 2 * sweep / fullScale;
        Path2D redZone = new Path2D.Double();

        for (int i = 0; i <= 12; i ++)
        {
            double angle = zero + (sweep - zero) * i / 12;

            if (i == 0)
                redZone.moveTo(pivotX + Math.sin(angle) * (radius - 3), pivotY - Math.cos(angle) * (radius - 3));
            else
                redZone.lineTo(pivotX + Math.sin(angle) * (radius - 3), pivotY - Math.cos(angle) * (radius - 3));
        }

        g2.setColor(RED);
        g2.setStroke(new BasicStroke(3f));
        g2.draw(redZone);

        g2.setFont(font(11, true));
        g2.setColor(new Color(0x2a2a2a));
        g2.drawString("VU", (float) (pivotX - g2.getFontMetrics().stringWidth("VU") / 2.), (float) (y + height - 22));
        g2.setFont(font(10, true));
        g2.drawString(name, (float) (x + 9), (float) (y + height - 9));

        // Peak lamp
        boolean peak = System.nanoTime() < this.peakUntil[channel];

        g2.setColor(peak ? RED : new Color(0x7a1f22));
        g2.fill(new Ellipse2D.Double(x + width - 18, y + height - 18, 9, 9));

        // Needle, a little beyond full scale is the stop
        double position = Math.min(1.06, this.needle[channel] / fullScale);
        double angle = -sweep + 2 * sweep * position;

        g2.setColor(new Color(0, 0, 0, 50));
        g2.setStroke(new BasicStroke(2.2f));
        g2.draw(new Line2D.Double(pivotX + 2, pivotY + 2, pivotX + 2 + Math.sin(angle) * (radius + 6), pivotY + 2 - Math.cos(angle) * (radius + 6)));
        g2.setColor(new Color(0x101010));
        g2.setStroke(new BasicStroke(1.6f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
        g2.draw(new Line2D.Double(pivotX, pivotY, pivotX + Math.sin(angle) * (radius + 6), pivotY - Math.cos(angle) * (radius + 6)));

        g2.setClip(oldClip);
    }

    /** The title under the head, as on the display of a late deck. */
    private void paintDisplay(Graphics2D g2, double x, double y, double width, double height)
    {
        inset(g2, new RoundRectangle2D.Double(x, y, width, height, 6, 6), new Color(0x0c0f0c));

        Cassette cassette = this.libraryDataModel.getCurrentCassette();

        if (cassette == null)
            return;

        if (isRecording())
        {
            // the display of a deck while it records: the lamp, the length of the take, the source
            g2.setFont(new Font(Font.MONOSPACED, Font.BOLD, 14));
            g2.setColor(RED);

            String place = "REC " + cassette.getCurrentSide();

            g2.drawString(place, (float) (x + 10), (float) (y + height / 2 + 5));

            double left = x + 10 + g2.getFontMetrics().stringWidth(place) + 14;

            g2.setFont(font(14, true));
            g2.setColor(new Color(0xffd27a));
            g2.drawString(fit(g2.getFontMetrics(), time(this.recorder.getSeconds()) + "   " + this.recorder.getSourceName(), x + width - 10 - left), (float) left, (float) (y + height / 2 + 5));

            return;
        }

        CassetteSide side = cassette.getCurrentCassetteSide();
        ArrayList<MP3FilePlayerWrapper> tracks = side.getAudioPlayers();
        int music = side.getAudioPlayersWithNoNoise().size();
        int index = side.getCurrentTrackIndex();
        String text;

        if (tracks.isEmpty())
            text = "NO TAPE";
        else if (tracks.get(index).file == null)
            text = "END OF SIDE " + side.getSide();
        else
        {
            MP3FilePlayerWrapper track = tracks.get(index);
            String artist = track.getArtist(), title = track.getTitle();

            text = (artist != null && !artist.isEmpty() ? artist + " \u2013 " : "") + (title != null && !title.isEmpty() ? title : track.file.getName());
        }

        String place = side.getSide() + (tracks.isEmpty() || tracks.get(index).file == null ? "" : String.format(" %02d/%02d", index + 1, music));

        g2.setFont(new Font(Font.MONOSPACED, Font.BOLD, 14));
        g2.setColor(AMBER);
        g2.drawString(place, (float) (x + 10), (float) (y + height / 2 + 5));

        double left = x + 10 + g2.getFontMetrics().stringWidth(place) + 14;

        g2.setFont(font(14, true));
        g2.setColor(new Color(0xffd27a));
        g2.drawString(fit(g2.getFontMetrics(), text, x + width - 10 - left), (float) left, (float) (y + height / 2 + 5));
    }

    static protected String fit(FontMetrics metrics, String text, double width)
    {
        if (metrics.stringWidth(text) <= width)
            return text;

        while (text.length() > 1 && metrics.stringWidth(text + "\u2026") > width)
            text = text.substring(0, text.length() - 1);

        return text.trim() + "\u2026";
    }

    /** Rows of switches. */
    protected void paintSwitches(Graphics2D g2, double x, double y, double width)
    {
        label(g2, "AUTO REVERSE", x, y + 9);

        DeckSettings.AutoReverse autoReverse = this.settings.getAutoReverse();
        String[] tips = {
                "Auto reverse off: the deck stops at the end of the side",
                "Auto reverse once: plays the other side, then stops",
                "Auto reverse loop: turns at every end of the tape until you stop it" };

        for (final DeckSettings.AutoReverse mode : DeckSettings.AutoReverse.values())
        {
            key(g2, x + mode.ordinal() * 52, y + 13, 50, 22, mode.name(), mode == autoReverse, true, tips[mode.ordinal()], new Runnable()
            {
                @Override
                public void run()
                {
                    settings.setAutoReverse(mode);
                    fireSettingsChanged();
                }
            });
        }

        label(g2, "TRACK SEARCH", x + 176, y + 9);

        for (final int direction : new int[] { -1, 1 })
        {
            key(g2, x + 176 + (direction < 0 ? 0 : 46), y + 13, 44, 22, direction < 0 ? "<<" : ">>", false, true,
                    direction < 0 ? "Track search back: winds to the start of this track, pressed again to the one before (Page Up)"
                                  : "Track search forward: winds to the start of the next track and plays (Page Down)",
                    new Runnable()
                    {
                        @Override
                        public void run()
                        {
                            for (Listener listener : listeners)
                                listener.onSearchTrack(direction);
                        }
                    });
        }

        label(g2, "MECH", x + 286, y + 9);

        key(g2, x + 286, y + 13, 27, 22, "SND", this.settings.isSounds(), true, "Noises of the mechanism: motor while winding, the cassette door, the head turning", new Runnable()
        {
            @Override
            public void run()
            {
                settings.setSounds(!settings.isSounds());
                fireSettingsChanged();
            }
        });

        label(g2, "LEVEL", x + 316, y + 9);

        key(g2, x + 316, y + 13, 32, 22, "AUTO", this.settings.isLevelling(), true,
                "Level: every track plays at the same loudness. New tracks are measured once in the background"
                + (this.settings.isLevelling() && iamd.cassetteplayer.audio.Loudness.getPending() > 0 ? ". Still to measure: " + iamd.cassetteplayer.audio.Loudness.getPending() : ""), new Runnable()
        {
            @Override
            public void run()
            {
                settings.setLevelling(!settings.isLevelling());
                fireSettingsChanged();
            }
        });

        label(g2, "CASE", x + 354, y + 9);

        key(g2, x + 380, y + 13, 24, 22, "FIND", false, true, "Find: search a track in all cassettes (Ctrl+F)", new Runnable()
        {
            @Override
            public void run()
            {
                for (Listener listener : listeners)
                    listener.onFindKey();
            }
        });

        key(g2, x + 354, y + 13, 24, 22, "LIST", this.caseShown != null && this.caseShown.getAsBoolean(), true, "The case of the cassette with the track list of both sides (key I)", new Runnable()
        {
            @Override
            public void run()
            {
                for (Listener listener : listeners)
                    listener.onCaseKey();
            }
        });

        paintTapeMachine(g2, x, y + 44);
        paintRecord(g2, x + 330, y + 44);
    }

    /** The recorder behind the record key. Without one the key stays dark. */
    public void setRecorder(iamd.cassetteplayer.audio.Recorder recorder)
    {
        this.recorder = recorder;
    }

    /** How long the running take is, 0 without one: counter and time run with it. */
    private double getTakeSeconds()
    {
        return isRecording() ? Math.max(0, this.recorder.getSeconds()) : 0;
    }

    private boolean isRecording()
    {
        return this.recorder != null && this.recorder.isRecording();
    }

    /** Record key with its lamp, at the right end of the second row. */
    private void paintRecord(Graphics2D g2, double x, double y)
    {
        boolean recording = isRecording();
        boolean loaded = this.playerDataModel.getStatus() != CassettePlayerDataModel.Status.MENU && this.libraryDataModel.getCurrentCassette() != null;
        boolean available = this.recorder != null && this.recorder.isAvailable();
        boolean blink = (System.nanoTime() / 400_000_000L) % 2 == 0;
        String tip;

        if (!available)
            tip = "(off) Record: needs ffmpeg";
        else if (!loaded)
            tip = "(off) Record: put a cassette into the deck first";
        else if (recording)
            tip = "Recording: press again (or stop) to end the take";
        else
            tip = "Record " + (this.settings.isMicrophone() ? "the microphone" : "what the computer is playing") + " onto this side of the cassette, as a new track at its end";

        label(g2, "RECORD", x, y + 9);

        key(g2, x + 50, y + 13, 24, 22, this.settings.isMicrophone() ? "MIC" : "PC", this.settings.isMicrophone(), available && !recording,
                "Source of a take: " + (this.settings.isMicrophone() ? "the microphone (the default input of the computer)" : "what the computer is playing")
                + ". Press to change", new Runnable()
        {
            @Override
            public void run()
            {
                settings.setMicrophone(!settings.isMicrophone());
                fireSettingsChanged();
            }
        });

        key(g2, x, y + 13, 34, 22, "REC", recording, available && loaded, tip, new Runnable()
        {
            @Override
            public void run()
            {
                for (Listener listener : listeners)
                    listener.onRecordKey();
            }
        });

        Shape lamp = new java.awt.geom.Ellipse2D.Double(x + 38, y + 20, 8, 8);

        g2.setColor(recording && (blink || this.recorder.isStopping()) ? RED : new Color(0x3a1517));
        g2.fill(lamp);
        g2.setStroke(new BasicStroke(1f));
        g2.setColor(new Color(0, 0, 0, 170));
        g2.draw(lamp);
    }

    /** Tells the panel whether the case is on screen, so its key can light up. */
    public void setCaseShown(java.util.function.BooleanSupplier caseShown)
    {
        this.caseShown = caseShown;
    }

    /** Called when a command of the tape machine has finished, on any thread. */
    private void tapeMachineDone()
    {
        SwingUtilities.invokeLater(new Runnable()
        {
            @Override
            public void run()
            {
                repaint();

                String error = tapeMachine.getLastError();

                if (error != null && !java.awt.GraphicsEnvironment.isHeadless())
                    javax.swing.JOptionPane.showMessageDialog(DeckPanel.this, iamd.cassetteplayer.Texts.sentences(error), iamd.cassetteplayer.Texts.t("Tape machine"), javax.swing.JOptionPane.WARNING_MESSAGE);
            }
        });
    }

    private void applyTapeSound(DeckSettings.TapeType before)
    {
        if (this.tapeMachine.getState() != TapeMachine.State.MISSING && this.tapeMachine.hasSettings())
        {
            this.tapeMachine.applySound(before, this.settings.getTapeType(), this.settings.isDolby(), new Runnable()
            {
                @Override
                public void run()
                {
                    tapeMachineDone();
                }
            });
        }
    }

    /** Second row: the tape machine, a program of its own that this deck only switches. */
    private void paintTapeMachine(Graphics2D g2, double x, double y)
    {
        final TapeMachine.State state = this.tapeMachine.getState();
        boolean available = state != TapeMachine.State.MISSING;
        boolean idle = state == TapeMachine.State.ON || state == TapeMachine.State.OFF;
        boolean blink = (System.nanoTime() / 300_000_000L) % 2 == 0;

        label(g2, "TAPE MACHINE", x, y + 9);

        String tip;

        if (!available)
            tip = "Tape machine not found (band-an and band-aus). The player works without it. Other place: start with -Dcassette.tapemachine=<folder>";
        else if (state == TapeMachine.State.BUSY)
            tip = "Tape machine: working ...";
        else if (this.tapeMachine.getLastError() != null)
            tip = "Tape machine: " + this.tapeMachine.getLastError();
        else
            tip = "Tape machine " + (state == TapeMachine.State.ON ? "on" : "off") + ": sends the sound through a tape simulation (also that of the other programs it takes care of)";

        key(g2, x, y + 13, 70, 22, state == TapeMachine.State.ON ? "ON" : state == TapeMachine.State.BUSY ? "..." : "OFF", state == TapeMachine.State.ON, available && idle, tip, new Runnable()
        {
            @Override
            public void run()
            {
                tapeMachine.switchTo(state != TapeMachine.State.ON, new Runnable()
                {
                    @Override
                    public void run()
                    {
                        tapeMachineDone();
                    }
                });
            }
        });

        lamp(g2, x + 76, y + 20, state == TapeMachine.State.BUSY ? AMBER : this.tapeMachine.getLastError() != null ? RED : GREEN,
                state == TapeMachine.State.ON || (state == TapeMachine.State.BUSY && blink) || (available && this.tapeMachine.getLastError() != null));

        boolean sound = available && idle && this.tapeMachine.hasSettings();

        label(g2, "TAPE", x + 100, y + 9);

        String[] names = { "CONF", "I", "II", "IV" };
        String[] tips = {
                "Tape: the sound as the settings file of the tape machine says, the player changes nothing",
                "Tape type I, normal: warm, saturates early, soft treble",
                "Tape type II, chrome: clearer, less saturation",
                "Tape type IV, metal: clearest, least saturation" };
        double left = x + 100;

        for (final DeckSettings.TapeType type : DeckSettings.TapeType.values())
        {
            double width = type == DeckSettings.TapeType.CONF ? 46 : 32;

            key(g2, left, y + 13, width, 22, names[type.ordinal()], this.settings.getTapeType() == type, sound,
                    tips[type.ordinal()] + (sound ? ". A running tape machine restarts, a short gap in the sound." : ""), new Runnable()
                    {
                        @Override
                        public void run()
                        {
                            DeckSettings.TapeType before = settings.getTapeType();

                            if (before == type)
                                return;

                            settings.setTapeType(type);
                            fireSettingsChanged();
                            applyTapeSound(before);
                        }
                    });

            left += width + 2;
        }

        boolean dolbyAvailable = sound && this.settings.getTapeType() != DeckSettings.TapeType.CONF;

        label(g2, "DOLBY NR", x + 256, y + 9);

        key(g2, x + 256, y + 13, 50, 22, this.settings.isDolby() ? "ON" : "OFF", this.settings.isDolby() && dolbyAvailable, dolbyAvailable,
                "Noise reduction: on takes the hiss of the tape away, off lets it hiss. Works with tape type I, II or IV.", new Runnable()
                {
                    @Override
                    public void run()
                    {
                        settings.setDolby(!settings.isDolby());
                        fireSettingsChanged();
                        applyTapeSound(settings.getTapeType());
                    }
                });
    }

    /** A key of the panel. A lit key shows its label in amber. "<<" and ">>" are drawn as arrows. */
    protected void key(Graphics2D g2, double x, double y, double width, double height, String text, boolean lit, boolean enabled, String tip, Runnable action)
    {
        Shape shape = new RoundRectangle2D.Double(x, y, width, height, 5, 5);

        g2.setPaint(new GradientPaint(0, (float) y, lit ? new Color(0x4a4333) : KEY, 0, (float) (y + height), lit ? new Color(0x2a2618) : new Color(0x232428)));
        g2.fill(shape);
        g2.setStroke(new BasicStroke(1.1f));
        g2.setColor(KEY_DARK);
        g2.draw(shape);
        g2.setColor(new Color(255, 255, 255, 26));
        g2.draw(new Line2D.Double(x + 3, y + 1.2, x + width - 3, y + 1.2));

        Color color = !enabled ? new Color(0x55575d) : lit ? AMBER : TEXT;

        g2.setColor(color);

        if (text.equals("<<") || text.equals(">>"))
        {
            // Two triangles and a bar: wind to the next mark
            double direction = text.equals(">>") ? 1 : -1;
            double centerX = x + width / 2, centerY = y + height / 2;

            for (int i = 0; i < 2; i ++)
            {
                double tip0 = centerX + direction * (i * 8 - 2);
                Path2D triangle = new Path2D.Double();

                triangle.moveTo(tip0, centerY);
                triangle.lineTo(tip0 - direction * 8, centerY - 5);
                triangle.lineTo(tip0 - direction * 8, centerY + 5);
                triangle.closePath();
                g2.fill(triangle);
            }

            g2.fill(new Rectangle2D.Double(centerX + direction * 8 - 1, centerY - 5, 2, 10));
        }
        else
        {
            g2.setFont(font(10, true));

            FontMetrics metrics = g2.getFontMetrics();

            g2.drawString(text, (float) (x + (width - metrics.stringWidth(text)) / 2.), (float) (y + height / 2 + metrics.getAscent() * 0.36));
        }

        if (!this.partial)
            this.hits.add(new Hit(shape, tip, enabled ? action : null));
    }

    /** A small lamp. */
    protected void lamp(Graphics2D g2, double x, double y, Color color, boolean on)
    {
        g2.setColor(on ? color : new Color(color.getRed() / 4, color.getGreen() / 4, color.getBlue() / 4));
        g2.fill(new Ellipse2D.Double(x, y, 8, 8));

        if (on)
        {
            g2.setColor(new Color(color.getRed(), color.getGreen(), color.getBlue(), 60));
            g2.fill(new Ellipse2D.Double(x - 3, y - 3, 14, 14));
        }
    }

    /** For tests: presses whatever lies at this place of the reference layout. Returns false if nothing is there. */
    public boolean pressAt(double x, double y)
    {
        for (Hit hit : this.hits)
        {
            if (hit.shape.contains(x, y) && hit.action != null)
            {
                hit.action.run();
                return true;
            }
        }

        return false;
    }

    /** For tests: the tips of everything that can be pressed, in the order of painting. */
    public ArrayList<String> getKeyTips()
    {
        ArrayList<String> tips = new ArrayList<String>();

        for (Hit hit : this.hits)
            tips.add((hit.action == null ? "(off) " : "") + hit.tip);

        return tips;
    }

    /** For tests: presses the key whose tip starts with this text. */
    public boolean press(String tipStart)
    {
        for (Hit hit : new ArrayList<Hit>(this.hits))
        {
            if (hit.tip.startsWith(tipStart) && hit.action != null)
            {
                hit.action.run();
                return true;
            }
        }

        return false;
    }
}
