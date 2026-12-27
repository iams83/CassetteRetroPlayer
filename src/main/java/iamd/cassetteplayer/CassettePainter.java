package iamd.cassetteplayer;

import java.awt.Color;
import java.awt.Dimension;
import java.awt.Graphics2D;
import java.awt.Paint;
import java.awt.Rectangle;
import java.awt.Shape;
import java.awt.geom.AffineTransform;
import java.awt.geom.Area;
import java.awt.geom.Ellipse2D;
import java.awt.geom.Point2D;
import java.awt.geom.Rectangle2D;
import java.awt.geom.RoundRectangle2D;
import java.awt.image.BufferedImage;
import java.awt.image.DataBufferInt;
import java.io.File;
import java.io.IOException;

import javax.imageio.ImageIO;

import iamd.cassetteplayer.model.CassetteDesignDataModel;
import iamd.cassetteplayer.render3d.CassetteMesh3D;
import iamd.cassetteplayer.render3d.ObjExporter3D;
import iamd.cassetteplayer.render3d.SoftwareRenderer3D;
import iamd.cassetteplayer.ui.CassettePlayerWidget;
import iamd.ui.ScopedAffineTransform;

/**
 * Pure-3D cassette renderer backed by {@link CassetteMesh3D} and {@link SoftwareRenderer3D}.
 * The exact same 3D triangle mesh is rendered at rest, during the 180-degree left-to-right flip,
 * and exported verbatim to Wavefront .obj/.mtl via {@link ObjExporter3D}.
 */
public class CassettePainter
{
    static final public Dimension CASSETTE_IMAGE_SIZE = new Dimension(792, 496);

    static final public BufferedImage CASSETTE_IMAGE;

    static
    {
        try
        {
            CASSETTE_IMAGE = ImageIO.read(CassettePlayerWidget.class.getResourceAsStream("cassette.png"));
        }
        catch (IOException e)
        {
            throw new RuntimeException(e);
        }
    }

    static final private Shape CASSETTE_OUTLINE = new RoundRectangle2D.Double(-385, 0, 770, 483, 52, 52);

    static final private double SPOOL_X_DECENTERING = 158.5;
    static final private double SPOOL_Y = 221;
    static final private double SPOOL_RADIUS = 44.5;
    static final private Rectangle2D.Double CENTER_RECT_CLIP = new Rectangle2D.Double(-158 / 2.0, 182, 158, 81);
    static final private Area MOVING_PARTS;

    static
    {
        Area leftSpool = new Area(new Ellipse2D.Double(SPOOL_X_DECENTERING - SPOOL_RADIUS - 4, SPOOL_Y - SPOOL_RADIUS - 4,
                2 * (SPOOL_RADIUS + 4), 2 * (SPOOL_RADIUS + 4)));
        Area rightSpool = new Area(new Ellipse2D.Double(-SPOOL_X_DECENTERING - SPOOL_RADIUS - 4, SPOOL_Y - SPOOL_RADIUS - 4,
                2 * (SPOOL_RADIUS + 4), 2 * (SPOOL_RADIUS + 4)));
        MOVING_PARTS = new Area(new Rectangle2D.Double(CENTER_RECT_CLIP.x - 4, CENTER_RECT_CLIP.y - 4,
                CENTER_RECT_CLIP.width + 8, CENTER_RECT_CLIP.height + 8));
        MOVING_PARTS.add(leftSpool);
        MOVING_PARTS.add(rightSpool);
    }

    // Persistent 3D mesh for this cassette (shared between rendering and OBJ export)
    private CassetteMesh3D mesh3D = null;
    private boolean appearanceDirty = true;

