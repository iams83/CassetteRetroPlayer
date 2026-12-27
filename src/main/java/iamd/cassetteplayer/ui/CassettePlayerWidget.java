package iamd.cassetteplayer.ui;

import java.awt.BorderLayout;
import java.awt.Dimension;
import java.awt.Graphics2D;
import java.awt.event.ActionEvent;
import java.awt.event.ActionListener;
import java.awt.event.ComponentAdapter;
import java.awt.event.ComponentEvent;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.event.MouseWheelEvent;
import java.awt.event.MouseWheelListener;
import java.awt.geom.AffineTransform;
import java.awt.geom.Rectangle2D;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.util.ArrayList;

import javax.imageio.ImageIO;
import javax.swing.Timer;
import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel.Status;
import iamd.cassetteplayer.CassettePainter;
import iamd.cassetteplayer.Main;
import iamd.ui.GraphicsPanel;

@SuppressWarnings("serial")
public class CassettePlayerWidget extends GraphicsPanel
{
    public interface Listener
    {
        public void autoStop();
        
        public void onCassetteClicked(MouseEvent e);
    }
    
    final private ArrayList<Listener> listeners = new ArrayList<Listener>();

    public void addListener(Listener listener)
    {
        this.listeners.add(listener);
    }

    /** Contributed by ro0tf1sh: fractional rotation steps so 2.5 winding speed is smooth. */
    private double rotation;
    private java.util.function.BooleanSupplier recording = null;

    // True 3D 180-degree left-to-right flip animation state
    private static final long FLIP_DURATION_NS = 620_000_000L;
    private Cassette.Side flipOutgoingSide = null;
    private long flipStartNs = 0;
    private double flipProgress = -1;
    private Runnable flipOnComplete = null;
    private final Timer flipTimer;

    /** Contributed by ro0tf1sh: tells whether a take is being recorded, the reels turn then. */
    public void setRecording(java.util.function.BooleanSupplier recording) { this.recording = recording; }

    /** For tests: how far the reels have turned. */
    public double getRotation() { return this.rotation; }

    // Contributed by ro0tf1sh: the case with the track list lies on top of the deck
    private boolean caseShown = false;

    public boolean isCaseShown()
    {
        return this.caseShown;
    }

    public void setCaseShown(boolean caseShown)
    {
        this.caseShown = caseShown;

        this.repaint();
    }
    
    final private CassetteLibraryDataModel libraryDataModel;
    
    final private CassettePlayerDataModel cassettePlayerDataModel;

    private java.util.function.IntConsumer volumeWheelHandler = null;

    public void setVolumeWheelHandler(java.util.function.IntConsumer handler)
    {
        this.volumeWheelHandler = handler;
    }
    
