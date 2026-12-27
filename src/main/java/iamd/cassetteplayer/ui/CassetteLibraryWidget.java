package iamd.cassetteplayer.ui;

import iamd.cassetteplayer.Texts;
import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.Graphics2D;
import java.awt.Point;
import java.awt.Shape;
import java.awt.event.ComponentAdapter;
import java.awt.event.ComponentEvent;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.awt.event.MouseMotionAdapter;
import java.awt.event.MouseWheelEvent;
import java.awt.event.MouseWheelListener;
import java.awt.geom.AffineTransform;
import java.awt.geom.Area;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.io.File;
import java.util.prefs.Preferences;

import javax.swing.SwingUtilities;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.Cassette.Side;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.CassettePainter;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;
import iamd.ui.GraphicsPanel;
import iamd.ui.ScopedAffineTransform;

@SuppressWarnings("serial")
public class CassetteLibraryWidget extends GraphicsPanel
{
    Font font = new Font("Arial", Font.BOLD, 40);
    
    CassetteLibraryDataModel dataModel;
    protected Point currentMouseLocation;
    private int hoverCassette, forceHoverCassette;
    /** Contributed by ro0tf1sh: last painted outlines by shelf index to skip redundant hover repaints. */
    final private java.util.Map<Integer, Shape> paintedOutlines = new java.util.HashMap<Integer, Shape>();

    // Contributed by ro0tf1sh: the shelf no longer shrinks every cassette to fit the window. It shows a
    // fixed number of columns (Ctrl + mouse wheel changes it) and scrolls vertically with the mouse wheel.
    static final private int MIN_COLUMNS = 2, MAX_COLUMNS = 10, DEFAULT_COLUMNS = 4;
    static final private String PREF_COLUMNS = "libraryColumns";
    final private Preferences preferences = Preferences.userNodeForPackage(CassetteLibraryWidget.class);
    private int columns = Math.max(MIN_COLUMNS, Math.min(MAX_COLUMNS, preferences.getInt(PREF_COLUMNS, DEFAULT_COLUMNS)));
    /** Vertical scroll position in scene units (one cassette is CASSETTE_IMAGE_SIZE high). */
    private double scrollY = 0;
    
    public CassetteLibraryWidget(CassetteLibraryDataModel dataModel)
    {
        super(PanelMovement.NO, Reverse.NO);
        
        this.dataModel = dataModel;
        
        this.dataModel.addListener(new CassetteLibraryDataModel.Listener()
        {
            @Override
            public void onCasseteListUpdated()
            {
                refresh();
            }

            @Override
            public void onCasseteClicked(MouseEvent event, Cassette cassette)
            {
                // Do nothing
            }
        });
        
        this.addComponentListener(new ComponentAdapter()
        {
            @Override
            public void componentShown(ComponentEvent e)
            {
                refresh();
            }
            
            @Override
            public void componentResized(ComponentEvent e)
            {
                refresh();
            }
        });
        
        this.addMouseMotionListener(new MouseMotionAdapter()
        {
            @Override
            public void mouseMoved(MouseEvent e)
            {
                currentMouseLocation = e.getPoint();

                // Contributed by ro0tf1sh: only repaint when hovering over a different cassette
                int over = -1;

                for (java.util.Map.Entry<Integer, Shape> outline : paintedOutlines.entrySet())
                {
                    if (outline.getValue().contains(currentMouseLocation))
                        over = outline.getKey();
                }

                if (forceHoverCassette == -1 && over == hoverCassette)
                    return;

                forceHoverCassette = -1;
                
                repaint();
            }
        });
        
        this.addMouseListener(new MouseAdapter()
        {
            // The context menu trigger arrives on press under Linux and macOS and on release under Windows.
            @Override
            public void mousePressed(MouseEvent e)
            {
                if (e.isPopupTrigger() && hoverCassette != -1)
                {
                    dataModel.setCurrentCassetteIndex(e, hoverCassette);
                }
            }

            @Override
            public void mouseReleased(MouseEvent e)
            {
                if (hoverCassette == -1)
                    return;

                if (e.isPopupTrigger() || SwingUtilities.isLeftMouseButton(e))
                {
                    dataModel.setCurrentCassetteIndex(e, hoverCassette);
                }
            }
        });

        this.addMouseWheelListener(new MouseWheelListener()
        {
            @Override
            public void mouseWheelMoved(MouseWheelEvent e)
            {
                if (e.isControlDown())
                {
                    setColumns(columns + (e.getPreciseWheelRotation() > 0 ? 1 : -1));
                }
                else
                {
                    scrollTo(scrollY + e.getPreciseWheelRotation() * CassettePainter.CASSETTE_IMAGE_SIZE.getHeight() / 3);
                }

                currentMouseLocation = e.getPoint();
                forceHoverCassette = -1;
            }
        });
    }