    // Cached 2x-supersampled static 3D buffers for ultra-fast partial updates during playback
    private SoftwareRenderer3D.RenderBuffer staticBuf = null;
    private SoftwareRenderer3D.RenderBuffer workBuf = null;
    private BufferedImage displayImage = null;
    private int cachedW = -1, cachedH = -1;
    private double cachedScale = -1, cachedLocalCx = -1, cachedLocalCy = -1;
    private Cassette.Side cachedSide = null;
    private int lastRenderedRotation = Integer.MIN_VALUE;

    // Reusable 1x buffer for 60 FPS 3D flip animation
    private SoftwareRenderer3D.RenderBuffer flipBuf = null;
    private BufferedImage flipImage = null;

    private Rectangle movingBounds = null;

    public Rectangle getMovingBounds()
    {
        return this.movingBounds == null ? null : new Rectangle(this.movingBounds);
    }

    public void invalidateCache()
    {
        this.appearanceDirty = true;
        this.staticBuf = null;
        this.workBuf = null;
        this.displayImage = null;
        this.cachedSide = null;
        this.lastRenderedRotation = Integer.MIN_VALUE;
    }

    private CassetteMesh3D ensureMesh(CassetteDesignDataModel design, CassetteSide sideA, CassetteSide sideB)
    {
        CassetteDesign d = design.getDesign();
        if (this.mesh3D == null
                || this.mesh3D.shellStyle != d.shellStyle
                || this.mesh3D.labelShape != d.labelShape)
        {
            this.mesh3D = new CassetteMesh3D(design, sideA, sideB);
            this.appearanceDirty = false;
            this.staticBuf = null;
        }
        else if (this.appearanceDirty)
        {
            this.mesh3D.updateAppearance(design, sideA, sideB);
            this.appearanceDirty = false;
        }
        return this.mesh3D;
    }

