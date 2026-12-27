package iamd.cassetteplayer.serialize;

import java.awt.Color;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.NoSuchFileException;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;

import javax.swing.JOptionPane;

import org.jaudiotagger.audio.exceptions.CannotReadException;
import org.jaudiotagger.audio.exceptions.InvalidAudioFrameException;
import org.jaudiotagger.audio.exceptions.ReadOnlyFileException;
import org.jaudiotagger.tag.TagException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.json.JSONTokener;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.Cassette.Side;
import iamd.cassetteplayer.CassetteDesign;
import iamd.cassetteplayer.CassetteSide;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper.MP3CachedData;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.ui.ErrorMessage;
import javazoom.jl.decoder.JavaLayerException;

public class CassetteLibrarySerialization
{
    static final private File file = new File(System.getProperty("user.home") + File.separator + ".cassettelibrary.json");

    // Contributed by ro0tf1sh: safe atomic saves & skip rewriting unchanged libraries.
    //  - Nothing changed in the player: the file is not touched at all.
    //  - The file was changed by someone else while the player was open:
    //    the file stays as it is and the state of this player goes to a copy next to it.
    //  - Otherwise the file is replaced atomically, so a crash never leaves half a library behind.
    static private String loadedContent = null;
    static private long loadedModified = 0, loadedLength = -1;

    static private String serialize(CassetteLibraryDataModel libraryDataModel)
    {
        return CassetteLibrarySerialization.toJSON(libraryDataModel).toString(4);
    }

    static private void rememberFileState()
    {
        loadedModified = file.exists() ? file.lastModified() : 0;
        loadedLength = file.exists() ? file.length() : -1;
    }

    static private boolean fileChangedByOthers()
    {
        long modified = file.exists() ? file.lastModified() : 0;
        long length = file.exists() ? file.length() : -1;

        return modified != loadedModified || length != loadedLength;
    }

    /** True while the file holds something that was not understood when it was read. */
    static private boolean incomplete = false;

    static public void open(CassettePlayerDataModel playerDataModel, CassetteLibraryDataModel libraryDataModel)
    {
        incomplete = false;

        rememberFileState();

        String stored = null;

        try (Reader fr = Files.newBufferedReader(file.toPath(), StandardCharsets.UTF_8))
        {
            CassetteLibrarySerialization.fromJSON(playerDataModel, libraryDataModel, new JSONTokener(fr));

            stored = new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
        }
        catch (FileNotFoundException | NoSuchFileException e1)
        {
            // Do nothing
        }
        catch (IOException e1)
        {
            ErrorMessage.showErrorMessage(e1);
        }

        // Compared with what is in the file, not with what was understood from it: a library in the format of
        // version 0.1.2 (paths only) is then stored once with the data of its tracks, and the next start does
        // not have to read every file again. If the file could not be read, nothing counts as changed.
        loadedContent = stored != null ? stored : serialize(libraryDataModel);
    }
    
