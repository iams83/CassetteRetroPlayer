package iamd.cassetteplayer.audio;

import java.io.BufferedReader;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Which files are music, which are playlists and which decoder plays what.
 */
final public class AudioFormats
{
    private AudioFormats() { }

    /** Decoded by the built-in MP3 decoder, no external program needed. */
    static final private Set<String> BUILT_IN = new HashSet<>(Arrays.asList("mp3"));

    /** Decoded by ffmpeg. */
    static final private Set<String> FFMPEG = new HashSet<>(Arrays.asList(
            "opus", "ogg", "oga", "flac", "m4a", "aac", "mp4", "wav", "aif", "aiff", "wma", "ape", "wv", "mka", "webm", "mpc"));

    static final private Set<String> PLAYLISTS = new HashSet<>(Arrays.asList("m3u", "m3u8"));

    static public String getExtension(File file)
    {
        String name = file.getName();
        int index = name.lastIndexOf('.');

        return index == -1 ? "" : name.substring(index + 1).toLowerCase(Locale.ROOT);
    }

    static public boolean isBuiltIn(File file)
    {
        return BUILT_IN.contains(getExtension(file));
    }

    static public boolean isAudio(File file)
    {
        String extension = getExtension(file);

        return BUILT_IN.contains(extension) || FFMPEG.contains(extension);
    }

    static public boolean isPlaylist(File file)
    {
        return PLAYLISTS.contains(getExtension(file));
    }

    /**
     * Reads the music files of an M3U playlist in their order. Relative paths are resolved against the
     * folder of the playlist. Entries that are no local music file (web addresses, missing files) are
     * returned in <code>skipped</code> so the caller can tell the user instead of dropping them silently.
     */
    static public List<File> readPlaylist(File playlist, List<String> skipped) throws IOException
    {
        ArrayList<File> files = new ArrayList<>();

        try (BufferedReader reader = Files.newBufferedReader(playlist.toPath(), StandardCharsets.UTF_8))
        {
            String line;
            boolean first = true;

            while ((line = reader.readLine()) != null)
            {
                if (first && line.startsWith("\uFEFF"))
                    line = line.substring(1);

                first = false;
                line = line.trim();

                if (line.isEmpty() || line.startsWith("#"))
                    continue;

                boolean isFileAddress = line.regionMatches(true, 0, "file:", 0, 5);

                if (line.matches("^[a-zA-Z][a-zA-Z0-9+.-]*://.*") && !isFileAddress)
                {
                    skipped.add(line);
                    continue;
                }

                File file;

                if (isFileAddress)
                {
                    try
                    {
                        file = new File(new java.net.URI(line));
                    }
                    catch (java.net.URISyntaxException | IllegalArgumentException e)
                    {
                        skipped.add(line);
                        continue;
                    }
                }
                else
                {
                    file = new File(line);

                    if (!file.isAbsolute())
                        file = new File(playlist.getAbsoluteFile().getParentFile(), line);
                }

                if (file.isFile() && isAudio(file))
                    files.add(file);
                else
                    skipped.add(line);
            }
        }

        return files;
    }

    /** Music files as they are, playlists replaced by their music files, everything else left out. */
    static public File[] expand(File[] files) throws IOException
    {
        ArrayList<File> result = new ArrayList<>();

        for (File file : files)
        {
            if (isPlaylist(file))
                result.addAll(readPlaylist(file, new ArrayList<String>()));
            else if (file.isFile() && isAudio(file))
                result.add(file);
        }

        return result.toArray(new File[0]);
    }

    /**
     * Two playlists that are the two sides of one cassette: the same name, one ending with "A", the other
     * with "B" ("Mix - Seite A.m3u8" and "Mix - Seite B.m3u8", "Mix A.m3u" and "Mix B.m3u").
     * Returns the playlist of the other side or null.
     */
    static public File getOtherSide(File playlist)
    {
        String name = playlist.getName();
        int dot = name.lastIndexOf('.');

        if (dot < 2)
            return null;

        char side = name.charAt(dot - 1);
        char before = name.charAt(dot - 2);

        if ((side != 'A' && side != 'B') || Character.isLetterOrDigit(before))
            return null;

        File other = new File(playlist.getParentFile(), name.substring(0, dot - 1) + (side == 'A' ? 'B' : 'A') + name.substring(dot));

        return other.isFile() ? other : null;
    }

    /** "Mix - Seite A.m3u8" -> "Mix", "Mix A.m3u" -> "Mix", "Mix.m3u" -> "Mix". */
    static public String getCassetteName(File playlist)
    {
        String name = playlist.getName();
        int dot = name.lastIndexOf('.');

        if (dot != -1)
            name = name.substring(0, dot);

        if (getOtherSide(playlist) != null || name.matches(".*[^\\p{L}\\p{N}][AB]$"))
            name = name.substring(0, name.length() - 1).replaceAll("(?i)[\\s_-]*(seite|side)?[\\s_-]*$", "");

        return name.trim();
    }
}