    public CassettePlayerWidget(CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel cassettePlayerDataModel) throws IOException
    {
        super(PanelMovement.NO, Reverse.NO);
        
        this.setLayout(new BorderLayout());
        
        this.libraryDataModel = libraryDataModel;
        
        this.cassettePlayerDataModel = cassettePlayerDataModel;
        
        this.addMouseWheelListener(new MouseWheelListener()
        {
            @Override
            public void mouseWheelMoved(MouseWheelEvent e)
            {
                double rot = e.getPreciseWheelRotation();
                if (rot == 0)
                    return;
                int step = (int) Math.round(-3.0 * rot);
                if (step == 0)
                    step = rot < 0 ? 1 : -1;
                if (volumeWheelHandler != null)
                    volumeWheelHandler.accept(step);
            }
        });
        
        this.addMouseListener(new MouseAdapter()
        {
			// Contributed by ro0tf1sh: the context menu trigger arrives on press under Linux
			@Override
			public void mousePressed(MouseEvent e)
			{
				if (e.isPopupTrigger() && !caseShown)
				{
					for (Listener listener : CassettePlayerWidget.this.listeners)
						listener.onCassetteClicked(e);
				}
			}

			@Override
			public void mouseReleased(MouseEvent e) 
			{
				// Contributed by ro0tf1sh: a click puts the case away
				if (caseShown && !e.isPopupTrigger())
				{
					setCaseShown(false);
					return;
				}

				for (Listener listener : CassettePlayerWidget.this.listeners)
					listener.onCassetteClicked(e);
			}
		});
        
        this.addComponentListener(new ComponentAdapter()
        {
            @Override
            public void componentShown(ComponentEvent e)
            {
                this.componentResized(e);
            }
            
            @Override
            public void componentResized(ComponentEvent e)
            {
            	final int BORDER_SIZE_INV = 20;
            	
                CassettePlayerWidget.this.initializeBoundingBox(
                        new Rectangle2D.Double(
                        		-CassettePainter.CASSETTE_IMAGE_SIZE.width / BORDER_SIZE_INV, 
                                -CassettePainter.CASSETTE_IMAGE_SIZE.height / BORDER_SIZE_INV, 
                                (BORDER_SIZE_INV + 2) * CassettePainter.CASSETTE_IMAGE_SIZE.width / BORDER_SIZE_INV, 
                                (BORDER_SIZE_INV + 2) * CassettePainter.CASSETTE_IMAGE_SIZE.height / BORDER_SIZE_INV));

                if (libraryDataModel.getCurrentCassette() != null)
                    libraryDataModel.getCurrentCassette().invalidateCache();
            }
        });
        
        Timer timer = new Timer(30, new ActionListener()
        {
            @Override
            public void actionPerformed(ActionEvent e)
            {
                CassettePlayerWidget.this.tick();
            }
        });
        
        timer.setRepeats(true);
        timer.start();

        this.flipTimer = new Timer(16, new ActionListener()
        {
            @Override
            public void actionPerformed(ActionEvent e)
            {
                if (flipProgress < 0)
                {
                    flipTimer.stop();
                    return;
                }

                double t = (System.nanoTime() - flipStartNs) / (double) FLIP_DURATION_NS;

                if (t >= 1.0)
                {
                    Runnable done = flipOnComplete;
                    cancelFlip();
                    repaint();
                    if (done != null)
                        done.run();
                }
                else
                {
                    flipProgress = t;
                    repaint();
                }
            }
        });
        this.flipTimer.setRepeats(true);
    }

    public boolean isFlipping()
    {
        return this.flipProgress >= 0;
    }

    public void cancelFlip()
    {
        this.flipTimer.stop();
        this.flipProgress = -1;
        this.flipOutgoingSide = null;
        this.flipOnComplete = null;
    }

    /**
     * Starts a true 3D 180-degree left-to-right flip animation from {@code outgoingSide}
     * to the cassette's new current side.
     */
    public void startFlip(Cassette cassette, Cassette.Side outgoingSide, Runnable onComplete)
    {
        cancelFlip();

        if (cassette == null || outgoingSide == null || getWidth() <= 0 || getHeight() <= 0)
        {
            if (onComplete != null)
                onComplete.run();
            return;
        }

        this.flipOutgoingSide = outgoingSide;
        this.flipStartNs = System.nanoTime();
        this.flipProgress = 0.0;
        this.flipOnComplete = onComplete;
        this.flipTimer.start();
        repaint();
    }
    
    public void setCassete(Cassette cassette)
    {
        if (cassette == null)
            cancelFlip();

        if (this.libraryDataModel.getCurrentCassette() != null)
            this.libraryDataModel.getCurrentCassette().invalidateCache();
    }
    
    private int idleTicks = 0;
    private long shownAtWholePicture = Long.MIN_VALUE;

