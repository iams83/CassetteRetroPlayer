package iamd.cassetteplayer.render3d;

import java.awt.BasicStroke;
import java.awt.Color;
import java.awt.Graphics2D;
import java.awt.RenderingHints;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

import earcut4j.Earcut;
import iamd.cassetteplayer.CassetteDesign;
import iamd.cassetteplayer.CassetteSide;
import iamd.cassetteplayer.model.CassetteDesignDataModel;

/**
 * Generates the exact 3D beveled Compact Cassette mesh used identically by
 * {@link SoftwareRenderer3D} (on-screen 3D rendering + 180-degree flip) and
 * {@link ObjExporter3D} (Wavefront .obj/.mtl verification in third-party 3D tools).
 *
 * Supports 5 physical 3D shell architectures (STANDARD, WIDE_WINDOW, OVAL_WINDOW, CRYSTAL_CLEAR, SMOKED_CLEAR)
 * and always models the complete internal mechanism: both toothed spools, both wound magnetic tape packs,
 * both spinning bottom guide rollers (rodelas interiores), dynamic tangent running tape ribbon, and pressure pad.
 */
public final class CassetteMesh3D
{
    public static final float SHELL_HALF_W = 385f;
    public static final float SHELL_HALF_H = 241.5f;
    public static final float SHELL_CORNER_R = 26f;

    public static final float Z_SHELL = 34f;
    public static final float Z_SHELL_BEVEL = 29.5f;
    public static final float Z_SEAM = 1.6f;

    public static final float Z_TRAP = 44.5f;
    public static final float Z_TRAP_BOTTOM_BEVEL = 41.5f;

    public static final float Z_WELL = 31.5f;
    public static final float Z_LABEL = 31.95f;
    public static final float Z_LABEL_ON_CLEAR = 34.45f;
    public static final float Z_BRIDGE = 33.2f;
    public static final float Z_WINDOW_GLASS = 28.5f;

    public static final float SPOOL_X = 158.5f;
    public static final float SPOOL_Y = 241.5f - 221f; // +20.5
    public static final float SPOOL_HOLE_R = 44.5f;
    public static final float TAPE_MIN_R = 90f;
    public static final float TAPE_MAX_R = 160f;

    // Bottom-left and bottom-right internal guide rollers ("rodelas interiores")
    public static final float ROLLER_X = 316f;
    public static final float ROLLER_Y = 241.5f - 434f; // -192.5
    public static final float ROLLER_BARREL_R = 17.5f;
    public static final float ROLLER_FLANGE_R = 22.0f;
    public static final float ROLLER_PIN_R = 7.2f;
    public static final float ROLLER_SPIN_MULT = 2.8f;

    // Label sticker bounds in 3D coordinates (standard full: 680 x 319)
    public static final float LABEL_HALF_W = 340f;
    public static final float LABEL_Y_TOP = 241.5f - 38f;   // +203.5
    public static final float LABEL_Y_BOT = 241.5f - 357f;  // -115.5
    public static final float LABEL_CY = (LABEL_Y_TOP + LABEL_Y_BOT) * 0.5f;
    public static final float LABEL_HALF_H = (LABEL_Y_TOP - LABEL_Y_BOT) * 0.5f;

    // Standard center tape viewing window
    public static final float WIN_HALF_W = 79f;
    public static final float WIN_Y_TOP = 241.5f - 182f;    // +59.5
    public static final float WIN_Y_BOT = 241.5f - 263f;    // -21.5
    public static final float WIN_CY = (WIN_Y_TOP + WIN_Y_BOT) * 0.5f;
    public static final float WIN_HALF_H = (WIN_Y_TOP - WIN_Y_BOT) * 0.5f;

    // Wide panoramic window (WIDE_WINDOW)
    public static final float WIDE_WIN_HALF_W = 282f;
    public static final float WIDE_WIN_CY = 241.5f - 216f;  // +25.5
    public static final float WIDE_WIN_HALF_H = 82f;

    // Screw centers in 3D
    public static final float[][] SCREW_CENTERS = {
        {    0f, 241.5f - 408f },
        {  360f, 241.5f -  23f },
        { -360f, 241.5f -  23f },
        {  360f, 241.5f - 460f },
        { -360f, 241.5f - 460f },
    };
    public static final float SCREW_POCKET_R = 13.5f;
    public static final float SCREW_HEAD_R = 11.2f;

    public static final float EXPORT_SCALE_MM = 100.4f / (2f * SHELL_HALF_W);

    public final CassetteDesign.ShellStyle shellStyle;
    public final CassetteDesign.LabelShape labelShape;
    public final Mesh3D mesh = new Mesh3D();

    // Shared materials
    public final Material3D matShell;
    public final Material3D matTrapezoid;
    public final Material3D matBridge;
    public final Material3D matCavity;
    public final Material3D matWindowBack;
    public final Material3D matLabelA;
    public final Material3D matLabelB;
    public final Material3D matWindowGlass;
    public final Material3D matScrew;
    public final Material3D matScrewSlot;
    public final Material3D matSpool;
    public final Material3D matSpoolRib;
    public final Material3D matSpoolMarker;
    public final Material3D matRoller;
    public final Material3D matRollerRib;
    public final Material3D matCopper;
    public final Material3D matTape;

    // Dynamic parts rebuilt when tape progress changes
    public final Mesh3D.Part partTapeLeft;
    public final Mesh3D.Part partTapeRight;
    public final Mesh3D.Part partTapeRibbon;

    private float lastTapeLeftR = -1f;
    private float lastTapeRightR = -1f;

    public CassetteMesh3D(CassetteDesignDataModel design, CassetteSide sideA, CassetteSide sideB)
    {
        this.shellStyle = design.getDesign().shellStyle;
        this.labelShape = design.getDesign().labelShape;

        boolean clearShell = (shellStyle == CassetteDesign.ShellStyle.CRYSTAL_CLEAR);
        boolean smokedShell = (shellStyle == CassetteDesign.ShellStyle.SMOKED_CLEAR);
        boolean translucentShell = shellStyle.isTranslucentShell();

        Color caseCol = design.getCaseColor();
        Color trapCol = design.getTrapezoidColor();
        Color spoolCol = design.getSpoolColor();

        float shellAlpha = clearShell ? 0.36f : (smokedShell ? 0.54f : 1.0f);
        float trapAlpha  = clearShell ? 0.42f : (smokedShell ? 0.58f : 1.0f);
        float shellKs    = translucentShell ? 0.56f : 0.22f;
        float shellShin  = translucentShell ? 128f  : 42f;
        float shellFres  = translucentShell ? 0.34f : 0.05f;

        Color effectiveShellCol = clearShell ? brightenForCrystal(caseCol) : caseCol;
        Color effectiveTrapCol  = clearShell ? brightenForCrystal(trapCol) : trapCol;

        this.matShell       = new Material3D("shell_plastic",     effectiveShellCol,            shellKs, shellShin, shellAlpha, shellFres, 0.0f);
        this.matTrapezoid   = new Material3D("trapezoid_plastic", effectiveTrapCol,             shellKs, shellShin, trapAlpha,  shellFres, 0.0f);
        this.matBridge      = new Material3D("window_bridge",     scaleColor(caseCol, 0.78f),   0.26f,  52f, 1.00f, 0.06f, 0.0f);
        this.matCavity      = new Material3D("inner_cavity",      new Color(0x1b1c20),          0.06f,  16f, 1.00f, 0.00f, 0.0f);
        this.matWindowBack  = new Material3D("window_backing",
                (shellStyle == CassetteDesign.ShellStyle.OVAL_WINDOW) ? new Color(0xdfe8f0) : new Color(0xc9c5bb),
                0.06f, 16f, 1.00f, 0.00f, 0.0f);
        this.matLabelA      = new Material3D("label_side_a",      Color.WHITE,                  0.04f,  16f, 1.00f, 0.01f, 0.0f);
        this.matLabelB      = new Material3D("label_side_b",      Color.WHITE,                  0.04f,  16f, 1.00f, 0.01f, 0.0f);

        float glassAlpha = (shellStyle == CassetteDesign.ShellStyle.WIDE_WINDOW) ? 0.20f : 0.13f;
        Color glassCol = (shellStyle == CassetteDesign.ShellStyle.WIDE_WINDOW) ? new Color(0x98a8b8) : new Color(0xeef4fa);
        this.matWindowGlass = new Material3D("acrylic_glass",     glassCol,                     0.62f, 160f, glassAlpha, 0.28f, 0.0f);
        this.matScrew       = new Material3D("metal_screw",       new Color(0x9ca1a8),          0.68f,  92f, 1.00f, 0.12f, 0.75f);
        this.matScrewSlot   = new Material3D("screw_slot",        new Color(0x2a2d32),          0.12f,  24f, 1.00f, 0.00f, 0.30f);
        this.matSpool       = new Material3D("spool_plastic",     spoolCol,                     0.26f,  48f, 1.00f, 0.04f, 0.0f);
        this.matSpoolRib    = new Material3D("spool_rib",         scaleColor(spoolCol, 0.56f),  0.18f,  32f, 1.00f, 0.02f, 0.0f);
        this.matSpoolMarker = new Material3D("spool_marker",      new Color(0xd63031),          0.24f,  44f, 1.00f, 0.03f, 0.0f);
        this.matRoller      = new Material3D("guide_roller",      new Color(0xebe8e0),          0.30f,  56f, 1.00f, 0.04f, 0.0f);
        this.matRollerRib   = new Material3D("guide_roller_rib",  new Color(0x9b9890),          0.20f,  32f, 1.00f, 0.02f, 0.0f);
        this.matCopper      = new Material3D("pressure_spring",   new Color(0xb87333),          0.65f,  84f, 1.00f, 0.10f, 0.80f);
        this.matTape        = new Material3D("magnetic_tape",     new Color(0x3b2a21),          0.22f,  40f, 1.00f, 0.04f, 0.0f);

        if (shellStyle == CassetteDesign.ShellStyle.STANDARD)
            this.matWindowGlass.setTexture(createWindowGlassTexture(), "_window.png");

        updateAppearance(design, sideA, sideB);

        // 1. Opaque internal mechanism (always built — visible in clear/wide/oval shells AND in OBJ exports!)
        buildInternalCavity();
        buildGuideRollers();
        buildPressurePadAndPosts();

        // Dynamic rotating 3D spoked reels
        buildSpool("spool_left",  -SPOOL_X, SPOOL_Y);
        buildSpool("spool_right",  SPOOL_X, SPOOL_Y);

        // Dynamic 3D wound magnetic tape packs + dynamic 3D running tape ribbon
        this.partTapeLeft   = mesh.addPart("tape_pack_left",  matTape, false);
        this.partTapeRight  = mesh.addPart("tape_pack_right", matTape, false);
        this.partTapeRibbon = mesh.addPart("tape_ribbon",     matTape, false);
        updateTapePacks(0.0f);

        // 2. Opaque labels & screws (always opaque)
        buildLabels();
        buildScrews();

        // 3. Outer housing & windows (either opaque or translucent polycarbonate, ordered back-to-front for Pass 2!)
        if (!translucentShell)
        {
            buildMainShell(false);
            buildLateralGrips(false);
            buildTrapezoid(false);
            buildWindowSurroundAndGlass();
        }
        else
        {
            // For translucent polycarbonate shells, add shell -> grips -> trapezoid in back-to-front layer order
            buildMainShell(true);
            buildLateralGrips(true);
            buildTrapezoid(true);
        }
    }