    static public void save(CassetteLibraryDataModel libraryDataModel)
    {
        String content = serialize(libraryDataModel);

        if (content.equals(loadedContent))
            return;

        try
        {
            if (fileChangedByOthers())
            {
                File copy = new File(file.getPath() + ".player-" + new SimpleDateFormat("yyyyMMdd-HHmmss").format(new Date()));

                Files.write(copy.toPath(), content.getBytes(StandardCharsets.UTF_8));

                JOptionPane.showMessageDialog(null,
                        iamd.cassetteplayer.Texts.t("The cassette library was changed by another program while this player was open.") + "\n"
                        + iamd.cassetteplayer.Texts.t("It was left untouched. The changes made in this player were saved to:") + "\n" + copy,
                        "Cassette Retro Player", JOptionPane.WARNING_MESSAGE);
                return;
            }

            // Contributed by ro0tf1sh: preserve unreadable library file before overwriting
            if (incomplete && file.isFile())
            {
                Files.copy(file.toPath(), new File(file.getPath() + ".unreadable-" + new SimpleDateFormat("yyyyMMdd-HHmmss").format(new Date())).toPath());

                incomplete = false;
            }

            Path temporary = Files.createTempFile(file.toPath().toAbsolutePath().getParent(), ".cassettelibrary", ".tmp");

            try
            {
                Files.write(temporary, content.getBytes(StandardCharsets.UTF_8));
                try
                {
                    Files.move(temporary, file.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
                }
                catch (AtomicMoveNotSupportedException e)
                {
                    Files.move(temporary, file.toPath(), StandardCopyOption.REPLACE_EXISTING);
                }
            }
            finally
            {
                Files.deleteIfExists(temporary);
            }

            loadedContent = content;
            rememberFileState();
        }
        catch (IOException e1)
        {
            ErrorMessage.showErrorMessage(e1);
        }
    }

    /**
     * Contributed by ro0tf1sh: reads a track in both library formats (plain path from 0.1.2 or cached object).
     */
    static private MP3CachedData toCachedData(CassettePlayerDataModel playerDataModel, Object track)
            throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        if (track instanceof JSONObject)
            return new MP3CachedData((JSONObject) track);

        MP3CachedData cachedData = MP3FilePlayerWrapper.createFromFile(playerDataModel, new File(track.toString())).getKnownFile();

        if (cachedData == null)
            throw new IOException("Cannot read " + track);

        return cachedData;
    }

    static private JSONObject createSide(CassetteSide cassetteSideA)
    {
        JSONArray trackList = new JSONArray();
        
        for (MP3FilePlayerWrapper filePlayer : cassetteSideA.getAllAudioPlayers())
        {
            if (filePlayer.file != null)
                trackList.put(filePlayer.getKnownFile().toJSONObject());
        }

        JSONObject side = new JSONObject();
        side.put("headerLine", cassetteSideA.getHeaderLine());
        side.put("bodyText",   cassetteSideA.getBodyText());
        side.put("tracks", trackList);
        return side;
    }

    static private JSONArray toJSON(CassetteLibraryDataModel libraryDataModel)
    {
        JSONArray cassettes = new JSONArray();

        for (iamd.cassetteplayer.Cassette inputCassette : libraryDataModel.getCassettes())
        {
            JSONObject design = new JSONObject();
            design.put("type", inputCassette.getDesignDataModel().getDesign().name());
            design.put("headerFontFamily", inputCassette.getDesignDataModel().getHeaderFontFamily());
            design.put("bodyTextFontFamily", inputCassette.getDesignDataModel().getBodyTextFontFamily());
            design.put("caseColor", colorToString(inputCassette.getDesignDataModel().getCaseColor()));
            
            JSONArray labelColors = new JSONArray();
            for (Color color : inputCassette.getDesignDataModel().getLabelColor())
                labelColors.put(colorToString(color));
            design.put("labelColor", labelColors);
            design.put("spoolColor", colorToString(inputCassette.getDesignDataModel().getSpoolColor()));
            design.put("textColor", colorToString(inputCassette.getDesignDataModel().getTextColor()));

            JSONObject status = new JSONObject();
            status.put("side", inputCassette.getCurrentSide().name());
            status.put("progress" , inputCassette.getProgress());
            
            JSONObject cassette = new JSONObject();
            cassette.put("design", design);
            cassette.put("status", status);
            cassette.put("sideA", createSide(inputCassette.getCassetteSide(iamd.cassetteplayer.Cassette.Side.A)));
            cassette.put("sideB", createSide(inputCassette.getCassetteSide(iamd.cassetteplayer.Cassette.Side.B)));

            cassettes.put(cassette);
        }
        
        JSONObject directory = new JSONObject();
        directory.put("name", "default");
        directory.put("cassettes", cassettes);
        
        JSONArray library = new JSONArray();
        library.put(directory);
        return library;
    }