    /**
     * Renders the cassette in pure 3D at its resting orientation (Side A at yaw=0, Side B at yaw=pi).
     */
    public Shape paintCassette(
            Graphics2D g2, Dimension screenSize, AffineTransform tx2,
            CassetteDesignDataModel design, CassetteSide sideA, CassetteSide sideB,
            Cassette.Side currentSide, float progressSideA, int rotation)
    {
        final Shape outerClip = g2.getClip();

        try (ScopedAffineTransform sat = new ScopedAffineTransform(tx2))
        {
            tx2.translate(CASSETTE_IMAGE_SIZE.getWidth() / 2.0, 7.0);

            CassetteDesign.ShellStyle style = design.getDesign().shellStyle;
            Shape movingArea = (style == CassetteDesign.ShellStyle.STANDARD)
                    ? MOVING_PARTS
                    : (style.isTranslucentShell()
                            ? new Rectangle2D.Double(-360, 52, 720, 422)
                            : new Rectangle2D.Double(-305, 85, 610, 275));
            this.movingBounds = tx2.createTransformedShape(movingArea).getBounds();
            this.movingBounds.grow(4, 4);

            Shape outlineTx = tx2.createTransformedShape(CASSETTE_OUTLINE);

            // Compute exact screen-space framing for the 3D camera
            Rectangle imgBounds = tx2.createTransformedShape(
                    new Rectangle2D.Double(-404, -10, 808, 504)).getBounds();
            int imgW = Math.max(1, imgBounds.width);
            int imgH = Math.max(1, imgBounds.height);

            Point2D centerScr = tx2.transform(new Point2D.Double(0, 241.5), null);
            float localCx = (float) (centerScr.getX() - imgBounds.x);
            float localCy = (float) (centerScr.getY() - imgBounds.y);
            float scale = (float) Math.max(0.05, tx2.getScaleX());
            float focal = scale * (SoftwareRenderer3D.CAMERA_Z - CassetteMesh3D.Z_SHELL);

            CassetteMesh3D mesh = ensureMesh(design, sideA, sideB);
            boolean tapeChanged = mesh.updateTapePacks(progressSideA);

            float yaw = (currentSide == Cassette.Side.A) ? 0f : (float) Math.PI;
            float spoolAngle = (float) (2.0 * Math.PI * rotation / 60.0) * (currentSide == Cassette.Side.A ? 1f : -1f);

            boolean needFullStatic = (this.staticBuf == null || this.displayImage == null
                    || this.cachedW != imgW || this.cachedH != imgH
                    || this.cachedSide != currentSide
                    || Math.abs(this.cachedScale - scale) > 1e-6
                    || Math.abs(this.cachedLocalCx - localCx) > 0.25
                    || Math.abs(this.cachedLocalCy - localCy) > 0.25);

            if (needFullStatic)
            {
                this.cachedW = imgW;
                this.cachedH = imgH;
                this.cachedScale = scale;
                this.cachedLocalCx = localCx;
                this.cachedLocalCy = localCy;
                this.cachedSide = currentSide;

                int hiW = imgW * 2;
                int hiH = imgH * 2;
                this.staticBuf = new SoftwareRenderer3D.RenderBuffer(hiW, hiH);
                this.workBuf = new SoftwareRenderer3D.RenderBuffer(hiW, hiH);
                this.displayImage = new BufferedImage(imgW, imgH, BufferedImage.TYPE_INT_ARGB);

                // Render static 3D shell + labels + trapezoid + screws once into staticBuf
                SoftwareRenderer3D.renderStaticOpaque(mesh.mesh, this.staticBuf,
                        localCx * 2f, localCy * 2f, focal * 2f, yaw, 0f);

                // Composite dynamic spools + tape packs + translucent acrylic window glass
                this.workBuf.copyRegionFrom(this.staticBuf, 0, 0, hiW, hiH);
                SoftwareRenderer3D.renderDynamicAndGlass(mesh.mesh, this.workBuf,
                        localCx * 2f, localCy * 2f, focal * 2f, yaw, 0f, spoolAngle,
                        0, 0, hiW, hiH);

                int[] dstPx = ((DataBufferInt) this.displayImage.getRaster().getDataBuffer()).getData();
                SoftwareRenderer3D.downsample2xRegion(this.workBuf, dstPx, imgW, 0, 0, imgW, imgH);
                this.lastRenderedRotation = rotation;
            }
            else if (tapeChanged || rotation != this.lastRenderedRotation)
            {
                // Fast partial 3D update: re-rasterize ONLY the moving spool & tape window rectangle!
                int mx0 = Math.max(0, this.movingBounds.x - imgBounds.x - 4);
                int my0 = Math.max(0, this.movingBounds.y - imgBounds.y - 4);
                int mx1 = Math.min(imgW, this.movingBounds.x + this.movingBounds.width - imgBounds.x + 4);
                int my1 = Math.min(imgH, this.movingBounds.y + this.movingBounds.height - imgBounds.y + 4);

                this.workBuf.copyRegionFrom(this.staticBuf, mx0 * 2, my0 * 2, mx1 * 2, my1 * 2);
                SoftwareRenderer3D.renderDynamicAndGlass(mesh.mesh, this.workBuf,
                        localCx * 2f, localCy * 2f, focal * 2f, yaw, 0f, spoolAngle,
                        mx0 * 2, my0 * 2, mx1 * 2, my1 * 2);

                int[] dstPx = ((DataBufferInt) this.displayImage.getRaster().getDataBuffer()).getData();
                SoftwareRenderer3D.downsample2xRegion(this.workBuf, dstPx, imgW, mx0, my0, mx1, my1);
                this.lastRenderedRotation = rotation;
            }

            // Always draw the contact shadow consistently so partial & full repaints are bit-identical
            Paint prevPaint = g2.getPaint();
            g2.setColor(new Color(0, 0, 0, 34));
            g2.fill(AffineTransform.getTranslateInstance(7 * scale, 10 * scale).createTransformedShape(outlineTx));
            g2.setColor(new Color(0, 0, 0, 48));
            g2.fill(AffineTransform.getTranslateInstance(3.5 * scale, 5 * scale).createTransformedShape(outlineTx));
            g2.setPaint(prevPaint);

            g2.drawImage(this.displayImage, imgBounds.x, imgBounds.y, null);

            return outlineTx;
        }
    }