    /** Screen pixels per scene unit: the columns always fill the width of the panel. */
    private double getShelfScale()
    {
        return Math.max(1, getWidth()) / (this.columns * CassettePainter.CASSETTE_IMAGE_SIZE.getWidth());
    }

    /** Number of rows including the "drag music files" tile that follows the last cassette. */
    private int getRowCount()
    {
        return (this.dataModel.getCassettes().length + this.columns) / this.columns;
    }

    private double getMaxScrollY()
    {
        double visibleHeight = getHeight() / getShelfScale();

        return Math.max(0, getRowCount() * CassettePainter.CASSETTE_IMAGE_SIZE.getHeight() - visibleHeight);
    }

    private void scrollTo(double newScrollY)
    {
        // Whole screen pixels only: the cached cassette images stay valid while scrolling.
        double scale = getShelfScale();

        this.scrollY = Math.max(0, Math.min(getMaxScrollY(), Math.rint(newScrollY * scale) / scale));

        this.repaint();
    }

    private void scrollToCassette(int index)
    {
        if (index < 0)
            return;

        double rowHeight = CassettePainter.CASSETTE_IMAGE_SIZE.getHeight();
        double top = (index / this.columns) * rowHeight;
        double visibleHeight = getHeight() / getShelfScale();

        if (top < this.scrollY)
            scrollTo(top);
        else if (top + rowHeight > this.scrollY + visibleHeight)
            scrollTo(top + rowHeight - visibleHeight);
    }

    public int getColumns()
    {
        return this.columns;
    }

    public void setColumns(int newColumns)
    {
        newColumns = Math.max(MIN_COLUMNS, Math.min(MAX_COLUMNS, newColumns));

        if (newColumns == this.columns)
            return;

        // Keep the row that is at the top of the window at the top.
        int topIndex = (int) (this.scrollY / CassettePainter.CASSETTE_IMAGE_SIZE.getHeight()) * this.columns;

        this.columns = newColumns;
        this.preferences.putInt(PREF_COLUMNS, newColumns);
        this.scrollY = (topIndex / newColumns) * CassettePainter.CASSETTE_IMAGE_SIZE.getHeight();

        refresh();
    }
    
    public void refresh()
    {
        for (Cassette cassette : this.dataModel.getCassettes())
            cassette.invalidateCache();

        scrollTo(this.scrollY);
    }

    @Override
    protected void paint(Graphics2D g2, AffineTransform tx2, Dimension size)
    {
        RetroPainter.paintBackground(g2, size);
        
        this.hoverCassette = -1;
        this.paintedOutlines.clear();
        
        Shape currentCassetteOutline = null;
        
        Cassette[] cassettes = dataModel.getCassettes();
        
        int cols = this.columns;
        int rows = getRowCount();

        double rowHeight = CassettePainter.CASSETTE_IMAGE_SIZE.getHeight();
        double scale = getShelfScale();

        this.scrollY = Math.max(0, Math.min(getMaxScrollY(), this.scrollY));

        // The transformation of the base class fits a bounding box into the window. The shelf uses its own:
        // fixed scale, shifted by the scroll position.
        tx2 = new AffineTransform();
        tx2.scale(scale, scale);
        tx2.translate(0, -this.scrollY);

        int firstRow = (int) Math.floor(this.scrollY / rowHeight);
        int lastRow = (int) Math.floor((this.scrollY + size.getHeight() / scale) / rowHeight);

        for (int r = Math.max(0, firstRow); r < rows && r <= lastRow; r ++)
        {
            for (int c = 0, i = r * cols; c < cols && i <= cassettes.length; c ++)
            {
                try (ScopedAffineTransform gast = new ScopedAffineTransform(tx2))
                {
                    tx2.translate(
                            c * CassettePainter.CASSETTE_IMAGE_SIZE.getWidth(),
                            r * CassettePainter.CASSETTE_IMAGE_SIZE.getHeight());
    
                    if (i < cassettes.length)
                    {
                        Shape outline = cassettes[i].paint(g2, size, tx2, cassettes[i].getCurrentSide(), 0);

                        this.paintedOutlines.put(i, outline);
                        
                        if (this.forceHoverCassette == i ||
                        	(this.forceHoverCassette != i && this.currentMouseLocation != null && outline.contains(this.currentMouseLocation)))
                        {
                            this.hoverCassette = i;
                            
                            String sideAHeaderLine = cassettes[i].getCassetteSide(Side.A).getHeaderLine();
                            String sideBHeaderLine = cassettes[i].getCassetteSide(Side.B).getHeaderLine();

                            if (sideAHeaderLine.equals(sideBHeaderLine))
                                this.setToolTipText(sideAHeaderLine);
                            else
                                this.setToolTipText("A:" + sideAHeaderLine + " - B: " + sideBHeaderLine);
                            
                            currentCassetteOutline = outline;
                        }
                    }
                    else
                    {
                        g2.setColor(Color.BLACK);
                        
                        RoundRectangle2D.Double border = new RoundRectangle2D.Double(50, 50, 
                                CassettePainter.CASSETTE_IMAGE_SIZE.getWidth() - 100,
                                CassettePainter.CASSETTE_IMAGE_SIZE.getHeight() - 100, 50, 50);
                        
                        String message1 = Texts.t("Drag music files");
                        String message2 = Texts.t("to create a new cassette.");
                        
                        g2.setFont(font);
                        
                        try (ScopedAffineTransform sat = new ScopedAffineTransform(g2))
                        {
                            g2.transform(tx2);
                            g2.translate(CassettePainter.CASSETTE_IMAGE_SIZE.getWidth() / 2,
                                    CassettePainter.CASSETTE_IMAGE_SIZE.getHeight() / 2);
                            
                            g2.drawString(message1, - g2.getFontMetrics().stringWidth(message1) / 2, -50);
                            g2.drawString(message2, - g2.getFontMetrics().stringWidth(message2) / 2, 50);
                        }
                        
                        float strokeScale = Math.max(.001f, (float) tx2.getScaleX());
                        
                        g2.setStroke(new BasicStroke(10f * strokeScale, BasicStroke.CAP_SQUARE, BasicStroke.JOIN_MITER, 10.0f, 
                                new float[] { 50.f * strokeScale, 50.f * strokeScale }, 20.0f));
                        g2.draw(tx2.createTransformedShape(border));
                    }

                    i ++;
                }
            }
        }
        
        if (currentCassetteOutline != null)
        {
            Area area = new Area(new Rectangle2D.Double(0, 0, getWidth(), getHeight()));
            area.subtract(new Area(currentCassetteOutline));
            
            g2.setClip(area);
            g2.setStroke(new BasicStroke(10));
            g2.setColor(Color.YELLOW);
            g2.draw(currentCassetteOutline);
    
            g2.setClip(null);
            g2.setStroke(new BasicStroke(1));
            g2.setColor(Color.BLACK);
            g2.draw(currentCassetteOutline);
        }

        paintScrollBar(g2, size, scale);
    }