    static private void fromJSON(CassettePlayerDataModel playerDataModel, CassetteLibraryDataModel libraryDataModel, JSONTokener jsonTokener)
    {
        JSONArray library;
        
        try
        {
            library = new JSONArray(jsonTokener);
        }
        catch(JSONException e)
        {
            // Contributed by ro0tf1sh: do not silently treat an unreadable library file as empty
            incomplete = true;

            JOptionPane.showMessageDialog(null,
                    iamd.cassetteplayer.Texts.t("The cassette library could not be read.") + "\n"
                    + iamd.cassetteplayer.Texts.t("Before this player stores anything, the file is kept as a copy next to it.") + "\n" + file + "\n" + e.getMessage(),
                    "Cassette Retro Player", JOptionPane.WARNING_MESSAGE);

            return;
        }
        
        JSONObject directory = library.optJSONObject(0);
        
        if (directory == null)
            return;
        
        for (Object cassetteObject : directory.getJSONArray("cassettes"))
        {
            try
            {
                JSONObject cassette = (JSONObject) cassetteObject;
                
                JSONObject sideA = cassette.getJSONObject("sideA");
                JSONObject sideB = cassette.getJSONObject("sideB");
                
                ArrayList<MP3CachedData> audioFilesA = new ArrayList<>();
                for (Object trackObject : sideA.getJSONArray("tracks"))
                    audioFilesA.add(toCachedData(playerDataModel, trackObject));
                
                ArrayList<MP3CachedData> audioFilesB = new ArrayList<>();
                for (Object trackObject : sideB.getJSONArray("tracks"))
                    audioFilesB.add(toCachedData(playerDataModel, trackObject));

                iamd.cassetteplayer.Cassette inputCassette = new Cassette(playerDataModel, audioFilesA, audioFilesB);

                JSONObject design = cassette.getJSONObject("design");
                inputCassette.getDesignDataModel().setDesign(CassetteDesign.valueOf(design.getString("type")));
                inputCassette.getDesignDataModel().setHeaderFontFamily(design.getString("headerFontFamily"));
                inputCassette.getDesignDataModel().setBodyTextFontFamily(design.getString("bodyTextFontFamily"));
                inputCassette.getDesignDataModel().setCaseColor(stringToColor(design.getString("caseColor")));
                
                Color labelColors[] = new Color[design.getJSONArray("labelColor").length()];
                int i = 0;
                for (Object object : design.getJSONArray("labelColor"))
                    labelColors[i ++] = stringToColor((String) object);
                inputCassette.getDesignDataModel().setLabelColor(labelColors);
                inputCassette.getDesignDataModel().setSpoolColor(stringToColor(design.getString("spoolColor")));
                inputCassette.getDesignDataModel().setTextColor(stringToColor(design.getString("textColor")));

                JSONObject status = cassette.getJSONObject("status");
                
                inputCassette.setCurrentSide(Side.valueOf(status.getString("side")));
                inputCassette.setProgress(status.getDouble("progress"));
                
                inputCassette.getCassetteSide(Side.A).setHeaderLine(sideA.getString("headerLine"));
                inputCassette.getCassetteSide(Side.B).setHeaderLine(sideB.getString("headerLine"));
                inputCassette.getCassetteSide(Side.A).setBodyText(sideA.getString("bodyText"));
                inputCassette.getCassetteSide(Side.B).setBodyText(sideB.getString("bodyText"));
                
                libraryDataModel.addCassette(inputCassette);
            }
            catch (IOException | JavaLayerException | CannotReadException
                    | TagException | ReadOnlyFileException
                    | InvalidAudioFrameException | JSONException | InterruptedException e)
            {
                incomplete = true;

                ErrorMessage.showErrorMessage(e);
            }
        }
    }

    private static String colorToString(Color labelColor)
    {
        return String.format("#%02X%02X%02X", labelColor.getRed(), labelColor.getGreen(), labelColor.getBlue());
    }

    private static Color stringToColor(String colorString)
    {
        int r = Integer.parseInt(colorString.substring(1, 3), 16);
        int g = Integer.parseInt(colorString.substring(3, 5), 16);
        int b = Integer.parseInt(colorString.substring(5), 16);
        
        return new Color(r, g, b);
    }
}