    public void updateAppearance(CassetteDesignDataModel design, CassetteSide sideA, CassetteSide sideB)
    {
        boolean clearShell = (shellStyle == CassetteDesign.ShellStyle.CRYSTAL_CLEAR);
        Color caseCol = design.getCaseColor();
        Color trapCol = design.getTrapezoidColor();
        Color spoolCol = design.getSpoolColor();

        matShell.setColor(clearShell ? brightenForCrystal(caseCol) : caseCol);
        matTrapezoid.setColor(clearShell ? brightenForCrystal(trapCol) : trapCol);
        matBridge.setColor(scaleColor(caseCol, 0.78f));
        matSpool.setColor(spoolCol);
        matSpoolRib.setColor(scaleColor(spoolCol, 0.56f));

        matLabelA.setTexture(renderLabelTexture(design, sideA, labelShape), "_sideA.png");
        matLabelB.setTexture(renderLabelTexture(design, sideB, labelShape), "_sideB.png");
    }

    /**
     * Updates both 3D wound magnetic tape cylinders AND the dynamic 3D tangent running tape ribbon
     * connecting left tape pack -> bottom-left guide roller -> bottom head path -> bottom-right guide roller -> right tape pack.
     */
    public boolean updateTapePacks(float progressSideA)
    {
        float p = Math.max(0f, Math.min(1f, progressSideA));
        float rightR = TAPE_MIN_R + (TAPE_MAX_R - TAPE_MIN_R) * p;
        float leftR  = TAPE_MAX_R - (TAPE_MAX_R - TAPE_MIN_R) * p;

        if (Math.abs(leftR - lastTapeLeftR) < 0.35f && Math.abs(rightR - lastTapeRightR) < 0.35f)
            return false;

        lastTapeLeftR = leftR;
        lastTapeRightR = rightR;

        partTapeLeft.clear();
        partTapeRight.clear();
        partTapeRibbon.clear();

        buildTapePackCylinder(partTapeLeft,  -SPOOL_X, SPOOL_Y, TAPE_MIN_R, leftR);
        buildTapePackCylinder(partTapeRight,  SPOOL_X, SPOOL_Y, TAPE_MIN_R, rightR);
        buildRunningTapeRibbon(partTapeRibbon, leftR, rightR);
        return true;
    }

    // -------------------------------------------------------------------------
    // 1. Main Shell (opaque or translucent polycarbonate)
    // -------------------------------------------------------------------------

    private void buildMainShell(boolean translucent)
    {
        Mesh3D.Part shell = mesh.addPart("shell", matShell, translucent, translucent);

        int cornerSteps = 7;
        float[][] outerLoop = sampleRoundedRect(0f, 0f, SHELL_HALF_W, SHELL_HALF_H, SHELL_CORNER_R, cornerSteps);
        float[][] bevelLoop = sampleRoundedRect(0f, 0f, SHELL_HALF_W - 5f, SHELL_HALF_H - 5f, SHELL_CORNER_R - 4.5f, cornerSteps);
        float[][] seamLoop  = sampleRoundedRect(0f, 0f, SHELL_HALF_W - 1.8f, SHELL_HALF_H - 1.8f, SHELL_CORNER_R - 1.5f, cornerSteps);

        connectRingSmoothCorners(shell, bevelLoop,  Z_SHELL,       outerLoop,  Z_SHELL_BEVEL, true);
        connectRingSmoothCorners(shell, outerLoop,  Z_SHELL_BEVEL, outerLoop,  Z_SEAM,        true);
        connectRingSmoothCorners(shell, outerLoop,  Z_SEAM,        seamLoop,   0f,            true);
        connectRingSmoothCorners(shell, seamLoop,   0f,            outerLoop, -Z_SEAM,        true);
        connectRingSmoothCorners(shell, outerLoop, -Z_SEAM,        outerLoop, -Z_SHELL_BEVEL, true);
        connectRingSmoothCorners(shell, outerLoop, -Z_SHELL_BEVEL, bevelLoop, -Z_SHELL,       true);

        List<float[][]> shellHoles = new ArrayList<>();
        if (!translucent)
        {
            // Opaque shell has recessed label well cutout
            shellHoles.add(sampleRoundedRect(0f, 241.5f - 198.5f, 349f, 165.5f, 16f, 6));
        }
        else
        {
            // Translucent crystal/smoked shell is continuous across the face except for the 2 real spindle holes!
            shellHoles.add(sampleCircle(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R, 28));
            shellHoles.add(sampleCircle( SPOOL_X, SPOOL_Y, SPOOL_HOLE_R, 28));
        }
        for (int i = 0; i < SCREW_CENTERS.length; i++)
            shellHoles.add(sampleCircle(SCREW_CENTERS[i][0], SCREW_CENTERS[i][1], SCREW_POCKET_R, 18));
        addTrapezoidHoleLoops(shellHoles, 0f);

        addFlatCapWithHoles(shell, bevelLoop, shellHoles,  Z_SHELL, true);
        addFlatCapWithHoles(shell, bevelLoop, shellHoles, -Z_SHELL, false);

        // For translucent shells, line the two spindle holes with crisp clear plastic inner walls
        if (translucent)
        {
            float[][] spL = sampleCircle(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R, 28);
            float[][] spR = sampleCircle( SPOOL_X, SPOOL_Y, SPOOL_HOLE_R, 28);
            connectRingSmoothCorners(shell, spL, Z_SHELL, spL, -Z_SHELL, false);
            connectRingSmoothCorners(shell, spR, Z_SHELL, spR, -Z_SHELL, false);
        }
    }

    // -------------------------------------------------------------------------
    // 2. Lateral Grip Ledges
    // -------------------------------------------------------------------------

    private void buildLateralGrips(boolean translucent)
    {
        Mesh3D.Part grips = mesh.addPart("lateral_grips", matShell, translucent, translucent);

        float cy = 241.5f - (303f + 62.5f);
        float halfH = 62.5f;
        float halfW = 3.8f;

        for (int side = -1; side <= 1; side += 2)
        {
            // Flush against outer shell wall (384.5..392.1) so no internal overlap shows inside clear shells
            float cx = side * 388.3f;
            float[][] outer = sampleRoundedRect(cx, cy, halfW, halfH, 3.0f, 3);
            float[][] bevel = sampleRoundedRect(cx, cy, halfW - 1.2f, halfH - 2.0f, 2.0f, 3);

            addFlatCapWithHoles(grips, bevel, null,  28f, true);
            addFlatCapWithHoles(grips, bevel, null, -28f, false);

            connectRingSmoothCorners(grips, bevel,  28f, outer,  24.5f, true);
            connectRingSmoothCorners(grips, outer,  24.5f, outer, -24.5f, true);
            connectRingSmoothCorners(grips, outer, -24.5f, bevel, -28f, true);
        }
    }

    // -------------------------------------------------------------------------
    // 3. Raised Bottom Trapezoid
    // -------------------------------------------------------------------------