    /** A slim position marker at the right edge. Only visible when there is something to scroll. */
    private void paintScrollBar(Graphics2D g2, Dimension size, double scale)
    {
        double totalHeight = getRowCount() * CassettePainter.CASSETTE_IMAGE_SIZE.getHeight() * scale;

        if (totalHeight <= size.getHeight() + 1)
            return;

        double barHeight = Math.max(30, size.getHeight() * size.getHeight() / totalHeight);
        double barTop = (size.getHeight() - barHeight) * (this.scrollY / getMaxScrollY());

        g2.setColor(new Color(255, 255, 255, 110));
        g2.fill(new RoundRectangle2D.Double(size.getWidth() - 9, barTop + 2, 6, barHeight - 4, 6, 6));
    }

	public void openCurrentCassette()
	{
		if (this.hoverCassette != -1)
        {
			this.dataModel.setCurrentCassetteIndex(null, this.hoverCassette);
        }
	}
	
	public void selectAnotherCassette(int x, int y)
	{
		Cassette[] cassettes = dataModel.getCassettes();
		
		int numCassettes = cassettes.length;
		
		if (this.hoverCassette == -1)
        {
			if (numCassettes > 0)
				this.forceHoverCassette = this.hoverCassette = 0;
        }
		else
		{
			int newHoverCassette = this.hoverCassette + x + this.columns * y;
			
			if (newHoverCassette >= 0 && newHoverCassette < numCassettes)
				this.forceHoverCassette = newHoverCassette;
        }

		scrollToCassette(this.forceHoverCassette);
		
		this.repaint();
	}

	public boolean selectCassetteFromFolder(File folder)
	{
		Cassette[] cassettes = dataModel.getCassettes();
		
		for (int i = 0; i < cassettes.length; i ++)
		{
			Cassette cassette = cassettes[i];
			
			int eq = 0, df = 0;
			
			for (Side side : Side.values())
			{
				for (MP3FilePlayerWrapper audioPlayer : cassette.getCassetteSide(side).getAllAudioPlayers())
				{
					if (audioPlayer.file != null)
					{
						if (audioPlayer.file.getParentFile().equals(folder))
							eq ++;
						else
							df ++;
					}
				}
			}
			
			if (eq > 0 && df == 0)
			{
				this.hoverCassette = i;
				scrollToCassette(i);
				return true;
			}
		}
		
		return false;
	}

	public void selectLastCassette()
	{
		this.hoverCassette = dataModel.getCassettes().length - 1;
		scrollToCassette(this.hoverCassette);
	}
}
