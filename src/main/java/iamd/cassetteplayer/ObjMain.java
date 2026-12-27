package iamd.cassetteplayer;

import java.awt.Color;
import java.awt.Desktop;
import java.io.File;
import java.io.IOException;

import iamd.cassetteplayer.model.CassetteDesignDataModel;
import iamd.cassetteplayer.render3d.CassetteMesh3D;
import iamd.cassetteplayer.render3d.ObjExporter3D;

/**
 * Standalone entry point to export the exact live 3D cassette mesh (.obj + .mtl + label textures)
 * for direct inspection in external 3D applications (Blender, Windows 3D Viewer, MeshLab, etc.).
 */
public class ObjMain
{
    public static void main(String[] args) throws IOException
    {
        File objOutputFile = args.length > 0 ? new File(args[0]) : new File("C:\\tmp\\cassette.obj");
        boolean openDesktop = args.length <= 1 || !"--no-open".equals(args[1]);

        CassetteDesignDataModel design = new CassetteDesignDataModel();
        design.setDesign(CassetteDesign.CRYSTAL_CLEAR);
        design.setCaseColor(new Color(0xd0e8f8));
        design.setLabelColor(new Color[] { new Color(0xf7f5fb), new Color(0x8c3b9c) });
        design.setTextColor(new Color(0x181a1f));
        design.setSpoolColor(new Color(0xe8e4db));

        CassetteSide sideA = new CassetteSide(Cassette.Side.A);
        sideA.setHeaderLine("TDK SA-90 HIGH BIAS");
        sideA.setBodyText("01. Intro\n02. Midnight Tape\n03. Analog Dreams");

        CassetteSide sideB = new CassetteSide(Cassette.Side.B);
        sideB.setHeaderLine("TDK SA-90 HIGH BIAS");
        sideB.setBodyText("04. Chrome Horizon\n05. Rewind 1994\n06. Outro");

        CassetteMesh3D cassetteMesh = new CassetteMesh3D(design, sideA, sideB);
        cassetteMesh.updateTapePacks(0.32f);

        ObjExporter3D.export(cassetteMesh.mesh, objOutputFile, 0.35f);

        System.out.println("Exported 3D cassette OBJ (" + cassetteMesh.mesh.getTotalTriangles() + " triangles) to: "
                + objOutputFile.getAbsolutePath());

        if (openDesktop && Desktop.isDesktopSupported())
            Desktop.getDesktop().open(objOutputFile);
    }
}