    /**
     * Renders the true 3D 180-degree left-to-right flip animation directly from the live {@link CassetteMesh3D}.
     */
    public void paintFlip3D(
            Graphics2D g2, AffineTransform tx2, Dimension panelSize,
            CassetteDesignDataModel design, CassetteSide sideA, CassetteSide sideB,
            float progressSideA, Cassette.Side outgoingSide, double flipProgress, int rotation)
    {
        double t = Math.max(0.0, Math.min(1.0, flipProgress));
        // Smooth cubic ease-in-out
        double ease = t < 0.5 ? 4.0 * t * t * t : 1.0 - Math.pow(-2.0 * t + 2.0, 3.0) / 2.0;

        float startYaw = (outgoingSide == Cassette.Side.A) ? 0f : (float) Math.PI;
        // Positive yaw rotates left-to-right smoothly through 180 degrees
        float yaw = startYaw + (float) (ease * Math.PI);
        // Subtle 3-degree pitch lift at mid-flip so the top bevels catch natural overhead studio light
        float pitch = (float) (Math.sin(ease * Math.PI) * 0.055);
        float spoolAngle = (float) (2.0 * Math.PI * rotation / 60.0) * (outgoingSide == Cassette.Side.A ? 1f : -1f);

        int pw = Math.max(1, panelSize.width);
        int ph = Math.max(1, panelSize.height);

        Point2D centerScr;
        float scale;
        try (ScopedAffineTransform sat = new ScopedAffineTransform(tx2))
        {
            tx2.translate(CASSETTE_IMAGE_SIZE.getWidth() / 2.0, 7.0);
            centerScr = tx2.transform(new Point2D.Double(0, 241.5), null);
            scale = (float) Math.max(0.05, tx2.getScaleX());
        }

        float focal = scale * (SoftwareRenderer3D.CAMERA_Z - CassetteMesh3D.Z_SHELL);

        CassetteMesh3D mesh = ensureMesh(design, sideA, sideB);
        mesh.updateTapePacks(progressSideA);

        if (this.flipBuf == null || this.flipBuf.width != pw || this.flipBuf.height != ph)
        {
            this.flipBuf = new SoftwareRenderer3D.RenderBuffer(pw, ph);
            this.flipImage = new BufferedImage(pw, ph, BufferedImage.TYPE_INT_ARGB);
        }

        this.flipBuf.clear();
        // Full 3D render of the rotating cassette (all parts + spools + tape + Side A/B + acrylic glass)
        SoftwareRenderer3D.renderStaticOpaque(mesh.mesh, this.flipBuf,
                (float) centerScr.getX(), (float) centerScr.getY(), focal, yaw, pitch);
        SoftwareRenderer3D.renderDynamicAndGlass(mesh.mesh, this.flipBuf,
                (float) centerScr.getX(), (float) centerScr.getY(), focal, yaw, pitch, spoolAngle,
                0, 0, pw, ph);

        int[] dstPx = ((DataBufferInt) this.flipImage.getRaster().getDataBuffer()).getData();
        System.arraycopy(this.flipBuf.pixels, 0, dstPx, 0, dstPx.length);

        // Dynamic soft ground shadow that narrows as the cassette turns edge-on
        double cosY = Math.abs(Math.cos(yaw));
        double shadowW = (770.0 * Math.max(0.14, cosY)) * scale;
        double shadowH = 483.0 * scale;
        g2.setColor(new Color(0, 0, 0, (int) (36 + 24 * (1.0 - cosY))));
        g2.fill(new RoundRectangle2D.Double(
                centerScr.getX() - shadowW / 2.0 + 7 * scale,
                centerScr.getY() - shadowH / 2.0 + (10 + 8 * Math.sin(ease * Math.PI)) * scale,
                shadowW, shadowH, 42 * scale, 42 * scale));

        g2.drawImage(this.flipImage, 0, 0, null);
    }