    protected void tick()
    {
        if (isFlipping())
            return;

        Cassette currentCassette = this.libraryDataModel.getCurrentCassette();
        
        if (currentCassette != null)
        {
            int currentFrame = currentCassette.getCurrentFrame();
            
            int frameCount = currentCassette.getTotalFrameCount();
            
            Status status = this.cassettePlayerDataModel.getStatus();
            
            double factor = 0;
            
            if (status == Status.PLAY)
                factor = 1;
            
            if (status == Status.RWND)
                factor = -2.5;
    
            if (status == Status.FFWD)
                factor = 2.5;
    
            if (currentFrame >= frameCount && factor > 0)
            {
                for (Listener listener : listeners)
                    listener.autoStop();
    
                factor = 0;
            }
            
            if (currentFrame == 0 && factor < 0)
            {
                for (Listener listener : listeners)
                    listener.autoStop();
    
                factor = 0;
            }
            
            // Contributed by ro0tf1sh: the tape runs while a take is recorded
            if (factor == 0 && status == Status.STOP && this.recording != null && this.recording.getAsBoolean())
                factor = 1;

            this.rotation += factor;

            // Contributed by ro0tf1sh: throttle idle repaints to ~0.5 Hz when nothing changes
            long shown = 31L * System.identityHashCode(currentCassette) + currentFrame
                    + ((long) currentCassette.getCurrentSide().ordinal() << 28)
                    + (this.caseShown ? 1L << 40 : 0)
                    + ((long) this.cassettePlayerDataModel.getMasterGain() << 44);
            boolean still = factor == 0 && shown == this.shownAtWholePicture;

            if (++ this.idleTicks >= (still ? 66 : 14))
            {
                this.idleTicks = 0;
                this.shownAtWholePicture = shown;
                repaint();
            }
            else if (factor != 0 && !this.caseShown && (Math.abs(factor) > 1 || this.idleTicks % 2 == 0))
            {
                repaint();
            }
        }
    }

    private java.awt.image.BufferedImage frame = null;

    /**
     * Renders a complete atomic off-screen frame before blitting to screen, preventing any
     * partial-clip or double-buffering flicker when DeckPanel repaints concurrently.
     */
    @Override
    public void paint(java.awt.Graphics g)
    {
        int width = this.getWidth(), height = this.getHeight();

        if (width <= 0 || height <= 0)
            return;

        if (this.frame == null || this.frame.getWidth() != width || this.frame.getHeight() != height)
            this.frame = new java.awt.image.BufferedImage(width, height, java.awt.image.BufferedImage.TYPE_INT_RGB);

        Graphics2D g2 = this.frame.createGraphics();

        try
        {
            g2.setClip(0, 0, width, height);

            g2.setRenderingHint(java.awt.RenderingHints.KEY_ANTIALIASING, java.awt.RenderingHints.VALUE_ANTIALIAS_ON);
            g2.setRenderingHint(java.awt.RenderingHints.KEY_INTERPOLATION, java.awt.RenderingHints.VALUE_INTERPOLATION_BILINEAR);
            g2.setRenderingHint(java.awt.RenderingHints.KEY_TEXT_ANTIALIASING, java.awt.RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
            g2.setRenderingHint(java.awt.RenderingHints.KEY_COLOR_RENDERING, java.awt.RenderingHints.VALUE_COLOR_RENDER_QUALITY);
            g2.setRenderingHint(java.awt.RenderingHints.KEY_STROKE_CONTROL, java.awt.RenderingHints.VALUE_STROKE_PURE);
            g2.setRenderingHint(java.awt.RenderingHints.KEY_RENDERING, java.awt.RenderingHints.VALUE_RENDER_QUALITY);

            this.paint(g2, this.getTransform(), this.getSize());
        }
        finally
        {
            g2.dispose();
        }

        g.drawImage(this.frame, 0, 0, null);
    }

    @Override
    protected void paint(Graphics2D g2, AffineTransform tx2, Dimension size)
    {
        RetroPainter.paintBackground(g2, size);
        
        Cassette currentCassette = this.libraryDataModel.getCurrentCassette();

        // Contributed by ro0tf1sh: no cassette in the deck (between eject and the shelf)
        if (currentCassette == null)
            return;

        if (isFlipping() && this.flipOutgoingSide != null)
        {
            currentCassette.paintFlip3D(g2, tx2, getSize(), this.flipOutgoingSide, this.flipProgress, (int) Math.floor(this.rotation));
        }
        else
        {
            currentCassette.paint(g2, getSize(), tx2, currentCassette.getCurrentSide(), (int) Math.floor(this.rotation));
        }

        if (this.caseShown)
            CassetteCasePainter.paint(g2, size, currentCassette);
    }
}