    private void buildTrapezoid(boolean translucent)
    {
        Mesh3D.Part trap = mesh.addPart("trapezoid", matTrapezoid, translucent, translucent);

        float yTop = 241.5f - 378f;
        float yBot = -241.8f;

        float[][] baseLoop = {
            { -260f, yBot }, { 260f, yBot }, { 230f, yTop }, { -230f, yTop }
        };
        float[][] plateauLoop = {
            { -251.5f, yBot + 3.0f }, { 251.5f, yBot + 3.0f }, { 223.5f, yTop - 7.5f }, { -223.5f, yTop - 7.5f }
        };
        float[][] bottomEdgeLoop = {
            { -257.5f, yBot }, { 257.5f, yBot }, { 230f, yTop }, { -230f, yTop }
        };
        float[][] seamLoop = {
            { -257.5f, yBot + 1.8f }, { 257.5f, yBot + 1.8f }, { 230f, yTop }, { -230f, yTop }
        };

        List<float[][]> holesPlateau = new ArrayList<>();
        List<float[][]> holesInner = new ArrayList<>();
        addTrapezoidHoleLoops(holesPlateau, 2.2f);
        addTrapezoidHoleLoops(holesInner, 0f);

        float[][] centerScrewOuter = sampleCircle(SCREW_CENTERS[0][0], SCREW_CENTERS[0][1], SCREW_POCKET_R + 1.5f, 20);
        float[][] centerScrewInner = sampleCircle(SCREW_CENTERS[0][0], SCREW_CENTERS[0][1], SCREW_POCKET_R, 20);
        holesPlateau.add(centerScrewOuter);

        addFlatCapWithHoles(trap, plateauLoop, holesPlateau,  Z_TRAP, true);
        addFlatCapWithHoles(trap, plateauLoop, holesPlateau, -Z_TRAP, false);

        for (int e = 1; e <= 3; e++)
        {
            int next = (e + 1) % 4;
            trap.addFlatQuad(
                    plateauLoop[e][0], plateauLoop[e][1], Z_TRAP,
                    baseLoop[e][0], baseLoop[e][1], Z_SHELL,
                    baseLoop[next][0], baseLoop[next][1], Z_SHELL,
                    plateauLoop[next][0], plateauLoop[next][1], Z_TRAP);
            trap.addFlatQuad(
                    baseLoop[e][0], baseLoop[e][1], -Z_SHELL,
                    plateauLoop[e][0], plateauLoop[e][1], -Z_TRAP,
                    plateauLoop[next][0], plateauLoop[next][1], -Z_TRAP,
                    baseLoop[next][0], baseLoop[next][1], -Z_SHELL);
        }

        addStripEdge(trap, plateauLoop[0], plateauLoop[1],  Z_TRAP,               bottomEdgeLoop[0], bottomEdgeLoop[1],  Z_TRAP_BOTTOM_BEVEL);
        addStripEdge(trap, bottomEdgeLoop[0], bottomEdgeLoop[1],  Z_TRAP_BOTTOM_BEVEL, bottomEdgeLoop[0], bottomEdgeLoop[1],  Z_SEAM);
        addStripEdge(trap, bottomEdgeLoop[0], bottomEdgeLoop[1],  Z_SEAM,         seamLoop[0],       seamLoop[1],        0f);
        addStripEdge(trap, seamLoop[0],       seamLoop[1],        0f,             bottomEdgeLoop[0], bottomEdgeLoop[1], -Z_SEAM);
        addStripEdge(trap, bottomEdgeLoop[0], bottomEdgeLoop[1], -Z_SEAM,         bottomEdgeLoop[0], bottomEdgeLoop[1], -Z_TRAP_BOTTOM_BEVEL);
        addStripEdge(trap, bottomEdgeLoop[0], bottomEdgeLoop[1], -Z_TRAP_BOTTOM_BEVEL, plateauLoop[0], plateauLoop[1],  -Z_TRAP);

        // Close left and right bottom corner cheeks cleanly
        addFlatTriangleChecked(trap,
                baseLoop[0][0], baseLoop[0][1],  Z_SHELL,
                bottomEdgeLoop[0][0], bottomEdgeLoop[0][1],  Z_TRAP_BOTTOM_BEVEL,
                plateauLoop[0][0], plateauLoop[0][1],  Z_TRAP, -1f, 0f, 0f);
        addFlatTriangleChecked(trap,
                baseLoop[0][0], baseLoop[0][1], -Z_SHELL,
                plateauLoop[0][0], plateauLoop[0][1], -Z_TRAP,
                bottomEdgeLoop[0][0], bottomEdgeLoop[0][1], -Z_TRAP_BOTTOM_BEVEL, -1f, 0f, 0f);
        addFlatQuadChecked(trap,
                baseLoop[0][0], baseLoop[0][1],  Z_SHELL,
                baseLoop[0][0], baseLoop[0][1], -Z_SHELL,
                bottomEdgeLoop[0][0], bottomEdgeLoop[0][1], -Z_TRAP_BOTTOM_BEVEL,
                bottomEdgeLoop[0][0], bottomEdgeLoop[0][1],  Z_TRAP_BOTTOM_BEVEL, -1f, 0f, 0f);

        addFlatTriangleChecked(trap,
                baseLoop[1][0], baseLoop[1][1],  Z_SHELL,
                plateauLoop[1][0], plateauLoop[1][1],  Z_TRAP,
                bottomEdgeLoop[1][0], bottomEdgeLoop[1][1],  Z_TRAP_BOTTOM_BEVEL,  1f, 0f, 0f);
        addFlatTriangleChecked(trap,
                baseLoop[1][0], baseLoop[1][1], -Z_SHELL,
                bottomEdgeLoop[1][0], bottomEdgeLoop[1][1], -Z_TRAP_BOTTOM_BEVEL,
                plateauLoop[1][0], plateauLoop[1][1], -Z_TRAP,  1f, 0f, 0f);
        addFlatQuadChecked(trap,
                baseLoop[1][0], baseLoop[1][1], -Z_SHELL,
                baseLoop[1][0], baseLoop[1][1],  Z_SHELL,
                bottomEdgeLoop[1][0], bottomEdgeLoop[1][1],  Z_TRAP_BOTTOM_BEVEL,
                bottomEdgeLoop[1][0], bottomEdgeLoop[1][1], -Z_TRAP_BOTTOM_BEVEL,  1f, 0f, 0f);

        for (int i = 0; i < holesInner.size(); i++)
        {
            float[][] outerH = holesPlateau.get(i);
            float[][] innerH = holesInner.get(i);
            connectRingSmoothCorners(trap, outerH,  Z_TRAP,        innerH,  Z_TRAP - 2.5f, false);
            connectRingSmoothCorners(trap, innerH,  Z_TRAP - 2.5f, innerH, -Z_TRAP + 2.5f, false);
            connectRingSmoothCorners(trap, innerH, -Z_TRAP + 2.5f, outerH, -Z_TRAP,        false);
        }

        connectRingSmoothCorners(trap, centerScrewOuter,  Z_TRAP, centerScrewInner,  Z_TRAP - 1.8f, false);
        connectRingSmoothCorners(trap, centerScrewInner, -Z_TRAP + 1.8f, centerScrewOuter, -Z_TRAP, false);
    }

    // -------------------------------------------------------------------------
    // 4. Label Well, Window Surround & Acrylic Glass (Opaque Shell Styles)
    // -------------------------------------------------------------------------