    /**
     * Renders the cassette at an arbitrary interactive 3D orientation (yaw/pitch) for the design editor preview.
     * Uses fast 1x multithreaded rasterization while dragging and crisp 2x SSAA when resting.
     */
    public void paintOrbit3D(
            Graphics2D g2, AffineTransform tx2, Dimension panelSize,
            CassetteDesignDataModel design, CassetteSide sideA, CassetteSide sideB,
            float progressSideA, float yawRad, float pitchRad, int rotation, boolean highQuality)
    {
        int pw = Math.max(1, panelSize.width);
        int ph = Math.max(1, panelSize.height);

        Point2D centerScr;
        float scale;
        try (ScopedAffineTransform sat = new ScopedAffineTransform(tx2))
        {
            tx2.translate(CASSETTE_IMAGE_SIZE.getWidth() / 2.0, 7.0);
            centerScr = tx2.transform(new Point2D.Double(0, 241.5), null);
            scale = (float) Math.max(0.05, tx2.getScaleX());
        }

        // Slightly gentler framing scale (0.88x) so rotating edges stay comfortably inside the preview pane
        float focal = scale * 0.88f * (SoftwareRenderer3D.CAMERA_Z - CassetteMesh3D.Z_SHELL);

        CassetteMesh3D mesh = ensureMesh(design, sideA, sideB);
        mesh.updateTapePacks(progressSideA);

        float spoolAngle = (float) (2.0 * Math.PI * rotation / 60.0);

        if (highQuality)
        {
            BufferedImage hiImg = SoftwareRenderer3D.renderToImage(
                    mesh.mesh, pw, ph, (float) centerScr.getX(), (float) centerScr.getY(),
                    focal, yawRad, pitchRad, spoolAngle, true);
            g2.drawImage(hiImg, 0, 0, null);
        }
        else
        {
            if (this.flipBuf == null || this.flipBuf.width != pw || this.flipBuf.height != ph)
            {
                this.flipBuf = new SoftwareRenderer3D.RenderBuffer(pw, ph);
                this.flipImage = new BufferedImage(pw, ph, BufferedImage.TYPE_INT_ARGB);
            }
            this.flipBuf.clear();
            SoftwareRenderer3D.renderStaticOpaque(mesh.mesh, this.flipBuf,
                    (float) centerScr.getX(), (float) centerScr.getY(), focal, yawRad, pitchRad);
            SoftwareRenderer3D.renderDynamicAndGlass(mesh.mesh, this.flipBuf,
                    (float) centerScr.getX(), (float) centerScr.getY(), focal, yawRad, pitchRad, spoolAngle,
                    0, 0, pw, ph);

            int[] dstPx = ((DataBufferInt) this.flipImage.getRaster().getDataBuffer()).getData();
            System.arraycopy(this.flipBuf.pixels, 0, dstPx, 0, dstPx.length);
            g2.drawImage(this.flipImage, 0, 0, null);
        }
    }

    /**
     * Exports the exact 3D mesh rendered on screen to Wavefront OBJ + MTL + PNG label textures.
     */
    public void exportObj(
            File objFile, CassetteDesignDataModel design,
            CassetteSide sideA, CassetteSide sideB,
            float progressSideA, Cassette.Side currentSide, int rotation) throws IOException
    {
        CassetteMesh3D mesh = ensureMesh(design, sideA, sideB);
        mesh.updateTapePacks(progressSideA);
        float spoolAngle = (float) (2.0 * Math.PI * rotation / 60.0) * (currentSide == Cassette.Side.A ? 1f : -1f);
        ObjExporter3D.export(mesh.mesh, objFile, spoolAngle);
    }
}
