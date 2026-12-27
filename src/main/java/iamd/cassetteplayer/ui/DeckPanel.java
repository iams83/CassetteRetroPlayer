package iamd.cassetteplayer.ui;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.FontMetrics;
import java.awt.GradientPaint;
import java.awt.Graphics;
import java.awt.Graphics2D;
import java.awt.LinearGradientPaint;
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
import java.io.BufferedInputStream;
import java.util.ArrayList;

import javax.sound.sampled.AudioSystem;
import javax.swing.JComponent;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.ToolTipManager;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.CassetteSide;
import iamd.cassetteplayer.Main;
import iamd.cassetteplayer.audio.LevelMeter;
import iamd.cassetteplayer.audio.MechanicSounds;
import iamd.cassetteplayer.audio.NoiseClip;
import iamd.cassetteplayer.audio.TapeMachine;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel.Status;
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

    public interface TransportListener
    {
        public void onButtonClicked(Status requestedStatus);

        public void onReverseClicked();

        public void onEjectClicked();

        public void onPauseClicked();
    }

    private enum TransportKey
    {
        EJECT, STOP, RWND, PLAY, FFWD, PAUSE, REVERSE
    }

    static final public int REF_WIDTH = 1034, REF_HEIGHT = 196;
    static final private double MIN_SCALE = 0.45, MAX_SCALE = 1.35;

    // Physical vertical volume fader geometry (right side of upper deck bay)
    static final private double VOL_X = 958, VOL_Y = 8, VOL_W = 60, VOL_H = 116;
    static final private double VOL_TRACK_TOP = 28, VOL_TRACK_BOT = 104;

    // Integrated lower mechanical transport key bay
    static final private double TRANS_X = 16, TRANS_Y = 136, TRANS_W = 1002, TRANS_H = 52;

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
    final private ArrayList<TransportListener> transportListeners = new ArrayList<TransportListener>();
    final private ArrayList<Hit> hits = new ArrayList<Hit>();

    // Mechanical transport button state & click sound
    private Status latchedStatus = null;
    private boolean paused = false;
    private TransportKey pressedMomentaryKey = null;
    private TransportKey hoveredTransportKey = null;
    private boolean clickEnabled = true;
    private int clickCount = 0;
    private NoiseClip clickClip = null;
    {
        try
        {
            if (Boolean.getBoolean("cassette.silent"))
                throw new IllegalStateException("silent");

            try (javax.sound.sampled.AudioInputStream stream = AudioSystem.getAudioInputStream(
                    new BufferedInputStream(Main.class.getResourceAsStream("buttons/button14.wav"))))
            {
                javax.sound.sampled.AudioFormat format = stream.getFormat();
                byte[] pcm = stream.readAllBytes();
                double factor = MechanicSounds.getVolumeFactor();

                if (format.getEncoding() == javax.sound.sampled.AudioFormat.Encoding.PCM_SIGNED
                        && format.getSampleSizeInBits() == 16 && !format.isBigEndian())
                {
                    for (int i = 0; i + 1 < pcm.length; i += 2)
                    {
                        int value = (int) Math.round((short) ((pcm[i] & 0xff) | (pcm[i + 1] << 8)) * factor);
                        pcm[i] = (byte) value;
                        pcm[i + 1] = (byte) (value >> 8);
                    }
                }

                this.clickClip = new NoiseClip("KEY_CLICK", format, pcm);
            }
        }
        catch (Exception exc)
        {
            this.clickClip = null;
            if (!(exc instanceof IllegalStateException))
                exc.printStackTrace(System.out);
        }
    }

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

    // Contributed by ro0tf1sh: two-layer painting (static layer + moving needles/counter)
    static final private double FAST_WIDTH = 532;
    static final private int SLOW_EVERY = 2, SLOW_LIMIT = 40;
    private int slowTicks = 0;
    private String shownStillState = null;
    final private double[] paintedNeedle = { -1, -1 };
    final private boolean[] paintedPeak = new boolean[2];
    private double paintedCounter = Double.NaN;

    private java.awt.Rectangle getFastRegion()
    {
        return new java.awt.Rectangle(0, 0, (int) Math.floor(this.offsetX + FAST_WIDTH * this.scale), (int) Math.ceil(131 * this.scale));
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

    private boolean draggingVolume = false;
    private Runnable onVolumeUnavailable = null;

    public void setOnVolumeUnavailable(Runnable onVolumeUnavailable)
    {
        this.onVolumeUnavailable = onVolumeUnavailable;
    }

    /** Adjusts master volume by {@code delta} percent (used by mouse wheel on both DeckPanel and CassettePlayerWidget). */
    public void adjustVolume(int delta)
    {
        if (delta == 0)
            return;
        int current = this.playerDataModel.getMasterGain();
        if (current < 0)
        {
            if (this.onVolumeUnavailable != null)
                this.onVolumeUnavailable.run();
            return;
        }
        setVolume(current + delta);
    }

    /** Sets master volume to {@code value} (0..100) and repaints the physical fader immediately. */
    public void setVolume(int value)
    {
        int clamped = Math.max(0, Math.min(100, value));
        if (!this.playerDataModel.setMasterGain(clamped))
        {
            if (this.onVolumeUnavailable != null)
                this.onVolumeUnavailable.run();
        }
        repaint();
    }

    private boolean isInVolumeFader(MouseEvent e)
    {
        double x = (e.getX() - this.offsetX) / this.scale;
        double y = e.getY() / this.scale;
        return x >= VOL_X && x <= VOL_X + VOL_W && y >= VOL_Y && y <= VOL_Y + VOL_H;
    }

    private Rectangle2D getTransportKeyRect(TransportKey key)
    {
        double pad = 4.0;
        double gap = 5.0;
        double innerX = TRANS_X + pad;
        double innerY = TRANS_Y + pad;
        double innerW = TRANS_W - 2 * pad;
        double innerH = TRANS_H - 2 * pad;

        // 7 physical keys; PLAY is subtly wider like a classic hi-fi deck
        double[] weights = { 0.92, 0.95, 0.98, 1.30, 0.98, 0.95, 0.92 };
        double totalWeight = 0;
        for (double w : weights) totalWeight += w;
        double availW = innerW - gap * (weights.length - 1);

        double curX = innerX;
        for (int i = 0; i < weights.length; i++)
        {
            double kw = availW * (weights[i] / totalWeight);
            if (i == key.ordinal())
                return new Rectangle2D.Double(curX, innerY, kw, innerH);
            curX += kw + gap;
        }
        return new Rectangle2D.Double(innerX, innerY, 0, innerH);
    }

    private TransportKey findTransportKey(MouseEvent e)
    {
        double x = (e.getX() - this.offsetX) / this.scale;
        double y = e.getY() / this.scale;
        if (y < TRANS_Y || y > TRANS_Y + TRANS_H || x < TRANS_X || x > TRANS_X + TRANS_W)
            return null;
        for (TransportKey tk : TransportKey.values())
        {
            if (getTransportKeyRect(tk).contains(x, y))
                return tk;
        }
        return null;
    }

    public void addTransportListener(TransportListener listener)
    {
        this.transportListeners.add(listener);
    }

    public void setClickEnabled(boolean clickEnabled)
    {
        this.clickEnabled = clickEnabled;
    }

    public int getClickCount()
    {
        return this.clickCount;
    }

    public void playClick()
    {
        if (!this.clickEnabled)
            return;

        this.clickCount++;

        if (this.clickClip != null)
            this.clickClip.play(this.playerDataModel.getMasterGain());
    }

    public void popAllButtons()
    {
        this.latchedStatus = null;
        this.pressedMomentaryKey = null;
        repaint();
    }

    public Status getPressedStatus()
    {
        return this.latchedStatus;
    }

    public boolean isButtonPressed(Status status)
    {
        return this.latchedStatus == status;
    }

    public boolean isPaused()
    {
        return this.paused;
    }

    public void togglePause()
    {
        this.paused = !this.paused;
        playClick();
        repaint();
        for (TransportListener l : this.transportListeners)
            l.onPauseClicked();
    }

    public void doClick(Status status)
    {
        if (status == null || status == Status.MENU)
            return;

        boolean changed = (status != this.playerDataModel.getStatus());
        this.latchedStatus = (status == Status.STOP) ? null : status;
        if (changed)
            playClick();
        repaint();
        for (TransportListener l : this.transportListeners)
            l.onButtonClicked(status);
    }

    public void eject()
    {
        playClick();
        repaint();
        for (TransportListener l : this.transportListeners)
            l.onEjectClicked();
    }

    private void triggerTransportKey(TransportKey tk)
    {
        switch (tk)
        {
            case EJECT -> eject();
            case STOP -> doClick(Status.STOP);
            case RWND -> doClick(Status.RWND);
            case PLAY -> doClick(Status.PLAY);
            case FFWD -> doClick(Status.FFWD);
            case PAUSE -> togglePause();
            case REVERSE ->
            {
                playClick();
                repaint();
                for (TransportListener l : this.transportListeners)
                    l.onReverseClicked();
            }
        }
    }

    private void updateVolumeFromMouseY(int mouseY)
    {
        double y = mouseY / this.scale;
        double ratio = (VOL_TRACK_BOT - y) / (VOL_TRACK_BOT - VOL_TRACK_TOP);
        int pct = (int) Math.round(Math.max(0.0, Math.min(1.0, ratio)) * 100.0);
        setVolume(pct);
    }

    public DeckPanel(CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel, DeckSettings settings, TapeMachine tapeMachine)
    {
        this.tapeMachine = tapeMachine;
        this.libraryDataModel = libraryDataModel;
        this.playerDataModel = playerDataModel;
        this.settings = settings;

        this.playerDataModel.addListener(new CassettePlayerDataModel.Listener()
        {
            @Override
            public void onMasterGainChanged(int masterGainPercentage)
            {
                repaint();
            }
        });

        this.setFocusable(false);
        this.setOpaque(true);

        ToolTipManager.sharedInstance().registerComponent(this);

        MouseAdapter mouse = new MouseAdapter()
        {
            @Override
            public void mousePressed(MouseEvent e)
            {
                if (!SwingUtilities.isLeftMouseButton(e))
                    return;

                if (isInVolumeFader(e))
                {
                    draggingVolume = true;
                    updateVolumeFromMouseY(e.getY());
                    return;
                }

                TransportKey tk = findTransportKey(e);
                if (tk != null)
                {
                    if (tk == TransportKey.EJECT || tk == TransportKey.STOP || tk == TransportKey.REVERSE)
                    {
                        pressedMomentaryKey = tk;
                        repaint();
                    }
                    else
                    {
                        triggerTransportKey(tk);
                    }
                    return;
                }

                Hit hit = findHit(e);

                if (hit != null && hit.action != null)
                {
                    for (Listener listener : listeners)
                        listener.onKeyPressed();

                    hit.action.run();
                    repaint();
                }
            }

            @Override
            public void mouseDragged(MouseEvent e)
            {
                if (draggingVolume)
                    updateVolumeFromMouseY(e.getY());
            }

            @Override
            public void mouseReleased(MouseEvent e)
            {
                draggingVolume = false;
                if (pressedMomentaryKey != null)
                {
                    TransportKey releaseTarget = pressedMomentaryKey;
                    pressedMomentaryKey = null;
                    repaint();
                    if (findTransportKey(e) == releaseTarget)
                        triggerTransportKey(releaseTarget);
                }
            }

            @Override
            public void mouseMoved(MouseEvent e)
            {
                TransportKey tk = findTransportKey(e);
                if (tk != hoveredTransportKey)
                {
                    hoveredTransportKey = tk;
                    repaint();
                }
            }

            @Override
            public void mouseExited(MouseEvent e)
            {
                if (hoveredTransportKey != null)
                {
                    hoveredTransportKey = null;
                    repaint();
                }
            }
        };
        this.addMouseListener(mouse);
        this.addMouseMotionListener(mouse);

        this.addMouseWheelListener(e ->
        {
            double rot = e.getPreciseWheelRotation();
            if (rot == 0)
                return;
            int step = (int) Math.round(-3.0 * rot);
            if (step == 0)
                step = rot < 0 ? 1 : -1;
            adjustVolume(step);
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

        // Contributed by ro0tf1sh: repaint full panel only when still state changes (checked every 0.1s, forced every 2s)
        if (++ this.slowTicks % SLOW_EVERY == 0)
        {
            String shown = this.getStillState();

            if (!shown.equals(this.shownStillState) || this.slowTicks >= SLOW_LIMIT)
            {
                this.slowTicks = 0;
                this.shownStillState = shown;
                this.repaint();

                return;
            }
        }

        if (this.hasMoved())
            this.repaint(this.getFastRegion());
    }

    private String getStillState()
    {
        StringBuilder state = new StringBuilder();
        Cassette cassette = this.libraryDataModel.getCurrentCassette();

        state.append(this.playerDataModel.getStatus()).append('|').append(this.getWidth())
             .append('|').append(this.playerDataModel.getMasterGain())
             .append('|').append(this.latchedStatus).append('|').append(this.paused)
             .append('|').append(this.pressedMomentaryKey).append('|').append(this.hoveredTransportKey).append('|');

        if (cassette != null)
        {
            CassetteSide side = cassette.getCurrentCassetteSide();
            state.append(System.identityHashCode(cassette)).append(side.getSide())
                 .append(side.getCurrentTrackIndex()).append('/').append(side.getAudioPlayers().size());
        }

        boolean recording = this.isRecording();
        state.append('|').append(recording);

        if (this.recorder != null)
        {
            state.append(this.recorder.isAvailable());
            if (recording)
                state.append((int) this.recorder.getSeconds()).append(this.recorder.isStopping()).append(System.nanoTime() / 400_000_000L % 2);
        }

        TapeMachine.State machine = this.tapeMachine.getState();
        state.append('|').append(machine).append(this.tapeMachine.getLastError()).append(this.tapeMachine.hasSettings());

        if (machine == TapeMachine.State.BUSY)
            state.append(System.nanoTime() / 300_000_000L % 2);

        return state.toString();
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

    /** Two-layer buffers: cached still layer (plate, VU faces, switches, volume fader, transport bar) + live frame. */
    private java.awt.image.BufferedImage still = null, frame = null;

    static private void setQuality(Graphics2D g2)
    {
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        g2.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
        g2.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);
        g2.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON);
    }

    /**
     * Contributed by ro0tf1sh: two-layer HiDPI off-screen rendering. The static panel layer is only
     * rebuilt when something changes; 20 FPS meter/counter ticks copy it and draw only moving parts.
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
            this.still = new java.awt.image.BufferedImage(frameWidth, frameHeight, java.awt.image.BufferedImage.TYPE_INT_RGB);
            this.frame = new java.awt.image.BufferedImage(frameWidth, frameHeight, java.awt.image.BufferedImage.TYPE_INT_RGB);
            asked = null;
        }

        boolean movingOnly = asked != null && asked.width < width && this.getFastRegion().contains(asked);

        if (!movingOnly)
            this.paintStill(width, height, pixels);

        Graphics2D g2 = this.frame.createGraphics();

        try
        {
            g2.scale(pixels, pixels);
            g2.setClip(asked != null ? asked : new java.awt.Rectangle(0, 0, width, height));
            g2.drawImage(this.still, 0, 0, width, height, null);

            setQuality(g2);
            g2.translate(this.offsetX, 0);
            g2.scale(this.scale, this.scale);

            paintCounterMoving(g2, 16, 8);
            paintMeterMoving(g2, 192, 8, 0);
            paintMeterMoving(g2, 362, 8, 1);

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

    /** Paints all static elements of the deck (including volume fader and transport bar) and refreshes hit targets. */
    private void paintStill(int width, int height, double pixels)
    {
        Graphics2D g2 = this.still.createGraphics();

        try
        {
            this.scale = getScaleFor(width);
            this.offsetX = Math.max(0, (width - REF_WIDTH * this.scale) / 2);

            // Contributed by ro0tf1sh: cached brushed-metal plate with static VU meter faces
            g2.drawImage(this.getPlate(this.still.getWidth(), this.still.getHeight(), pixels), 0, 0, null);
            g2.scale(pixels, pixels);
            setQuality(g2);

            g2.translate(this.offsetX, 0);
            g2.scale(this.scale, this.scale);

            this.hits.clear();

            paintCounter(g2, 16, 8);
            paintDisplay(g2, 540, 8, 404, 30);
            paintSwitches(g2, 540, 44, 404);
            paintVolumeFader(g2, VOL_X, VOL_Y, VOL_W, VOL_H);
            paintTransportBar(g2);
        }
        finally
        {
            g2.dispose();
        }
    }

    private java.awt.image.BufferedImage plate = null;
    private double plateScale = 0, plateOffset = 0;

    /**
     * Contributed by ro0tf1sh: brushed metal front plate with baked VU meter faces, glass reflection,
     * needle pivot covers and unlit peak lamps. Computed once per panel size.
     */
    private java.awt.image.BufferedImage getPlate(int width, int height, double density)
    {
        if (this.plate != null && this.plate.getWidth() == width && this.plate.getHeight() == height
                && this.plateScale == this.scale && this.plateOffset == this.offsetX)
            return this.plate;

        this.plateScale = this.scale;
        this.plateOffset = this.offsetX;

        java.util.Random random = new java.util.Random(11);
        int[] pixels = new int[width * height];
        final int streak = 48;
        double[] noise = new double[width + streak];

        for (int y = 0; y < height; y ++)
        {
            double share = height > 1 ? 1. * y / (height - 1) : 0;
            double red = PANEL_TOP.getRed() + (PANEL_BOTTOM.getRed() - PANEL_TOP.getRed()) * share;
            double green = PANEL_TOP.getGreen() + (PANEL_BOTTOM.getGreen() - PANEL_TOP.getGreen()) * share;
            double blue = PANEL_TOP.getBlue() + (PANEL_BOTTOM.getBlue() - PANEL_TOP.getBlue()) * share;
            double row = (random.nextDouble() - 0.5) * 5;
            double sum = 0;

            for (int x = 0; x < noise.length; x ++)
            {
                noise[x] = random.nextDouble() - 0.5;
                if (x < streak)
                    sum += noise[x];
            }

            for (int x = 0; x < width; x ++)
            {
                double value = row + sum / streak * 38 + (random.nextDouble() - 0.5) * 2.5;
                sum += noise[x + streak] - noise[x];

                int r = (int) Math.max(0, Math.min(255, Math.round(red + value)));
                int g = (int) Math.max(0, Math.min(255, Math.round(green + value)));
                int b = (int) Math.max(0, Math.min(255, Math.round(blue + value * 1.05)));

                pixels[y * width + x] = (r << 16) | (g << 8) | b;
            }
        }

        java.awt.image.BufferedImage image = new java.awt.image.BufferedImage(width, height, java.awt.image.BufferedImage.TYPE_INT_RGB);
        image.setRGB(0, 0, width, height, pixels, 0, width);

        Graphics2D g2 = image.createGraphics();
        g2.setPaint(new GradientPaint(0, 0, new Color(255, 255, 255, 20), 0, height * 0.45f, new Color(255, 255, 255, 0)));
        g2.fillRect(0, 0, width, height);
        g2.setColor(new Color(255, 255, 255, 46));
        g2.fillRect(0, 0, width, 1);
        g2.setColor(new Color(255, 255, 255, 16));
        g2.fillRect(0, 1, width, 1);
        g2.setColor(new Color(0, 0, 0, 70));
        g2.fillRect(0, height - 2, width, 1);
        g2.setColor(new Color(0, 0, 0, 150));
        g2.fillRect(0, height - 1, width, 1);

        g2.scale(density, density);
        setQuality(g2);
        g2.translate(this.offsetX, 0);
        g2.scale(this.scale, this.scale);

        paintMeter(g2, 192, 8, "L");
        paintMeter(g2, 362, 8, "R");

        g2.dispose();

        return this.plate = image;
    }

    /** Contributed by ro0tf1sh: soft phosphor glow around display and lit switch labels. */
    static private void glow(Graphics2D g2, String text, double x, double y)
    {
        Color color = g2.getColor();
        g2.setColor(new Color(color.getRed(), color.getGreen(), color.getBlue(), 34));

        for (double[] shift : new double[][] { { -1.1, 0 }, { 1.1, 0 }, { 0, -1.1 }, { 0, 1.1 }, { -0.8, -0.8 }, { 0.8, 0.8 }, { -0.8, 0.8 }, { 0.8, -0.8 } })
            g2.drawString(text, (float) (x + shift[0]), (float) (y + shift[1]));

        g2.setColor(color);
        g2.drawString(text, (float) x, (float) y);
    }

    static private Font font(int size, boolean bold)
    {
        return new Font(Font.SANS_SERIF, bold ? Font.BOLD : Font.PLAIN, size);
    }

    protected void label(Graphics2D g2, String text, double x, double y)
    {
        g2.setFont(font(9, true));
        g2.setColor(new Color(0, 0, 0, 120));
        g2.drawString(text, (float) x, (float) (y + 0.8));
        g2.setColor(TEXT_DIM);
        g2.drawString(text, (float) x, (float) y);
    }

    private void inset(Graphics2D g2, Shape shape, Color fill)
    {
        Rectangle2D bounds = shape.getBounds2D();

        g2.setStroke(new BasicStroke(1.4f));
        g2.setColor(new Color(255, 255, 255, 34));
        g2.draw(java.awt.geom.AffineTransform.getTranslateInstance(0, 1.1).createTransformedShape(shape));

        g2.setColor(fill);
        g2.fill(shape);

        Shape oldClip = g2.getClip();
        g2.clip(shape);
        g2.setPaint(new GradientPaint(0, (float) bounds.getMinY(), new Color(0, 0, 0, 150), 0, (float) (bounds.getMinY() + 6), new Color(0, 0, 0, 0)));
        g2.fill(shape);
        g2.setClip(oldClip);

        g2.setStroke(new BasicStroke(1.2f));
        g2.setColor(new Color(0, 0, 0, 200));
        g2.draw(shape);
    }

    private void paintCounter(Graphics2D g2, double x, double y)
    {
        label(g2, "COUNTER", x, y + 9);

        double wheelWidth = WHEEL_WIDTH, wheelHeight = WHEEL_HEIGHT, top = y + 16;

        inset(g2, new RoundRectangle2D.Double(x - 3, top - 3, 3 * wheelWidth + 10, wheelHeight + 6, 6, 6), KEY_DARK);

        Shape oldClip = g2.getClip();

        for (int i = 0; i < 3; i ++)
        {
            Rectangle2D wheel = new Rectangle2D.Double(x + 2 + i * wheelWidth, top, wheelWidth - 2, wheelHeight);

            g2.setClip(oldClip);
            g2.clip(wheel);
            g2.setPaint(new GradientPaint(0, (float) top, new Color(0x8f8a78), 0, (float) (top + wheelHeight / 2), new Color(0xf7f2e2), true));
            g2.fill(wheel);
        }

        g2.setClip(oldClip);

        // Reset key
        Shape key = new Ellipse2D.Double(x + 3 * wheelWidth + 18, top + 6, 26, 26);
        double knobX = x + 3 * wheelWidth + 31, knobY = top + 19;

        g2.setColor(new Color(0, 0, 0, 110));
        g2.fill(new Ellipse2D.Double(knobX - 13.5, knobY - 11.5, 28, 28));
        g2.setPaint(new GradientPaint(0, (float) (top + 6), new Color(0x777a82), 0, (float) (top + 32), new Color(0x1d1e21)));
        g2.fill(key);
        g2.setPaint(new java.awt.RadialGradientPaint(new java.awt.geom.Point2D.Double(knobX - 3, knobY - 4), 15f,
                new float[] { 0f, 1f }, new Color[] { new Color(0x62656d), new Color(0x2b2c31) }));
        g2.fill(new Ellipse2D.Double(knobX - 10.5, knobY - 10.5, 21, 21));
        g2.setColor(KEY_DARK);
        g2.setStroke(new BasicStroke(1.2f));
        g2.draw(key);
        label(g2, "RESET", x + 3 * wheelWidth + 14, top + 46);

        this.hits.add(new Hit(key, "Counter reset: sets the counter to 000 at this place of the tape", new Runnable()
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

        label(g2, "TIME", x, y + 98);
        label(g2, "REMAINING", x + 66, y + 98);
    }

    static final private double WHEEL_WIDTH = 26, WHEEL_HEIGHT = 38;
    static final private Color WHEEL_DIGIT = new Color(0x1a1a1a), WHEEL_LAST_DIGIT = new Color(0xb32025);
    static final private Font WHEEL_FONT = font(28, true), TIME_FONT = new Font(Font.MONOSPACED, Font.BOLD, 15);

    /** What moves at the counter: the digits on the wheels and the time. */
    private void paintCounterMoving(Graphics2D g2, double x, double y)
    {
        double value = getCounter();
        int whole = (int) Math.floor(value);
        double roll = value - whole;
        int[] digits = { whole / 100 % 10, whole / 10 % 10, whole % 10 };
        double[] rolls = { digits[1] == 9 && digits[2] == 9 ? roll : 0, digits[2] == 9 ? roll : 0, roll };

        double wheelWidth = WHEEL_WIDTH, wheelHeight = WHEEL_HEIGHT, top = y + 16;

        Shape oldClip = g2.getClip();
        g2.setFont(WHEEL_FONT);
        FontMetrics metrics = g2.getFontMetrics();

        for (int i = 0; i < 3; i ++)
        {
            Rectangle2D wheel = new Rectangle2D.Double(x + 2 + i * wheelWidth, top, wheelWidth - 2, wheelHeight);

            g2.setClip(oldClip);
            g2.clip(wheel);
            g2.setColor(i == 2 ? WHEEL_LAST_DIGIT : WHEEL_DIGIT);

            for (int step = 0; step < (rolls[i] > 0 ? 2 : 1); step ++)
            {
                String digit = String.valueOf((digits[i] + step) % 10);
                double baseline = top + wheelHeight / 2 + metrics.getAscent() * 0.36 + (step - rolls[i]) * wheelHeight;
                g2.drawString(digit, (float) (wheel.getCenterX() - metrics.stringWidth(digit) / 2.), (float) baseline);
            }
        }

        g2.setClip(oldClip);

        CassetteSide side = getSide();
        double remaining = side != null ? Math.max(0, side.getDurationSeconds() - side.getPositionSeconds()) : 0;
        double position = side != null ? side.getPositionSeconds() + getTakeSeconds() : 0;

        g2.setFont(TIME_FONT);
        g2.setColor(AMBER);
        g2.drawString(time(position), (float) x, (float) (y + 84));
        g2.setColor(TEXT);
        g2.drawString("-" + time(remaining), (float) (x + 66), (float) (y + 84));
    }

    static public String time(double seconds)
    {
        int whole = (int) Math.floor(seconds + 1e-6);

        return String.format("%02d:%02d", whole / 60, whole % 60);
    }

    static final private double METER_WIDTH = 160, METER_HEIGHT = 116, METER_RADIUS = 118, METER_SWEEP = Math.toRadians(32);
    static final private double METER_FULL_SCALE = Math.pow(10, 3. / 20);
    static final private Color PEAK_GLOW = new Color(229, 72, 77, 70), PEAK_SHINE = new Color(255, 255, 255, 170), PEAK_SHINE_OFF = new Color(255, 255, 255, 50);
    static final private Color NEEDLE_COVER = new Color(0x1b1b1d), NEEDLE_COVER_EDGE = new Color(255, 255, 255, 26);
    static final private double NEEDLE_COVER_HEIGHT = 9;
    static final private BasicStroke NEEDLE_STROKE_BUTT = new BasicStroke(1.6f, BasicStroke.CAP_BUTT, BasicStroke.JOIN_ROUND);
    static final private Color PEAK_OFF = new Color(0x7a1f22), NEEDLE = new Color(0x101010), NEEDLE_SHADOW = new Color(0, 0, 0, 50);
    static final private BasicStroke NEEDLE_SHADOW_STROKE = new BasicStroke(2.2f);

    private void paintMeter(Graphics2D g2, double x, double y, String name)
    {
        double width = METER_WIDTH, height = METER_HEIGHT;
        Shape face = new RoundRectangle2D.Double(x, y, width, height, 8, 8);

        inset(g2, new RoundRectangle2D.Double(x - 3, y - 3, width + 6, height + 6, 10, 10), KEY_DARK);
        g2.setPaint(new GradientPaint(0, (float) y, FACE_TOP, 0, (float) (y + height), FACE_BOTTOM));
        g2.fill(face);

        Shape oldClip = g2.getClip();

        g2.clip(face);

        // Warm backlight lamp from below + bezel shadows around top and sides
        g2.setPaint(new java.awt.RadialGradientPaint(new java.awt.geom.Point2D.Double(x + width / 2, y + height + 10), (float) (width * 0.75),
                new float[] { 0f, 1f }, new Color[] { new Color(255, 250, 225, 105), new Color(255, 250, 225, 0) }));
        g2.fill(face);
        g2.setPaint(new GradientPaint(0, (float) y, new Color(60, 40, 0, 70), 0, (float) (y + 12), new Color(60, 40, 0, 0)));
        g2.fill(face);
        g2.setPaint(new GradientPaint((float) x, 0, new Color(60, 40, 0, 40), (float) (x + 14), 0, new Color(60, 40, 0, 0)));
        g2.fill(face);
        g2.setPaint(new GradientPaint((float) (x + width), 0, new Color(60, 40, 0, 40), (float) (x + width - 14), 0, new Color(60, 40, 0, 0)));
        g2.fill(face);

        // The needle turns around a point below the face
        double pivotX = x + width / 2, pivotY = y + height + 30, radius = METER_RADIUS;
        double sweep = METER_SWEEP;
        double fullScale = METER_FULL_SCALE;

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

        // Diagonal glass reflection across the VU face
        Path2D glass = new Path2D.Double();
        glass.moveTo(x, y);
        glass.lineTo(x + width * 0.62, y);
        glass.lineTo(x + width * 0.30, y + height);
        glass.lineTo(x, y + height);
        glass.closePath();
        g2.setPaint(new GradientPaint((float) x, (float) y, new Color(255, 255, 255, 70),
                (float) (x + width * 0.45), (float) (y + height * 0.5), new Color(255, 255, 255, 0)));
        g2.fill(glass);

        // Needle pivot cover + dark unlit peak lens (baked into plate)
        g2.setColor(NEEDLE_COVER);
        g2.fill(new RoundRectangle2D.Double(pivotX - 27, y + height - NEEDLE_COVER_HEIGHT, 54, NEEDLE_COVER_HEIGHT + 12, 12, 12));
        g2.setColor(NEEDLE_COVER_EDGE);
        g2.fill(new Rectangle2D.Double(pivotX - 21, y + height - NEEDLE_COVER_HEIGHT + 1, 42, 1));
        g2.setColor(PEAK_OFF);
        g2.fill(new Ellipse2D.Double(x + width - 18, y + height - 18, 9, 9));
        g2.setColor(PEAK_SHINE_OFF);
        g2.fill(new Ellipse2D.Double(x + width - 16.2, y + height - 16.4, 3.2, 2.6));

        g2.setClip(oldClip);
    }

    /** What moves at a meter: the peak lamp (when lit) and the needle emerging from its pivot cover. */
    private void paintMeterMoving(Graphics2D g2, double x, double y, int channel)
    {
        double width = METER_WIDTH, height = METER_HEIGHT;
        double pivotX = x + width / 2, pivotY = y + height + 30, radius = METER_RADIUS;

        Shape oldClip = g2.getClip();
        g2.clip(new RoundRectangle2D.Double(x, y, width, height, 8, 8));

        boolean peak = System.nanoTime() < this.peakUntil[channel];

        if (peak)
        {
            g2.setColor(PEAK_GLOW);
            g2.fill(new Ellipse2D.Double(x + width - 22, y + height - 22, 17, 17));
            g2.setColor(RED);
            g2.fill(new Ellipse2D.Double(x + width - 18, y + height - 18, 9, 9));
            g2.setColor(PEAK_SHINE);
            g2.fill(new Ellipse2D.Double(x + width - 16.2, y + height - 16.4, 3.2, 2.6));
        }

        double position = Math.min(1.06, this.needle[channel] / METER_FULL_SCALE);
        double angle = -METER_SWEEP + 2 * METER_SWEEP * position;
        double sin = Math.sin(angle), cos = Math.cos(angle);
        double start = (30 + NEEDLE_COVER_HEIGHT) / cos, end = radius + 6;

        g2.setColor(NEEDLE_SHADOW);
        g2.setStroke(NEEDLE_SHADOW_STROKE);
        g2.draw(new Line2D.Double(pivotX + 2 + sin * (start + 2 / cos), pivotY + 2 - cos * (start + 2 / cos), pivotX + 2 + sin * end, pivotY + 2 - cos * end));
        g2.setColor(NEEDLE);
        g2.setStroke(NEEDLE_STROKE_BUTT);
        g2.draw(new Line2D.Double(pivotX + sin * start, pivotY - cos * start, pivotX + sin * end, pivotY - cos * end));

        g2.setClip(oldClip);
    }

    /** The title under the head, with phosphor glow, fine scanlines and glass reflection. */
    private void paintDisplay(Graphics2D g2, double x, double y, double width, double height)
    {
        inset(g2, new RoundRectangle2D.Double(x, y, width, height, 6, 6), new Color(0x0c0f0c));

        Shape glassShape = new RoundRectangle2D.Double(x, y, width, height, 6, 6);
        Shape displayClip = g2.getClip();

        try
        {
            g2.clip(glassShape);
            this.paintDisplayText(g2, x, y, width, height);

            g2.setColor(new Color(0, 0, 0, 46));
            for (double line = y + 1; line < y + height; line += 2)
                g2.fill(new Rectangle2D.Double(x, line, width, 0.7));

            g2.setPaint(new GradientPaint(0, (float) y, new Color(255, 255, 255, 26), 0, (float) (y + height * 0.55), new Color(255, 255, 255, 0)));
            g2.fill(new RoundRectangle2D.Double(x + 1, y + 1, width - 2, height * 0.5, 6, 6));
        }
        finally
        {
            g2.setClip(displayClip);
        }
    }

    private void paintDisplayText(Graphics2D g2, double x, double y, double width, double height)
    {
        Cassette cassette = this.libraryDataModel.getCurrentCassette();

        if (cassette == null)
            return;

        if (isRecording())
        {
            g2.setFont(new Font(Font.MONOSPACED, Font.BOLD, 14));
            g2.setColor(RED);

            String place = "REC " + cassette.getCurrentSide();

            glow(g2, place, x + 10, y + height / 2 + 5);

            double left = x + 10 + g2.getFontMetrics().stringWidth(place) + 14;

            g2.setFont(font(14, true));
            g2.setColor(new Color(0xffd27a));
            glow(g2, fit(g2.getFontMetrics(), time(this.recorder.getSeconds()) + "   " + this.recorder.getSourceName(), x + width - 10 - left), left, y + height / 2 + 5);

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
        glow(g2, place, x + 10, y + height / 2 + 5);

        double left = x + 10 + g2.getFontMetrics().stringWidth(place) + 14;

        g2.setFont(font(14, true));
        g2.setColor(new Color(0xffd27a));
        glow(g2, fit(g2.getFontMetrics(), text, x + width - 10 - left), left, y + height / 2 + 5);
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

    /** Physical vintage hi-fi vertical volume fader on the right side of the deck panel. */
    private void paintVolumeFader(Graphics2D g2, double x, double y, double width, double height)
    {
        int gain = this.playerDataModel.getMasterGain();
        boolean available = gain >= 0;
        int pct = available ? Math.max(0, Math.min(100, gain)) : 100;

        // Recessed brushed-metal fader well
        Shape housing = new RoundRectangle2D.Double(x, y, width, height, 6, 6);
        g2.setPaint(new GradientPaint(0, (float) y, new Color(0x23252a), 0, (float) (y + height), new Color(0x16171a)));
        g2.fill(housing);
        g2.setStroke(new BasicStroke(1.1f));
        g2.setColor(new Color(0, 0, 0, 175));
        g2.draw(housing);
        g2.setColor(new Color(255, 255, 255, 20));
        g2.draw(new Line2D.Double(x + 4, y + height - 0.8, x + width - 4, y + height - 0.8));

        // Top label "VOL"
        g2.setFont(font(9, true));
        g2.setColor(TEXT_DIM);
        FontMetrics lblFm = g2.getFontMetrics();
        g2.drawString("VOLUME", (float) (x + (width - lblFm.stringWidth("VOLUME")) / 2.0), (float) (y + 11));

        double cx = x + width / 2.0 + 3.0;
        double slotW = 6.0;
        double trackH = VOL_TRACK_BOT - VOL_TRACK_TOP;
        double thumbY = VOL_TRACK_BOT - trackH * (pct / 100.0);

        // Classic hi-fi scale markings (0..10) on left & fine ticks on right
        g2.setFont(font(7, true));
        for (int i = 0; i <= 10; i++)
        {
            double ty = VOL_TRACK_BOT - trackH * (i / 10.0);
            boolean major = (i == 0 || i == 5 || i == 10);
            g2.setStroke(new BasicStroke(major ? 1.2f : 0.8f));
            g2.setColor(i >= 8 ? new Color(0xd68c24) : new Color(0x6b6e76));
            double tickLen = major ? 6.0 : 3.5;
            g2.draw(new Line2D.Double(cx - 12 - tickLen, ty, cx - 12, ty));
            g2.draw(new Line2D.Double(cx + 12, ty, cx + 12 + tickLen, ty));

            if (major)
            {
                String num = String.valueOf(i);
                FontMetrics nfm = g2.getFontMetrics();
                g2.setColor(TEXT_DIM);
                g2.drawString(num, (float) (x + 3.5 + (9 - nfm.stringWidth(num)) * 0.5), (float) (ty + 2.5));
            }
        }

        // Deep recessed vertical fader slot
        Shape slot = new RoundRectangle2D.Double(cx - slotW / 2.0, VOL_TRACK_TOP - 2, slotW, trackH + 4, 4, 4);
        g2.setColor(new Color(0x0b0c0e));
        g2.fill(slot);
        g2.setStroke(new BasicStroke(1f));
        g2.setColor(new Color(255, 255, 255, 22));
        g2.draw(new Line2D.Double(cx + slotW / 2.0 + 0.5, VOL_TRACK_TOP, cx + slotW / 2.0 + 0.5, VOL_TRACK_BOT));

        // Subtle glowing level fill inside slot below the knob
        if (available && pct > 0)
        {
            double fillH = VOL_TRACK_BOT - thumbY;
            if (fillH > 0.5)
            {
                g2.setPaint(new GradientPaint(0, (float) VOL_TRACK_TOP, AMBER, 0, (float) VOL_TRACK_BOT, new Color(0x4f8f58)));
                g2.fill(new RoundRectangle2D.Double(cx - 1.8, thumbY, 3.6, fillH + 1, 2, 2));
            }
        }

        // Sculpted 3D brushed-aluminum physical fader cap (knob)
        double knobW = 26.0, knobH = 14.0;
        double kx = cx - knobW / 2.0;
        double ky = thumbY - knobH / 2.0;

        // Cast shadow below knob
        g2.setColor(new Color(0, 0, 0, 125));
        g2.fill(new RoundRectangle2D.Double(kx + 1.2, ky + 2.4, knobW, knobH, 3.5, 3.5));

        // Concave brushed metallic body (bright upper bevel -> darker center groove -> lower lip)
        Shape knob = new RoundRectangle2D.Double(kx, ky, knobW, knobH, 3, 3);
        g2.setPaint(new java.awt.LinearGradientPaint(
                0f, (float) ky, 0f, (float) (ky + knobH),
                new float[] { 0f, 0.22f, 0.50f, 0.78f, 1f },
                available
                        ? new Color[] { new Color(0x9ca0a8), new Color(0x636770), new Color(0x3a3d44), new Color(0x5d616a), new Color(0x282a30) }
                        : new Color[] { new Color(0x56585e), new Color(0x414348), new Color(0x2e3034), new Color(0x3e4046), new Color(0x222428) }));
        g2.fill(knob);

        // Crisp metallic border + top specular edge
        g2.setStroke(new BasicStroke(1.0f));
        g2.setColor(new Color(0x111215));
        g2.draw(knob);
        g2.setColor(new Color(255, 255, 255, available ? 110 : 40));
        g2.draw(new Line2D.Double(kx + 2, ky + 1.0, kx + knobW - 2, ky + 1.0));

        // Center tactile indicator notch line across the knob
        g2.setStroke(new BasicStroke(1.6f));
        g2.setColor(!available ? TEXT_DIM : (pct == 0 ? RED : AMBER));
        g2.draw(new Line2D.Double(kx + 3.5, thumbY, kx + knobW - 3.5, thumbY));

        // Bottom numeric readout (percentage or MUTE)
        String readout = !available ? "N/A" : (pct == 0 ? "MUTE" : pct + "%");
        g2.setFont(new Font(Font.MONOSPACED, Font.BOLD, 10));
        g2.setColor(!available ? TEXT_DIM : (pct == 0 ? RED : AMBER));
        FontMetrics rfm = g2.getFontMetrics();
        g2.drawString(readout, (float) (x + (width - rfm.stringWidth(readout)) / 2.0), (float) (y + height - 3));

        // Register tooltip hit area (drag & mouse-wheel handled directly by DeckPanel listeners)
        String tip = available
                ? "Volume: drag the fader or scroll the mouse wheel"
                : "Error: master volume adjustment is not available.";
        this.hits.add(new Hit(housing, tip, null));
    }

    /** Integrated lower row of 7 physical brushed-metal cassette deck transport keys. */
    private void paintTransportBar(Graphics2D g2)
    {
        // Horizontal brushed-metal seam divider between instrumentation bay and transport keys
        g2.setStroke(new BasicStroke(1.0f));
        g2.setColor(new Color(0, 0, 0, 140));
        g2.draw(new Line2D.Double(14, 130.5, REF_WIDTH - 14, 130.5));
        g2.setColor(new Color(255, 255, 255, 22));
        g2.draw(new Line2D.Double(14, 131.5, REF_WIDTH - 14, 131.5));

        // Deep recessed dark metal bay housing the 7 piano keys
        Shape bay = new RoundRectangle2D.Double(TRANS_X, TRANS_Y, TRANS_W, TRANS_H, 7, 7);
        g2.setColor(new Color(0x0f1013));
        g2.fill(bay);
        g2.setStroke(new BasicStroke(1.2f));
        g2.setColor(new Color(0, 0, 0, 210));
        g2.draw(bay);
        g2.setColor(new Color(255, 255, 255, 24));
        g2.draw(new Line2D.Double(TRANS_X + 6, TRANS_Y + TRANS_H + 0.6, TRANS_X + TRANS_W - 6, TRANS_Y + TRANS_H + 0.6));

        for (TransportKey tk : TransportKey.values())
            paintTransportKey(g2, tk);
    }

    private void paintTransportKey(Graphics2D g2, TransportKey tk)
    {
        Rectangle2D r = getTransportKeyRect(tk);
        double x = r.getX(), y = r.getY(), w = r.getWidth(), h = r.getHeight();

        boolean latched = switch (tk)
        {
            case RWND -> this.latchedStatus == Status.RWND;
            case PLAY -> this.latchedStatus == Status.PLAY;
            case FFWD -> this.latchedStatus == Status.FFWD;
            case PAUSE -> this.paused;
            default -> false;
        };
        boolean pressed = latched || (this.pressedMomentaryKey == tk);
        boolean hovered = (this.hoveredTransportKey == tk);

        // Mechanical depression shift when pressed/latched
        double sink = pressed ? 2.2 : 0.0;
        double ky = y + sink;
        double kh = h - (pressed ? 2.2 : 4.2);

        // Raised front 3D bevel skirt underneath unpressed keys
        if (!pressed)
        {
            Shape skirt = new RoundRectangle2D.Double(x, y + 3.5, w, h - 3.5, 5, 5);
            g2.setPaint(new GradientPaint(0, (float) (y + h - 6), new Color(0x1e2026), 0, (float) (y + h), new Color(0x0c0d10)));
            g2.fill(skirt);
        }

        // Main brushed-metal key face
        Shape face = new RoundRectangle2D.Double(x, ky, w, kh, 5, 5);
        if (pressed)
        {
            g2.setPaint(new LinearGradientPaint(
                    0f, (float) ky, 0f, (float) (ky + kh),
                    new float[] { 0f, 0.18f, 0.85f, 1f },
                    new Color[] { new Color(0x1b1d22), new Color(0x282b31), new Color(0x212329), new Color(0x181a1f) }));
        }
        else if (hovered)
        {
            g2.setPaint(new LinearGradientPaint(
                    0f, (float) ky, 0f, (float) (ky + kh),
                    new float[] { 0f, 0.14f, 0.82f, 1f },
                    new Color[] { new Color(0x5b5f6a), new Color(0x454851), new Color(0x33363d), new Color(0x27292f) }));
        }
        else
        {
            g2.setPaint(new LinearGradientPaint(
                    0f, (float) ky, 0f, (float) (ky + kh),
                    new float[] { 0f, 0.14f, 0.82f, 1f },
                    new Color[] { new Color(0x4d5059), new Color(0x3b3e46), new Color(0x2c2e35), new Color(0x22242a) }));
        }
        g2.fill(face);

        // Key border & specular top chamfer
        g2.setStroke(new BasicStroke(1.1f));
        g2.setColor(new Color(0x0d0e11));
        g2.draw(face);
        g2.setColor(new Color(255, 255, 255, pressed ? 16 : (hovered ? 64 : 44)));
        g2.draw(new Line2D.Double(x + 3.5, ky + 1.1, x + w - 3.5, ky + 1.1));

        // Top LED indicator bar for latched/active keys
        Color ledColor = (tk == TransportKey.PLAY) ? GREEN : AMBER;
        if (latched)
        {
            double ledW = Math.min(34.0, w * 0.34);
            double ledX = x + (w - ledW) / 2.0;
            double ledY = ky + 4.5;
            g2.setColor(new Color(ledColor.getRed(), ledColor.getGreen(), ledColor.getBlue(), 55));
            g2.fill(new RoundRectangle2D.Double(ledX - 3, ledY - 2, ledW + 6, 7, 4, 4));
            g2.setColor(ledColor);
            g2.fill(new RoundRectangle2D.Double(ledX, ledY, ledW, 2.8, 2, 2));
        }
        else if (tk == TransportKey.PLAY || tk == TransportKey.RWND || tk == TransportKey.FFWD || tk == TransportKey.PAUSE)
        {
            // Dark unlit LED lens slot for physical authenticity
            double ledW = Math.min(34.0, w * 0.34);
            double ledX = x + (w - ledW) / 2.0;
            double ledY = ky + 4.5;
            g2.setColor(new Color(0x16181c));
            g2.fill(new RoundRectangle2D.Double(ledX, ledY, ledW, 2.6, 2, 2));
        }

        // Crisp vector transport glyph + label
        Color glyphColor = latched ? ledColor : (pressed ? Color.WHITE : (hovered ? new Color(0xf0f2f5) : new Color(0xd0d4dc)));
        double cx = x + w / 2.0;
        double iconCy = ky + kh * 0.44 + (latched ? 1.5 : 0.5);
        paintTransportGlyph(g2, tk, cx, iconCy, glyphColor);

        String caption = switch (tk)
        {
            case EJECT -> "EJECT";
            case STOP -> "STOP";
            case RWND -> "REW";
            case PLAY -> "PLAY";
            case FFWD -> "FFWD";
            case PAUSE -> "PAUSE";
            case REVERSE -> "REVERSE";
        };
        g2.setFont(font(8, true));
        FontMetrics fm = g2.getFontMetrics();
        g2.setColor(latched ? ledColor : (hovered ? new Color(0xd0d4dc) : TEXT_DIM));
        g2.drawString(caption, (float) (cx - fm.stringWidth(caption) / 2.0), (float) (ky + kh - 4.5));

        // Register tooltip hit
        String tip = switch (tk)
        {
            case EJECT -> "EJECT - Go to library";
            case STOP -> "STOP";
            case RWND -> "RWND";
            case PLAY -> "PLAY";
            case FFWD -> "FFWD";
            case PAUSE -> "PAUSE";
            case REVERSE -> "REVERSE";
        };
        this.hits.add(new Hit(r, tip, null));
    }

    private static void paintTransportGlyph(Graphics2D g2, TransportKey tk, double cx, double cy, Color color)
    {
        g2.setColor(color);
        switch (tk)
        {
            case EJECT ->
            {
                Path2D tri = new Path2D.Double();
                tri.moveTo(cx, cy - 7.5);
                tri.lineTo(cx + 8.5, cy + 1.5);
                tri.lineTo(cx - 8.5, cy + 1.5);
                tri.closePath();
                g2.fill(tri);
                g2.fill(new RoundRectangle2D.Double(cx - 8.5, cy + 4.0, 17.0, 3.0, 1.5, 1.5));
            }
            case STOP ->
            {
                g2.fill(new RoundRectangle2D.Double(cx - 6.5, cy - 6.5, 13.0, 13.0, 2.0, 2.0));
            }
            case RWND ->
            {
                for (int i = 0; i < 2; i++)
                {
                    double tip = cx - 9.5 + i * 9.5;
                    Path2D tri = new Path2D.Double();
                    tri.moveTo(tip, cy);
                    tri.lineTo(tip + 9.5, cy - 6.5);
                    tri.lineTo(tip + 9.5, cy + 6.5);
                    tri.closePath();
                    g2.fill(tri);
                }
            }
            case PLAY ->
            {
                Path2D tri = new Path2D.Double();
                tri.moveTo(cx + 8.5, cy);
                tri.lineTo(cx - 6.5, cy - 7.8);
                tri.lineTo(cx - 6.5, cy + 7.8);
                tri.closePath();
                g2.fill(tri);
            }
            case FFWD ->
            {
                for (int i = 0; i < 2; i++)
                {
                    double tip = cx + 9.5 - i * 9.5;
                    Path2D tri = new Path2D.Double();
                    tri.moveTo(tip, cy);
                    tri.lineTo(tip - 9.5, cy - 6.5);
                    tri.lineTo(tip - 9.5, cy + 6.5);
                    tri.closePath();
                    g2.fill(tri);
                }
            }
            case PAUSE ->
            {
                g2.fill(new RoundRectangle2D.Double(cx - 6.5, cy - 6.8, 4.6, 13.6, 1.5, 1.5));
                g2.fill(new RoundRectangle2D.Double(cx + 1.9, cy - 6.8, 4.6, 13.6, 1.5, 1.5));
            }
            case REVERSE ->
            {
                g2.setStroke(new BasicStroke(2.0f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
                // Upper right-pointing arrow
                g2.draw(new Line2D.Double(cx - 8.5, cy - 3.2, cx + 6.5, cy - 3.2));
                Path2D topHead = new Path2D.Double();
                topHead.moveTo(cx + 9.5, cy - 3.2);
                topHead.lineTo(cx + 4.0, cy - 7.0);
                topHead.lineTo(cx + 4.0, cy + 0.6);
                topHead.closePath();
                g2.fill(topHead);

                // Lower left-pointing arrow
                g2.draw(new Line2D.Double(cx + 8.5, cy + 3.4, cx - 6.5, cy + 3.4));
                Path2D botHead = new Path2D.Double();
                botHead.moveTo(cx - 9.5, cy + 3.4);
                botHead.lineTo(cx - 4.0, cy - 0.4);
                botHead.lineTo(cx - 4.0, cy + 7.2);
                botHead.closePath();
                g2.fill(botHead);
            }
        }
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

    /** A key of the panel. A lit key shows its label in glowing amber. "<<" and ">>" are drawn as arrows. */
    protected void key(Graphics2D g2, double x, double y, double width, double height, String text, boolean lit, boolean enabled, String tip, Runnable action)
    {
        Shape shape = new RoundRectangle2D.Double(x, y, width, height, 5, 5);

        g2.setColor(new Color(0, 0, 0, 90));
        g2.fill(new RoundRectangle2D.Double(x - 0.8, y - 0.2, width + 1.6, height + 2.2, 6, 6));

        g2.setPaint(new GradientPaint(0, (float) y, lit ? new Color(0x554c38) : new Color(0x45474e), 0, (float) (y + height), lit ? new Color(0x262214) : new Color(0x1f2023)));
        g2.fill(shape);

        if (lit)
        {
            g2.setPaint(new java.awt.RadialGradientPaint(new java.awt.geom.Point2D.Double(x + width / 2, y + height / 2), (float) Math.max(8, width * 0.6),
                    new float[] { 0f, 1f }, new Color[] { new Color(255, 176, 0, 50), new Color(255, 176, 0, 0) }));
            g2.fill(shape);
        }

        g2.setStroke(new BasicStroke(1.1f));
        g2.setColor(KEY_DARK);
        g2.draw(shape);
        g2.setStroke(new BasicStroke(1f));
        g2.setColor(new Color(255, 255, 255, 44));
        g2.draw(new Line2D.Double(x + 3, y + 1.2, x + width - 3, y + 1.2));
        g2.setColor(new Color(0, 0, 0, 70));
        g2.draw(new Line2D.Double(x + 3, y + height - 1.2, x + width - 3, y + height - 1.2));

        Color color = !enabled ? new Color(0x55575d) : lit ? AMBER : TEXT;

        g2.setColor(color);

        if (text.equals("<<") || text.equals(">>"))
        {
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
            double textX = x + (width - metrics.stringWidth(text)) / 2., textY = y + height / 2 + metrics.getAscent() * 0.36;

            if (lit && enabled)
                glow(g2, text, textX, textY);
            else
                g2.drawString(text, (float) textX, (float) textY);
        }

        this.hits.add(new Hit(shape, tip, enabled ? action : null));
    }

    /** A small glass-lens indicator lamp. */
    protected void lamp(Graphics2D g2, double x, double y, Color color, boolean on)
    {
        if (on)
        {
            g2.setPaint(new java.awt.RadialGradientPaint(new java.awt.geom.Point2D.Double(x + 4, y + 4), 9f,
                    new float[] { 0.3f, 1f }, new Color[] { new Color(color.getRed(), color.getGreen(), color.getBlue(), 110), new Color(color.getRed(), color.getGreen(), color.getBlue(), 0) }));
            g2.fill(new Ellipse2D.Double(x - 5, y - 5, 18, 18));
        }

        g2.setColor(new Color(0, 0, 0, 190));
        g2.fill(new Ellipse2D.Double(x - 1, y - 1, 10, 10));

        Color dark = new Color(color.getRed() / 4, color.getGreen() / 4, color.getBlue() / 4);
        Color bright = new Color((color.getRed() + 255) / 2, (color.getGreen() + 255) / 2, (color.getBlue() + 255) / 2);

        g2.setPaint(new java.awt.RadialGradientPaint(new java.awt.geom.Point2D.Double(x + 3.2, y + 3), 6f,
                new float[] { 0f, 1f }, on ? new Color[] { bright, color } : new Color[] { dark.brighter(), dark }));
        g2.fill(new Ellipse2D.Double(x, y, 8, 8));
        g2.setColor(new Color(255, 255, 255, on ? 150 : 50));
        g2.fill(new Ellipse2D.Double(x + 1.8, y + 1.5, 2.6, 2));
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