    private void buildWindowSurroundAndGlass()
    {
        Mesh3D.Part well = mesh.addPart("label_well", matShell, false);
        float wellCy = 241.5f - 198.5f;
        float[][] wellOuter = sampleRoundedRect(0f, wellCy, 349f, 165.5f, 16f, 6);
        float[][] wellInner = sampleRoundedRect(0f, wellCy, 347f, 163.5f, 14f, 6);
        float[][] stickerLoop = sampleRoundedRect(0f, LABEL_CY, LABEL_HALF_W, LABEL_HALF_H, 15f, 6);

        connectRingSmoothCorners(well, wellOuter,  Z_SHELL, wellInner,  Z_WELL, false);
        connectRingSmoothCorners(well, wellInner, -Z_WELL,  wellOuter, -Z_SHELL, false);

        List<float[][]> wellHoleList = Collections.singletonList(stickerLoop);
        addFlatCapWithHoles(well, wellInner, wellHoleList,  Z_WELL, true);
        addFlatCapWithHoles(well, wellInner, wellHoleList, -Z_WELL, false);

        float[][] spL = sampleCircle(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R, 28);
        float[][] spR = sampleCircle( SPOOL_X, SPOOL_Y, SPOOL_HOLE_R, 28);

        if (shellStyle == CassetteDesign.ShellStyle.STANDARD)
        {
            Mesh3D.Part bridge = mesh.addPart("window_bridge", matBridge, false);
            float bridgeCy = 241.5f - 222f;
            float[][] bridgeBase = sampleRoundedRect(0f, bridgeCy, 233f, 64f, 16f, 6);
            float[][] bridgeTop  = sampleRoundedRect(0f, bridgeCy, 230.5f, 61.5f, 14f, 6);

            connectRingSmoothCorners(bridge, bridgeTop,  Z_BRIDGE, bridgeBase,  Z_WELL,   true);
            connectRingSmoothCorners(bridge, bridgeBase, -Z_WELL,  bridgeTop,  -Z_BRIDGE, true);

            float[][] spLOut = sampleCircle(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 2.5f, 28);
            float[][] spROut = sampleCircle( SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 2.5f, 28);
            float[][] winOut = sampleRoundedRect(0f, WIN_CY, WIN_HALF_W + 3.5f, WIN_HALF_H + 3.5f, 4f, 3);
            float[][] winIn  = sampleRoundedRect(0f, WIN_CY, WIN_HALF_W,        WIN_HALF_H,        2f, 3);

            addFlatCapWithHoles(bridge, bridgeTop, List.of(spLOut, spROut, winOut),  Z_BRIDGE, true);
            addFlatCapWithHoles(bridge, bridgeTop, List.of(spLOut, spROut, winOut), -Z_BRIDGE, false);

            connectRingSmoothCorners(bridge, spLOut,  Z_BRIDGE, spL,  28.5f, false);
            connectRingSmoothCorners(bridge, spL,     28.5f,    spL, -28.5f, false);
            connectRingSmoothCorners(bridge, spL,    -28.5f,    spLOut, -Z_BRIDGE, false);

            connectRingSmoothCorners(bridge, spROut,  Z_BRIDGE, spR,  28.5f, false);
            connectRingSmoothCorners(bridge, spR,     28.5f,    spR, -28.5f, false);
            connectRingSmoothCorners(bridge, spR,    -28.5f,    spROut, -Z_BRIDGE, false);

            connectRingSmoothCorners(bridge, winOut,  Z_BRIDGE, winIn,  Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(bridge, winIn,   Z_WINDOW_GLASS, winIn, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(bridge, winIn,  -Z_WINDOW_GLASS, winOut, -Z_BRIDGE, false);

            // Clear acrylic pane with printed scale ticks
            Mesh3D.Part glass = mesh.addPart("window_glass", matWindowGlass, true);
            float x0 = -WIN_HALF_W, x1 = WIN_HALF_W, y0 = WIN_Y_BOT, y1 = WIN_Y_TOP;
            int f0 = glass.addVertex(x0, y0,  Z_WINDOW_GLASS, 0f, 0f, 1f, 0f, 0f);
            int f1 = glass.addVertex(x1, y0,  Z_WINDOW_GLASS, 0f, 0f, 1f, 1f, 0f);
            int f2 = glass.addVertex(x1, y1,  Z_WINDOW_GLASS, 0f, 0f, 1f, 1f, 1f);
            int f3 = glass.addVertex(x0, y1,  Z_WINDOW_GLASS, 0f, 0f, 1f, 0f, 1f);
            glass.addQuadIndices(f0, f1, f2, f3);

            int b0 = glass.addVertex(x1, y0, -Z_WINDOW_GLASS, 0f, 0f, -1f, 0f, 0f);
            int b1 = glass.addVertex(x0, y0, -Z_WINDOW_GLASS, 0f, 0f, -1f, 1f, 0f);
            int b2 = glass.addVertex(x0, y1, -Z_WINDOW_GLASS, 0f, 0f, -1f, 1f, 1f);
            int b3 = glass.addVertex(x1, y1, -Z_WINDOW_GLASS, 0f, 0f, -1f, 0f, 1f);
            glass.addQuadIndices(b0, b1, b2, b3);
        }
        else if (shellStyle == CassetteDesign.ShellStyle.WIDE_WINDOW)
        {
            // Wide panoramic rectangular window frame + smoked acrylic glass with 2 spindle cutouts
            Mesh3D.Part frame = mesh.addPart("window_frame", matBridge, false);
            float[][] winOut = sampleRoundedRect(0f, WIDE_WIN_CY, WIDE_WIN_HALF_W,      WIDE_WIN_HALF_H,      16f, 6);
            float[][] winIn  = sampleRoundedRect(0f, WIDE_WIN_CY, WIDE_WIN_HALF_W - 4f, WIDE_WIN_HALF_H - 4f, 12f, 6);

            connectRingSmoothCorners(frame, winOut,  Z_LABEL + 0.4f, winIn,  Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(frame, winIn,   Z_WINDOW_GLASS, winIn, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(frame, winIn,  -Z_WINDOW_GLASS, winOut, -(Z_LABEL + 0.4f), false);

            Mesh3D.Part glass = mesh.addPart("window_glass", matWindowGlass, true);
            List<float[][]> spindleHoles = List.of(spL, spR);
            addFlatCapWithHoles(glass, winIn, spindleHoles,  Z_WINDOW_GLASS, true);
            addFlatCapWithHoles(glass, winIn, spindleHoles, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(glass, spL, Z_WINDOW_GLASS, spL, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(glass, spR, Z_WINDOW_GLASS, spR, -Z_WINDOW_GLASS, false);
        }
        else if (shellStyle == CassetteDesign.ShellStyle.OVAL_WINDOW)
        {
            // Iconic figure-8 double-circle panoramic window frame + clear acrylic glass with 2 spindle cutouts
            Mesh3D.Part frame = mesh.addPart("window_frame", matBridge, false);
            float[][] figOut = sampleFigure8Loop(SPOOL_X, SPOOL_Y, 130f, 66f);
            float[][] figIn  = sampleFigure8Loop(SPOOL_X, SPOOL_Y, 126f, 62f);

            connectRingSmoothCorners(frame, figOut,  Z_LABEL + 0.4f, figIn,  Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(frame, figIn,   Z_WINDOW_GLASS, figIn, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(frame, figIn,  -Z_WINDOW_GLASS, figOut, -(Z_LABEL + 0.4f), false);

            Mesh3D.Part glass = mesh.addPart("window_glass", matWindowGlass, true);
            List<float[][]> spindleHoles = List.of(spL, spR);
            addFlatCapWithHoles(glass, figIn, spindleHoles,  Z_WINDOW_GLASS, true);
            addFlatCapWithHoles(glass, figIn, spindleHoles, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(glass, spL, Z_WINDOW_GLASS, spL, -Z_WINDOW_GLASS, false);
            connectRingSmoothCorners(glass, spR, Z_WINDOW_GLASS, spR, -Z_WINDOW_GLASS, false);
        }
    }

    // -------------------------------------------------------------------------
    // 5. Side A (+Z) and Side B (-Z) UV-Mapped Paper Labels (4 LabelShapes)
    // -------------------------------------------------------------------------

    private void buildLabels()
    {
        Mesh3D.Part labelA = mesh.addPart("label_side_a", matLabelA, false);
        Mesh3D.Part labelB = mesh.addPart("label_side_b", matLabelB, false);

        boolean onClearShell = shellStyle.isTranslucentShell();
        float zLbl = onClearShell ? Z_LABEL_ON_CLEAR : Z_LABEL;

        float[][] outer;
        List<float[][]> holes = new ArrayList<>();
        float yTop, yBot, halfW;

        if (labelShape == CassetteDesign.LabelShape.TOP_STRIP)
        {
            // Slim top title bar (Row 3 Col 1 & Row 4 Col 3 crystal look)
            halfW = 310f;
            yTop = 241.5f - 38f;
            yBot = 241.5f - 102f;
            outer = sampleRoundedRect(0f, (yTop + yBot) * 0.5f, halfW, (yTop - yBot) * 0.5f, 10f, 5);
        }
        else if (labelShape == CassetteDesign.LabelShape.CENTER_BAND)
        {
            // Vibrant mid-band sticker sitting on clear/smoked shell (Row 1 Col 4 & Row 4 Col 4!)
            halfW = LABEL_HALF_W;
            yTop = 241.5f - 52f;
            yBot = 241.5f - 316f;
            outer = sampleRoundedRect(0f, (yTop + yBot) * 0.5f, halfW, (yTop - yBot) * 0.5f, 14f, 6);
            // Wide rounded cutout exposing both reels & tape packs through the sticker
            holes.add(sampleRoundedRect(0f, 241.5f - 218f, 244f, 64f, 16f, 6));
        }
        else if (labelShape == CassetteDesign.LabelShape.MINIMAL_OVAL)
        {
            halfW = LABEL_HALF_W;
            yTop = LABEL_Y_TOP;
            yBot = LABEL_Y_BOT;
            outer = sampleRoundedRect(0f, LABEL_CY, LABEL_HALF_W, LABEL_HALF_H, 15f, 6);
            holes.add(sampleFigure8Loop(SPOOL_X, SPOOL_Y, 130f, 66f));
        }
        else
        {
            // FULL label
            halfW = LABEL_HALF_W;
            yTop = LABEL_Y_TOP;
            yBot = LABEL_Y_BOT;
            outer = sampleRoundedRect(0f, LABEL_CY, LABEL_HALF_W, LABEL_HALF_H, 15f, 6);
            if (shellStyle == CassetteDesign.ShellStyle.WIDE_WINDOW)
                holes.add(sampleRoundedRect(0f, WIDE_WIN_CY, WIDE_WIN_HALF_W, WIDE_WIN_HALF_H, 16f, 6));
            else
                holes.add(sampleRoundedRect(0f, 241.5f - 222f, 233f, 64f, 16f, 6));
        }

        addTexturedLabelCap(labelA, outer, holes,  zLbl, true,  halfW, yBot, yTop);
        addTexturedLabelCap(labelB, outer, holes, -zLbl, false, halfW, yBot, yTop);

        // Give opaque stickers applied on clear shells a subtle matte white adhesive backing facing inward
        if (onClearShell)
        {
            Mesh3D.Part adhesive = mesh.addPart("label_adhesive", matWindowBack, false);
            addFlatCapWithHoles(adhesive, outer, holes,  zLbl - 0.35f, false);
            addFlatCapWithHoles(adhesive, outer, holes, -zLbl + 0.35f, true);
        }
    }

    private void addTexturedLabelCap(Mesh3D.Part part, float[][] outer, List<float[][]> holes,
            float z, boolean sideA, float halfW, float yBot, float yTop)
    {
        float nz = sideA ? 1f : -1f;
        int total = outer.length;
        for (float[][] h : holes) total += h.length;

        double[] coords = new double[total * 2];
        int[] vIdx = new int[total];
        int[] holeIndices = holes.isEmpty() ? null : new int[holes.size()];

        float labelW = 2f * halfW;
        float labelH = yTop - yBot;

        int k = 0;
        for (float[] p : outer)
        {
            coords[k * 2] = p[0];
            coords[k * 2 + 1] = p[1];
            float u = sideA ? (p[0] + halfW) / labelW : (halfW - p[0]) / labelW;
            float v = (p[1] - yBot) / labelH;
            vIdx[k] = part.addVertex(p[0], p[1], z, 0f, 0f, nz, u, v);
            k++;
        }
        for (int hi = 0; hi < holes.size(); hi++)
        {
            holeIndices[hi] = k;
            for (float[] p : holes.get(hi))
            {
                coords[k * 2] = p[0];
                coords[k * 2 + 1] = p[1];
                float u = sideA ? (p[0] + halfW) / labelW : (halfW - p[0]) / labelW;
                float v = (p[1] - yBot) / labelH;
                vIdx[k] = part.addVertex(p[0], p[1], z, 0f, 0f, nz, u, v);
                k++;
            }
        }

        List<Integer> tris = Earcut.earcut(coords, holeIndices, 2);
        for (int i = 0; i < tris.size(); i += 3)
        {
            int a = tris.get(i), b = tris.get(i + 1), c = tris.get(i + 2);
            double area2 = (coords[b * 2] - coords[a * 2]) * (coords[c * 2 + 1] - coords[a * 2 + 1])
                         - (coords[b * 2 + 1] - coords[a * 2 + 1]) * (coords[c * 2] - coords[a * 2]);
            if (sideA ? (area2 >= 0) : (area2 < 0))
                part.addTriangle(vIdx[a], vIdx[b], vIdx[c]);
            else
                part.addTriangle(vIdx[a], vIdx[c], vIdx[b]);
        }
    }

    // -------------------------------------------------------------------------
    // 6. Five Real 3D Countersunk Domed Phillips Screws
    // -------------------------------------------------------------------------

    private void buildScrews()
    {
        Mesh3D.Part pocket = mesh.addPart("screw_pockets", matCavity, false);
        Mesh3D.Part screws = mesh.addPart("screws", matScrew, false);
        Mesh3D.Part slots  = mesh.addPart("screw_slots", matScrewSlot, false);

        for (int s = 0; s < SCREW_CENTERS.length; s++)
        {
            float cx = SCREW_CENTERS[s][0];
            float cy = SCREW_CENTERS[s][1];
            float zSurface = (s == 0) ? Z_TRAP : Z_SHELL;
            float angle = (float) (Math.PI / 6.0 + s * 0.43);

            for (int side = -1; side <= 1; side += 2)
            {
                boolean front = side > 0;
                float zTop = side * zSurface;
                float zFloor = side * (zSurface - 5.2f);

                float[][] pLoop = sampleCircle(cx, cy, SCREW_POCKET_R, 18);
                if (front)
                {
                    connectRingSmoothCorners(pocket, pLoop, zTop, pLoop, zFloor, false);
                    addFlatCapWithHoles(pocket, pLoop, null, zFloor, true);
                }
                else
                {
                    connectRingSmoothCorners(pocket, pLoop, zFloor, pLoop, zTop, false);
                    addFlatCapWithHoles(pocket, pLoop, null, zFloor, false);
                }

                buildDomedScrew(screws, slots, cx, cy, zFloor, side, angle);
            }
        }
    }

    private void buildDomedScrew(Mesh3D.Part headPart, Mesh3D.Part slotPart, float cx, float cy, float zBase, int side, float rotAngle)
    {
        int segs = 18;
        int rings = 4;
        float rMax = SCREW_HEAD_R;
        float hMax = 3.8f;

        int[][] ringIdx = new int[rings + 1][segs];
        for (int j = 0; j <= rings; j++)
        {
            float phi = (float) (j * (Math.PI * 0.5) / rings);
            float r = rMax * (float) Math.cos(phi);
            float h = hMax * (float) Math.sin(phi);
            float z = zBase + side * h;
            float nr = (float) Math.cos(phi) / rMax;
            float nz = side * ((float) Math.sin(phi) / hMax);

            for (int i = 0; i < segs; i++)
            {
                float a = (float) (2.0 * Math.PI * i / segs);
                float ca = (float) Math.cos(a), sa = (float) Math.sin(a);
                ringIdx[j][i] = headPart.addVertex(cx + r * ca, cy + r * sa, z, nr * ca, nr * sa, nz, 0f, 0f);
            }
        }

        for (int j = 0; j < rings; j++)
        {
            for (int i = 0; i < segs; i++)
            {
                int iNext = (i + 1) % segs;
                if (side > 0)
                    headPart.addQuadIndices(ringIdx[j][i], ringIdx[j][iNext], ringIdx[j + 1][iNext], ringIdx[j + 1][i]);
                else
                    headPart.addQuadIndices(ringIdx[j][i], ringIdx[j + 1][i], ringIdx[j + 1][iNext], ringIdx[j][iNext]);
            }
        }

        float armLen = rMax * 0.64f;
        float armHalfW = rMax * 0.14f;
        float zCross = zBase + side * (hMax + 0.35f);
        float zCrossBase = zBase + side * (hMax * 0.55f);

        for (int bar = 0; bar < 2; bar++)
        {
            float a = rotAngle + bar * (float) (Math.PI * 0.5);
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a);
            float[][] local = {
                { -armLen, -armHalfW }, { armLen, -armHalfW }, { armLen, armHalfW }, { -armLen, armHalfW }
            };
            float[][] world = new float[4][2];
            for (int k = 0; k < 4; k++)
            {
                world[k][0] = cx + local[k][0] * ca - local[k][1] * sa;
                world[k][1] = cy + local[k][0] * sa + local[k][1] * ca;
            }
            if (side > 0)
            {
                addFlatQuadChecked(slotPart,
                        world[0][0], world[0][1], zCross, world[1][0], world[1][1], zCross,
                        world[2][0], world[2][1], zCross, world[3][0], world[3][1], zCross, 0f, 0f, 1f);
                connectRingFlat(slotPart, world, zCross, world, zCrossBase, true);
            }
            else
            {
                addFlatQuadChecked(slotPart,
                        world[0][0], world[0][1], zCross, world[3][0], world[3][1], zCross,
                        world[2][0], world[2][1], zCross, world[1][0], world[1][1], zCross, 0f, 0f, -1f);
                connectRingFlat(slotPart, world, zCrossBase, world, zCross, true);
            }
        }
    }

    // -------------------------------------------------------------------------
    // 7. Internal Cavity Backing (Opaque-Shell Windows) & Dark Spindle Wells
    // -------------------------------------------------------------------------

    private void buildInternalCavity()
    {
        if (!shellStyle.isTranslucentShell())
        {
            Mesh3D.Part back = mesh.addPart("window_backing", matWindowBack, false);
            float[][] spL = sampleCircle(-SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1f, 24);
            float[][] spR = sampleCircle( SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 1f, 24);

            if (shellStyle == CassetteDesign.ShellStyle.STANDARD)
            {
                float x0 = -WIN_HALF_W - 2f, x1 = WIN_HALF_W + 2f;
                float y0 = WIN_Y_BOT - 2f, y1 = WIN_Y_TOP + 2f;
                addFlatQuadChecked(back, x0, y0,  1.0f, x1, y0,  1.0f, x1, y1,  1.0f, x0, y1,  1.0f, 0f, 0f,  1f);
                addFlatQuadChecked(back, x0, y0, -1.0f, x0, y1, -1.0f, x1, y1, -1.0f, x1, y0, -1.0f, 0f, 0f, -1f);
            }
            else if (shellStyle == CassetteDesign.ShellStyle.WIDE_WINDOW)
            {
                float[][] wLoop = sampleRoundedRect(0f, WIDE_WIN_CY, WIDE_WIN_HALF_W + 2f, WIDE_WIN_HALF_H + 2f, 16f, 6);
                addFlatCapWithHoles(back, wLoop, List.of(spL, spR),  1.0f, true);
                addFlatCapWithHoles(back, wLoop, List.of(spL, spR), -1.0f, false);
            }
            else if (shellStyle == CassetteDesign.ShellStyle.OVAL_WINDOW)
            {
                float[][] fLoop = sampleFigure8Loop(SPOOL_X, SPOOL_Y, 132f, 68f);
                addFlatCapWithHoles(back, fLoop, List.of(spL, spR),  1.0f, true);
                addFlatCapWithHoles(back, fLoop, List.of(spL, spR), -1.0f, false);
            }
        }

        // Dark recessed deck spindle backing discs inside the two spindle holes
        Mesh3D.Part cavity = mesh.addPart("spindle_wells", matCavity, false);
        for (int i = -1; i <= 1; i += 2)
        {
            float[][] disc = sampleCircle(i * SPOOL_X, SPOOL_Y, SPOOL_HOLE_R + 0.5f, 24);
            addFlatCapWithHoles(cavity, disc, null,  2.0f, true);
            addFlatCapWithHoles(cavity, disc, null, -2.0f, false);
        }
    }

    // -------------------------------------------------------------------------
    // 8. Real 3D Bottom-Left & Bottom-Right Spinning Guide Rollers ("Rodelas")
    // -------------------------------------------------------------------------

    private void buildGuideRollers()
    {
        Mesh3D.Part pins = mesh.addPart("guide_roller_pins", matCavity, false);

        for (int side = -1; side <= 1; side += 2)
        {
            float cx = side * ROLLER_X;
            float cy = ROLLER_Y;
            String tag = (side < 0) ? "left" : "right";

            // Stationary mounting pin spanning shell interior
            float[][] pinLoop = sampleCircle(cx, cy, ROLLER_PIN_R, 16);
            addFlatCapWithHoles(pins, pinLoop, null,  24.0f, true);
            addFlatCapWithHoles(pins, pinLoop, null, -24.0f, false);
            connectRingSmoothCorners(pins, pinLoop, 24.0f, pinLoop, -24.0f, true);

            // Spinning nylon guide roller (flanged pulley + 4 radial visual spokes)
            Mesh3D.Part pulley = mesh.addSpinningPart("guide_roller_" + tag, matRoller, cx, cy, ROLLER_SPIN_MULT);
            Mesh3D.Part spokes = mesh.addSpinningPart("guide_roller_spokes_" + tag, matRollerRib, cx, cy, ROLLER_SPIN_MULT);

            float[][] rPinHole = sampleCircle(cx, cy, ROLLER_PIN_R + 1.0f, 18);
            float[][] rBarrel  = sampleCircle(cx, cy, ROLLER_BARREL_R, 24);
            float[][] rFlange  = sampleCircle(cx, cy, ROLLER_FLANGE_R, 24);

            // Tape barrel cylinder (z = -14.2 .. +14.2)
            connectRingSmoothCorners(pulley, rBarrel, 14.2f, rBarrel, -14.2f, true);

            // Front & back guide flanges (z = ±14.2 .. ±17.8)
            for (int zSign = -1; zSign <= 1; zSign += 2)
            {
                float zIn = zSign * 14.2f;
                float zOut = zSign * 17.8f;
                if (zSign > 0)
                {
                    addFlatCapWithHoles(pulley, rFlange, Collections.singletonList(rPinHole), zOut, true);
                    addFlatCapWithHoles(pulley, rFlange, Collections.singletonList(rBarrel),  zIn,  false);
                    connectRingSmoothCorners(pulley, rFlange, zOut, rFlange, zIn, true);
                    connectRingSmoothCorners(pulley, rPinHole, zOut, rPinHole, zIn, false);
                }
                else
                {
                    addFlatCapWithHoles(pulley, rFlange, Collections.singletonList(rPinHole), zOut, false);
                    addFlatCapWithHoles(pulley, rFlange, Collections.singletonList(rBarrel),  zIn,  true);
                    connectRingSmoothCorners(pulley, rFlange, zIn, rFlange, zOut, true);
                    connectRingSmoothCorners(pulley, rPinHole, zIn, rPinHole, zOut, false);
                }
            }

            // 4 raised radial indicator spokes on front/back faces so the roller's spin is clearly visible!
            for (int k = 0; k < 4; k++)
            {
                float a = (float) (k * Math.PI * 0.5 + Math.PI * 0.25);
                float ca = (float) Math.cos(a), sa = (float) Math.sin(a);
                float r0 = ROLLER_PIN_R + 2.2f, r1 = ROLLER_FLANGE_R - 2.2f, hw = 2.0f;
                float[][] local = { { r0, -hw }, { r1, -hw }, { r1, hw }, { r0, hw } };
                float[][] world = new float[4][2];
                for (int v = 0; v < 4; v++)
                {
                    world[v][0] = cx + local[v][0] * ca - local[v][1] * sa;
                    world[v][1] = cy + local[v][0] * sa + local[v][1] * ca;
                }
                addFlatQuadChecked(spokes,
                        world[0][0], world[0][1],  18.5f, world[1][0], world[1][1],  18.5f,
                        world[2][0], world[2][1],  18.5f, world[3][0], world[3][1],  18.5f, 0f, 0f, 1f);
                addFlatQuadChecked(spokes,
                        world[0][0], world[0][1], -18.5f, world[3][0], world[3][1], -18.5f,
                        world[2][0], world[2][1], -18.5f, world[1][0], world[1][1], -18.5f, 0f, 0f, -1f);
            }
        }
    }

    // -------------------------------------------------------------------------
    // 9. Internal Pressure Pad Spring, Felt Pad & Lower Tape Guide Posts
    // -------------------------------------------------------------------------

    private void buildPressurePadAndPosts()
    {
        // Copper leaf spring behind bottom tape path (X -56..+56, Y -206..-202)
        Mesh3D.Part spring = mesh.addPart("pressure_pad_spring", matCopper, false);
        addBox(spring, -56f, 56f, -206f, -202.5f, -11.5f, 11.5f);

        // Dark felt pressure pad pressing against the magnetic tape at bottom-center
        Mesh3D.Part pad = mesh.addPart("pressure_pad_felt", matCavity, false);
        addBox(pad, -15f, 15f, -211.5f, -206f, -11.5f, 11.5f);

        // Two internal lower plastic guide posts framing the bottom head zone
        Mesh3D.Part posts = mesh.addPart("tape_guide_posts", matRoller, false);
        for (int side = -1; side <= 1; side += 2)
        {
            float[][] pLoop = sampleCircle(side * 144f, -200f, 7.5f, 14);
            addFlatCapWithHoles(posts, pLoop, null,  17f, true);
            addFlatCapWithHoles(posts, pLoop, null, -17f, false);
            connectRingSmoothCorners(posts, pLoop, 17f, pLoop, -17f, true);
        }
    }

    // -------------------------------------------------------------------------
    // 10. Dynamic 3D Running Magnetic Tape Ribbon (Exact Analytical Tangents!)
    // -------------------------------------------------------------------------

    private void buildRunningTapeRibbon(Mesh3D.Part part, float leftR, float rightR)
    {
        float zHalf = 13.0f;
        float thick = 3.5f; // solid 3D strip thickness so it is crisp from front, back & side!
        float rr = ROLLER_BARREL_R + 0.6f;

        // 1. Exact outer-left external tangent: left tape pack (-SPOOL_X, SPOOL_Y, leftR) -> left roller (-ROLLER_X, ROLLER_Y, rr)
        double dxL = (-ROLLER_X) - (-SPOOL_X);
        double dyL = ROLLER_Y - SPOOL_Y;
        double distL = Math.hypot(dxL, dyL);
        double thetaL = Math.atan2(dyL, dxL);
        double alphaL = Math.acos(Math.max(-1.0, Math.min(1.0, (leftR - rr) / distL)));
        double normAngleL = thetaL - alphaL; // outer-left outward normal (~171 deg)

        // 2. Exact outer-right external tangent: right tape pack (+SPOOL_X, SPOOL_Y, rightR) -> right roller (+ROLLER_X, ROLLER_Y, rr)
        double dxR = ROLLER_X - SPOOL_X;
        double dyR = ROLLER_Y - SPOOL_Y;
        double distR = Math.hypot(dxR, dyR);
        double thetaR = Math.atan2(dyR, dxR);
        double alphaR = Math.acos(Math.max(-1.0, Math.min(1.0, (rightR - rr) / distR)));
        double normAngleR = thetaR + alphaR; // outer-right outward normal (~+9 deg)

        // Build ordered polyline of the tape ribbon centerline from left pack -> left roller -> bottom -> right roller -> right pack
        List<float[]> pts = new ArrayList<>(40);

        // Start point on left tape pack
        pts.add(new float[] {
            (float) (-SPOOL_X + leftR * Math.cos(normAngleL)),
            (float) ( SPOOL_Y + leftR * Math.sin(normAngleL))
        });

        // Wrap around outer-bottom of left roller from normAngleL -> -PI/2 (270 deg)
        double startL = normAngleL;
        double endL = -Math.PI * 0.5;
        while (endL <= startL) endL += 2.0 * Math.PI;
        int arcSteps = 10;
        for (int i = 0; i <= arcSteps; i++)
        {
            double a = startL + (endL - startL) * i / arcSteps;
            pts.add(new float[] {
                (float) (-ROLLER_X + rr * Math.cos(a)),
                (float) ( ROLLER_Y + rr * Math.sin(a))
            });
        }

        // Slight inward dip past the bottom head/pressure pad, then wrap around right roller from -PI/2 -> normAngleR
        double startR = -Math.PI * 0.5;
        double endR = normAngleR;
        while (endR <= startR) endR += 2.0 * Math.PI;
        for (int i = 0; i <= arcSteps; i++)
        {
            double a = startR + (endR - startR) * i / arcSteps;
            pts.add(new float[] {
                (float) (ROLLER_X + rr * Math.cos(a)),
                (float) (ROLLER_Y + rr * Math.sin(a))
            });
        }

        // End point on right tape pack
        pts.add(new float[] {
            (float) (SPOOL_X + rightR * Math.cos(normAngleR)),
            (float) (SPOOL_Y + rightR * Math.sin(normAngleR))
        });

        // Extrude polyline into a solid 3D ribbon strip (width 2*zHalf, radial thickness thick)
        int n = pts.size();
        float[][] innerSide = new float[n][2];
        float[][] outerSide = new float[n][2];

        for (int i = 0; i < n; i++)
        {
            float[] prev = pts.get(Math.max(0, i - 1));
            float[] curr = pts.get(i);
            float[] next = pts.get(Math.min(n - 1, i + 1));
            float tx = next[0] - prev[0];
            float ty = next[1] - prev[1];
            float tLen = (float) Math.hypot(tx, ty);
            if (tLen < 1e-5f) { tx = 1f; ty = 0f; } else { tx /= tLen; ty /= tLen; }
            // Outward normal to the right of travel direction (downward along bottom run, outward on flanks)
            float nx = ty;
            float ny = -tx;
            innerSide[i][0] = curr[0] - nx * (thick * 0.35f);
            innerSide[i][1] = curr[1] - ny * (thick * 0.35f);
            outerSide[i][0] = curr[0] + nx * (thick * 0.65f);
            outerSide[i][1] = curr[1] + ny * (thick * 0.65f);
        }

        for (int i = 0; i < n - 1; i++)
        {
            float ix0 = innerSide[i][0], iy0 = innerSide[i][1];
            float ix1 = innerSide[i + 1][0], iy1 = innerSide[i + 1][1];
            float ox0 = outerSide[i][0], oy0 = outerSide[i][1];
            float ox1 = outerSide[i + 1][0], oy1 = outerSide[i + 1][1];

            // Front edge (+Z)
            addFlatQuadChecked(part, ix0, iy0,  zHalf, ox0, oy0,  zHalf, ox1, oy1,  zHalf, ix1, iy1,  zHalf, 0f, 0f,  1f);
            // Back edge (-Z)
            addFlatQuadChecked(part, ix0, iy0, -zHalf, ix1, iy1, -zHalf, ox1, oy1, -zHalf, ox0, oy0, -zHalf, 0f, 0f, -1f);
            // Outer broad face of magnetic tape
            float mx = (oy1 - oy0), my = -(ox1 - ox0);
            addFlatQuadChecked(part, ox0, oy0,  zHalf, ox0, oy0, -zHalf, ox1, oy1, -zHalf, ox1, oy1,  zHalf, mx, my, 0f);
            // Inner broad face of magnetic tape
            addFlatQuadChecked(part, ix0, iy0, -zHalf, ix0, iy0,  zHalf, ix1, iy1,  zHalf, ix1, iy1, -zHalf, -mx, -my, 0f);
        }
    }

    // -------------------------------------------------------------------------
    // 11. Rotating 3D Spoked Reels & Wound Tape Packs
    // -------------------------------------------------------------------------

    private void buildSpool(String baseName, float cx, float cy)
    {
        Mesh3D.Part hubPart    = mesh.addSpinningPart(baseName,           matSpool,       cx, cy, 1.0f);
        Mesh3D.Part ribPart    = mesh.addSpinningPart(baseName + "_ribs", matSpoolRib,    cx, cy, 1.0f);
        Mesh3D.Part markerPart = mesh.addSpinningPart(baseName + "_mark", matSpoolMarker, cx, cy, 1.0f);

        float[][] rIn  = sampleCircle(cx, cy, 35.5f, 28);
        float[][] rInB = sampleCircle(cx, cy, 37.5f, 28);
        float[][] rOut = sampleCircle(cx, cy, 45.5f, 28);
        float zHub = 25.0f;
        float zHubBevel = 22.8f;

        addFlatCapWithHoles(hubPart, rOut, Collections.singletonList(rInB),  zHub, true);
        addFlatCapWithHoles(hubPart, rOut, Collections.singletonList(rInB), -zHub, false);
        connectRingSmoothCorners(hubPart, rInB,  zHub,      rIn,  zHubBevel, false);
        connectRingSmoothCorners(hubPart, rIn,   zHubBevel, rIn, -zHubBevel, false);
        connectRingSmoothCorners(hubPart, rIn,  -zHubBevel, rInB, -zHub,     false);
        connectRingSmoothCorners(hubPart, rOut,  zHub,      rOut, -zHub,     true);

        float toothHalfW = 4.2f;
        float zTooth = 23.0f;
        for (int t = 0; t < 6; t++)
        {
            float a = (float) (t * Math.PI / 3.0);
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a);
            float[][] local = {
                { 25.5f, -toothHalfW * 0.8f }, { 38.0f, -toothHalfW },
                { 38.0f,  toothHalfW },        { 25.5f,  toothHalfW * 0.8f }
            };
            float[][] world = new float[4][2];
            for (int k = 0; k < 4; k++)
            {
                world[k][0] = cx + local[k][0] * ca - local[k][1] * sa;
                world[k][1] = cy + local[k][0] * sa + local[k][1] * ca;
            }
            addFlatQuadChecked(hubPart,
                    world[0][0], world[0][1],  zTooth, world[1][0], world[1][1],  zTooth,
                    world[2][0], world[2][1],  zTooth, world[3][0], world[3][1],  zTooth, 0f, 0f, 1f);
            addFlatQuadChecked(hubPart,
                    world[0][0], world[0][1], -zTooth, world[3][0], world[3][1], -zTooth,
                    world[2][0], world[2][1], -zTooth, world[1][0], world[1][1], -zTooth, 0f, 0f, -1f);
            connectRingFlat(hubPart, world, zTooth, world, -zTooth, true);
        }

        float[][] flangeOut = sampleCircle(cx, cy, TAPE_MIN_R, 36);
        float zFlange = 16.5f;
        addFlatCapWithHoles(hubPart, flangeOut, Collections.singletonList(rOut),  zFlange, true);
        addFlatCapWithHoles(hubPart, flangeOut, Collections.singletonList(rOut), -zFlange, false);
        connectRingSmoothCorners(hubPart, flangeOut, zFlange, flangeOut, -zFlange, true);

        int numRibs = 23;
        float zRib = 17.5f;
        for (int r = 0; r < numRibs; r++)
        {
            Mesh3D.Part target = (r == 0) ? markerPart : ribPart;
            float a = (float) (2.0 * Math.PI * r / numRibs);
            float ca = (float) Math.cos(a), sa = (float) Math.sin(a);
            float r0 = 48f;
            float r1 = (r == 0) ? (TAPE_MIN_R - 3f) : (TAPE_MIN_R - 8f);
            float hw = 3.2f;
            float[][] local = { { r0, -hw }, { r1, -hw }, { r1, hw }, { r0, hw } };
            float[][] world = new float[4][2];
            for (int k = 0; k < 4; k++)
            {
                world[k][0] = cx + local[k][0] * ca - local[k][1] * sa;
                world[k][1] = cy + local[k][0] * sa + local[k][1] * ca;
            }
            addFlatQuadChecked(target,
                    world[0][0], world[0][1],  zRib, world[1][0], world[1][1],  zRib,
                    world[2][0], world[2][1],  zRib, world[3][0], world[3][1],  zRib, 0f, 0f, 1f);
            addFlatQuadChecked(target,
                    world[0][0], world[0][1], -zRib, world[3][0], world[3][1], -zRib,
                    world[2][0], world[2][1], -zRib, world[1][0], world[1][1], -zRib, 0f, 0f, -1f);
            connectRingFlat(target, world, zRib, world, zFlange, true);
            connectRingFlat(target, world, -zFlange, world, -zRib, true);
        }
    }

    private void buildTapePackCylinder(Mesh3D.Part part, float cx, float cy, float innerR, float outerR)
    {
        if (outerR <= innerR + 0.5f)
            return;

        int segs = 40;
        float zFace = 15.6f;
        float zBevel = 13.8f;
        float[][] rIn  = sampleCircle(cx, cy, innerR, segs);
        float[][] rOut = sampleCircle(cx, cy, outerR, segs);
        float[][] rTop = sampleCircle(cx, cy, Math.max(innerR + 0.5f, outerR - 1.8f), segs);

        addFlatCapWithHoles(part, rTop, Collections.singletonList(rIn),  zFace, true);
        addFlatCapWithHoles(part, rTop, Collections.singletonList(rIn), -zFace, false);
        connectRingSmoothCorners(part, rTop,  zFace,   rOut,  zBevel, true);
        connectRingSmoothCorners(part, rOut,  zBevel,  rOut, -zBevel, true);
        connectRingSmoothCorners(part, rOut, -zBevel,  rTop, -zFace,  true);
    }

    // -------------------------------------------------------------------------
    // Texture Generators
    // -------------------------------------------------------------------------

    private static BufferedImage renderLabelTexture(CassetteDesignDataModel design, CassetteSide side, CassetteDesign.LabelShape shape)
    {
        double lw, lh;
        if (shape == CassetteDesign.LabelShape.TOP_STRIP)
        {
            lw = 620.0; lh = 64.0;
        }
        else if (shape == CassetteDesign.LabelShape.CENTER_BAND)
        {
            lw = 680.0; lh = 264.0;
        }
        else
        {
            lw = 680.0; lh = 320.0;
        }

        int texW = (int) Math.round(lw * 2.0);
        int texH = (int) Math.round(lh * 2.0);
        BufferedImage img = new BufferedImage(texW, texH, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g2 = img.createGraphics();
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);
        g2.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON);
        g2.setRenderingHint(RenderingHints.KEY_RENDERING, RenderingHints.VALUE_RENDER_QUALITY);
        g2.setRenderingHint(RenderingHints.KEY_STROKE_CONTROL, RenderingHints.VALUE_STROKE_PURE);

        AffineTransform tx = AffineTransform.getScaleInstance(2.0, 2.0);
        design.paintLabel(g2, tx, side, lw, lh);
        g2.dispose();
        return img;
    }

    private static BufferedImage createWindowGlassTexture()
    {
        int w = 316, h = 162;
        BufferedImage img = new BufferedImage(w, h, BufferedImage.TYPE_INT_ARGB);
        Graphics2D g2 = img.createGraphics();
        g2.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON);

        g2.setColor(new Color(225, 236, 245, 22));
        g2.fillRect(0, 0, w, h);

        g2.setStroke(new BasicStroke(2.2f, BasicStroke.CAP_ROUND, BasicStroke.JOIN_ROUND));
        g2.setColor(new Color(35, 33, 30, 120));
        for (int t = -60; t <= 60; t += 15)
        {
            int x = (int) Math.round((t + 79.0) * 2.0);
            int len = (t % 30 == 0) ? 24 : 13;
            g2.drawLine(x, 6, x, 6 + len);
            g2.drawLine(x, h - 6, x, h - 6 - len);
        }

        g2.dispose();
        return img;
    }

    // -------------------------------------------------------------------------
    // Geometry & Contour Helpers
    // -------------------------------------------------------------------------

    private void addTrapezoidHoleLoops(List<float[][]> out, float expand)
    {
        float pinY = 241.5f - 455f;
        out.add(sampleCircle( 183.5f, pinY, 18f + expand, 20));
        out.add(sampleCircle(-183.5f, pinY, 18f + expand, 20));

        float sqY = 241.5f - 440f;
        out.add(sampleRoundedRect( 104.5f, sqY, 15f + expand, 15f + expand, 8f + expand * 0.5f, 4));
        out.add(sampleRoundedRect(-104.5f, sqY, 15f + expand, 15f + expand, 8f + expand * 0.5f, 4));
    }

    /**
     * Generates a strictly CCW smooth figure-8 / double-circle panoramic window contour around both spools.
     */
    private static float[][] sampleFigure8Loop(float centerX, float cy, float lobeR, float waistHalfH)
    {
        List<float[]> pts = new ArrayList<>(72);
        double splitDeg = 122.0; // where lobe smoothly joins concave center bridge
        double splitRad = Math.toRadians(splitDeg);
        int lobeSteps = 22;
        int bridgeSteps = 10;

        // 1. Right lobe arc: -splitRad -> +splitRad
        for (int i = 0; i <= lobeSteps; i++)
        {
            double a = -splitRad + (2.0 * splitRad) * i / lobeSteps;
            pts.add(new float[] {
                centerX + (float) (lobeR * Math.cos(a)),
                cy + (float) (lobeR * Math.sin(a))
            });
        }

        // 2. Smooth top concave bridge from right lobe top -> (0, cy + waistHalfH) -> left lobe top
        float rx = centerX + (float) (lobeR * Math.cos(splitRad));
        float ry = cy + (float) (lobeR * Math.sin(splitRad));
        for (int i = 1; i < bridgeSteps; i++)
        {
            double u = (double) i / bridgeSteps; // 0..1
            float x = (float) (rx * (1.0 - 2.0 * u));
            double s = Math.sin(Math.PI * u);
            float y = (float) (ry - (ry - (cy + waistHalfH)) * (s * s));
            pts.add(new float[] { x, y });
        }

        // 3. Left lobe arc: (PI - splitRad) -> (PI + splitRad)
        double leftStart = Math.PI - splitRad;
        double leftEnd = Math.PI + splitRad;
        for (int i = 0; i <= lobeSteps; i++)
        {
            double a = leftStart + (leftEnd - leftStart) * i / lobeSteps;
            pts.add(new float[] {
                -centerX + (float) (lobeR * Math.cos(a)),
                cy + (float) (lobeR * Math.sin(a))
            });
        }

        // 4. Smooth bottom concave bridge from left lobe bottom -> (0, cy - waistHalfH) -> right lobe bottom
        float lyBot = cy - (float) (lobeR * Math.sin(splitRad));
        for (int i = 1; i < bridgeSteps; i++)
        {
            double u = (double) i / bridgeSteps;
            float x = (float) (-rx * (1.0 - 2.0 * u));
            double s = Math.sin(Math.PI * u);
            float y = (float) (lyBot + ((cy - waistHalfH) - lyBot) * (s * s));
            pts.add(new float[] { x, y });
        }

        return pts.toArray(new float[0][]);
    }

    private static float[][] sampleRoundedRect(float cx, float cy, float halfW, float halfH, float r, int cornerSteps)
    {
        r = Math.max(0.5f, Math.min(r, Math.min(halfW - 0.5f, halfH - 0.5f)));
        int ptsPerCorner = cornerSteps + 1;
        float[][] pts = new float[4 * ptsPerCorner][2];
        float[] cxs = { cx + halfW - r, cx - halfW + r, cx - halfW + r, cx + halfW - r };
        float[] cys = { cy + halfH - r, cy + halfH - r, cy - halfH + r, cy - halfH + r };
        int idx = 0;
        for (int c = 0; c < 4; c++)
        {
            double a0 = c * (Math.PI * 0.5);
            for (int s = 0; s <= cornerSteps; s++)
            {
                double a = a0 + (Math.PI * 0.5) * s / cornerSteps;
                pts[idx][0] = cxs[c] + (float) (r * Math.cos(a));
                pts[idx][1] = cys[c] + (float) (r * Math.sin(a));
                idx++;
            }
        }
        return pts;
    }

    private static float[][] sampleCircle(float cx, float cy, float r, int segments)
    {
        float[][] pts = new float[segments][2];
        for (int i = 0; i < segments; i++)
        {
            double a = 2.0 * Math.PI * i / segments;
            pts[i][0] = cx + (float) (r * Math.cos(a));
            pts[i][1] = cy + (float) (r * Math.sin(a));
        }
        return pts;
    }

    private static void addBox(Mesh3D.Part part, float x0, float x1, float y0, float y1, float z0, float z1)
    {
        addFlatQuadChecked(part, x0, y0, z1, x1, y0, z1, x1, y1, z1, x0, y1, z1, 0f, 0f,  1f);
        addFlatQuadChecked(part, x0, y0, z0, x0, y1, z0, x1, y1, z0, x1, y0, z0, 0f, 0f, -1f);
        addFlatQuadChecked(part, x0, y1, z1, x1, y1, z1, x1, y1, z0, x0, y1, z0, 0f,  1f, 0f);
        addFlatQuadChecked(part, x0, y0, z0, x1, y0, z0, x1, y0, z1, x0, y0, z1, 0f, -1f, 0f);
        addFlatQuadChecked(part, x1, y0, z1, x1, y0, z0, x1, y1, z0, x1, y1, z1,  1f, 0f, 0f);
        addFlatQuadChecked(part, x0, y0, z0, x0, y0, z1, x0, y1, z1, x0, y1, z0, -1f, 0f, 0f);
    }

    private static void addFlatCapWithHoles(Mesh3D.Part part, float[][] outer, List<float[][]> holes, float z, boolean facingFront)
    {
        int total = outer.length;
        int holeCount = holes == null ? 0 : holes.size();
        for (int h = 0; h < holeCount; h++)
            total += holes.get(h).length;

        double[] coords = new double[total * 2];
        int[] vIdx = new int[total];
        int[] holeIndices = holeCount == 0 ? null : new int[holeCount];

        float nz = facingFront ? 1f : -1f;
        int k = 0;
        for (float[] p : outer)
        {
            coords[k * 2] = p[0];
            coords[k * 2 + 1] = p[1];
            vIdx[k] = part.addVertex(p[0], p[1], z, 0f, 0f, nz, 0f, 0f);
            k++;
        }
        for (int h = 0; h < holeCount; h++)
        {
            holeIndices[h] = k;
            for (float[] p : holes.get(h))
            {
                coords[k * 2] = p[0];
                coords[k * 2 + 1] = p[1];
                vIdx[k] = part.addVertex(p[0], p[1], z, 0f, 0f, nz, 0f, 0f);
                k++;
            }
        }

        List<Integer> tris = Earcut.earcut(coords, holeIndices, 2);
        for (int i = 0; i < tris.size(); i += 3)
        {
            int a = tris.get(i), b = tris.get(i + 1), c = tris.get(i + 2);
            double area2 = (coords[b * 2] - coords[a * 2]) * (coords[c * 2 + 1] - coords[a * 2 + 1])
                         - (coords[b * 2 + 1] - coords[a * 2 + 1]) * (coords[c * 2] - coords[a * 2]);
            if (facingFront ? (area2 >= 0) : (area2 < 0))
                part.addTriangle(vIdx[a], vIdx[b], vIdx[c]);
            else
                part.addTriangle(vIdx[a], vIdx[c], vIdx[b]);
        }
    }

    private static void connectRingSmoothCorners(Mesh3D.Part part, float[][] loopA, float zA, float[][] loopB, float zB, boolean outward)
    {
        int n = loopA.length;
        float[][] faceN = new float[n][3];

        for (int i = 0; i < n; i++)
        {
            int next = (i + 1) % n;
            float ax = loopA[i][0],    ay = loopA[i][1];
            float bx = loopB[i][0],    by = loopB[i][1];
            float cx = loopB[next][0], cy = loopB[next][1];
            float dx = loopA[next][0], dy = loopA[next][1];

            float e1x, e1y, e1z, e2x, e2y, e2z;
            if (outward)
            {
                e1x = bx - ax; e1y = by - ay; e1z = zB - zA;
                e2x = dx - ax; e2y = dy - ay; e2z = 0f;
            }
            else
            {
                e1x = dx - ax; e1y = dy - ay; e1z = 0f;
                e2x = bx - ax; e2y = by - ay; e2z = zB - zA;
            }
            float nx = e1y * e2z - e1z * e2y;
            float ny = e1z * e2x - e1x * e2z;
            float nz = e1x * e2y - e1y * e2x;
            float len = (float) Math.sqrt(nx * nx + ny * ny + nz * nz);
            if (len > 1e-6f)
            {
                faceN[i][0] = nx / len;
                faceN[i][1] = ny / len;
                faceN[i][2] = nz / len;
            }
            else
            {
                float mx = (bx + cx - ax - dx) * 0.5f;
                float my = (by + cy - ay - dy) * 0.5f;
                float mlen = (float) Math.sqrt(mx * mx + my * my);
                faceN[i][0] = mlen > 1e-6f ? mx / mlen : 0f;
                faceN[i][1] = mlen > 1e-6f ? my / mlen : 0f;
                faceN[i][2] = 0f;
            }
        }

        final float SMOOTH_COS = 0.78f;

        for (int i = 0; i < n; i++)
        {
            int prev = (i - 1 + n) % n;
            int next = (i + 1) % n;

            float[] fn = faceN[i];
            float[] nStart = blendNormal(fn, faceN[prev], SMOOTH_COS);
            float[] nEnd   = blendNormal(fn, faceN[next], SMOOTH_COS);

            float ax = loopA[i][0],    ay = loopA[i][1];
            float bx = loopB[i][0],    by = loopB[i][1];
            float cx = loopB[next][0], cy = loopB[next][1];
            float dx = loopA[next][0], dy = loopA[next][1];

            if (outward)
            {
                part.addSmoothQuad(
                        ax, ay, zA, nStart[0], nStart[1], nStart[2],
                        bx, by, zB, nStart[0], nStart[1], nStart[2],
                        cx, cy, zB, nEnd[0],   nEnd[1],   nEnd[2],
                        dx, dy, zA, nEnd[0],   nEnd[1],   nEnd[2]);
            }
            else
            {
                part.addSmoothQuad(
                        ax, ay, zA, nStart[0], nStart[1], nStart[2],
                        dx, dy, zA, nEnd[0],   nEnd[1],   nEnd[2],
                        cx, cy, zB, nEnd[0],   nEnd[1],   nEnd[2],
                        bx, by, zB, nStart[0], nStart[1], nStart[2]);
            }
        }
    }

    private static void connectRingFlat(Mesh3D.Part part, float[][] loopA, float zA, float[][] loopB, float zB, boolean outward)
    {
        int n = loopA.length;
        for (int i = 0; i < n; i++)
        {
            int next = (i + 1) % n;
            if (outward)
            {
                part.addFlatQuad(
                        loopA[i][0], loopA[i][1], zA, loopB[i][0], loopB[i][1], zB,
                        loopB[next][0], loopB[next][1], zB, loopA[next][0], loopA[next][1], zA);
            }
            else
            {
                part.addFlatQuad(
                        loopA[i][0], loopA[i][1], zA, loopA[next][0], loopA[next][1], zA,
                        loopB[next][0], loopB[next][1], zB, loopB[i][0], loopB[i][1], zB);
            }
        }
    }

    private static void addStripEdge(Mesh3D.Part part, float[] a0, float[] a1, float zA, float[] b0, float[] b1, float zB)
    {
        part.addFlatQuad(a0[0], a0[1], zA, b0[0], b0[1], zB, b1[0], b1[1], zB, a1[0], a1[1], zA);
    }

    private static void addFlatTriangleChecked(Mesh3D.Part part,
            float x0, float y0, float z0, float x1, float y1, float z1, float x2, float y2, float z2,
            float wantNx, float wantNy, float wantNz)
    {
        float e1x = x1 - x0, e1y = y1 - y0, e1z = z1 - z0;
        float e2x = x2 - x0, e2y = y2 - y0, e2z = z2 - z0;
        float nx = e1y * e2z - e1z * e2y;
        float ny = e1z * e2x - e1x * e2z;
        float nz = e1x * e2y - e1y * e2x;
        float dot = nx * wantNx + ny * wantNy + nz * wantNz;
        if (dot >= 0f)
            part.addFlatTriangle(x0, y0, z0, 0f, 0f, x1, y1, z1, 1f, 0f, x2, y2, z2, 0f, 1f);
        else
            part.addFlatTriangle(x0, y0, z0, 0f, 0f, x2, y2, z2, 0f, 1f, x1, y1, z1, 1f, 0f);
    }

    private static void addFlatQuadChecked(Mesh3D.Part part,
            float x0, float y0, float z0, float x1, float y1, float z1,
            float x2, float y2, float z2, float x3, float y3, float z3,
            float wantNx, float wantNy, float wantNz)
    {
        float e1x = x1 - x0, e1y = y1 - y0, e1z = z1 - z0;
        float e2x = x2 - x0, e2y = y2 - y0, e2z = z2 - z0;
        float nx = e1y * e2z - e1z * e2y;
        float ny = e1z * e2x - e1x * e2z;
        float nz = e1x * e2y - e1y * e2x;
        float dot = nx * wantNx + ny * wantNy + nz * wantNz;
        if (dot >= 0f)
            part.addFlatQuad(x0, y0, z0, x1, y1, z1, x2, y2, z2, x3, y3, z3);
        else
            part.addFlatQuad(x0, y0, z0, x3, y3, z3, x2, y2, z2, x1, y1, z1);
    }

    private static float[] blendNormal(float[] a, float[] b, float thresholdCos)
    {
        float dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        if (dot < thresholdCos)
            return a;
        float x = a[0] + b[0], y = a[1] + b[1], z = a[2] + b[2];
        float len = (float) Math.sqrt(x * x + y * y + z * z);
        if (len < 1e-6f)
            return a;
        return new float[] { x / len, y / len, z / len };
    }

    private static Color scaleColor(Color c, float factor)
    {
        int r = Math.max(0, Math.min(255, Math.round(c.getRed() * factor)));
        int g = Math.max(0, Math.min(255, Math.round(c.getGreen() * factor)));
        int b = Math.max(0, Math.min(255, Math.round(c.getBlue() * factor)));
        return new Color(r, g, b);
    }

    /**
     * Ensures crystal polycarbonate shells stay luminous and glassy even when an existing cassette has a dark default caseColor.
     */
    private static Color brightenForCrystal(Color c)
    {
        double lum = (0.299 * c.getRed() + 0.587 * c.getGreen() + 0.114 * c.getBlue()) / 255.0;
        if (lum >= 0.62)
            return c;
        // Blend toward cool crystal ice-white while preserving any hue tint the user picked
        int r = Math.min(255, (int) Math.round(c.getRed() * 0.42 + 216 * 0.58));
        int g = Math.min(255, (int) Math.round(c.getGreen() * 0.42 + 234 * 0.58));
        int b = Math.min(255, (int) Math.round(c.getBlue() * 0.42 + 245 * 0.58));
        return new Color(r, g, b);
    }
}
