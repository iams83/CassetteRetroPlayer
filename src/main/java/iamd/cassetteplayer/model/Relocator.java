package iamd.cassetteplayer.model;

import java.io.File;
import java.io.IOException;
import java.nio.file.FileVisitResult;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.SimpleFileVisitor;
import java.nio.file.attribute.BasicFileAttributes;
import java.util.ArrayList;
import java.util.Collection;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.audio.AudioFormats;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Finds music files again that were moved or converted.
 *
 * A track whose file is gone keeps its place on the tape and is skipped. This class looks for such files
 * below a folder: first by the same file name, then by the same name with another ending (the MP3 that is
 * now an Opus). A name that occurs several times is only taken if exactly one of the candidates lies in a
 * folder named like the old one; otherwise it is left alone and reported, guessing would put the wrong
 * music on the tape. Nothing on disk is changed.
 */
final public class Relocator
{
    private Relocator() { }

    /** The files of all tracks that are not there any more, each once, in the order of the library. */
    static public List<File> getMissing(Cassette[] cassettes)
    {
        LinkedHashSet<File> missing = new LinkedHashSet<File>();

        for (Cassette cassette : cassettes)
        {
            for (Cassette.Side side : Cassette.Side.values())
            {
                for (MP3FilePlayerWrapper track : cassette.getCassetteSide(side).getAudioPlayersWithNoNoise())
                {
                    if (!track.file.isFile())
                        missing.add(track.file);
                }
            }
        }

        return new ArrayList<File>(missing);
    }

    static private String stem(String name)
    {
        int dot = name.lastIndexOf('.');

        return dot > 0 ? name.substring(0, dot) : name;
    }

    static private File choose(File missing, List<File> candidates)
    {
        if (candidates == null || candidates.isEmpty())
            return null;

        if (candidates.size() == 1)
            return candidates.get(0);

        String folder = missing.getParentFile() != null ? missing.getParentFile().getName() : "";
        File chosen = null;

        for (File candidate : candidates)
        {
            if (candidate.getParentFile() != null && candidate.getParentFile().getName().equals(folder))
            {
                if (chosen != null)
                    return null;

                chosen = candidate;
            }
        }

        return chosen;
    }

    /**
     * Looks for the missing files below the folder. Returns old file to new file for every one that was found
     * without doubt. Files whose name fits several candidates equally well are added to ambiguous.
     */
    static public Map<File, File> search(Collection<File> missing, File root, List<File> ambiguous) throws IOException
    {
        final Map<String, List<File>> byName = new HashMap<String, List<File>>(), byStem = new HashMap<String, List<File>>();

        Files.walkFileTree(root.toPath(), new SimpleFileVisitor<Path>()
        {
            @Override
            public FileVisitResult visitFile(Path path, BasicFileAttributes attributes)
            {
                File file = path.toFile();

                if (attributes.isRegularFile() && AudioFormats.isAudio(file))
                {
                    String name = file.getName().toLowerCase(Locale.ROOT);

                    byName.computeIfAbsent(name, key -> new ArrayList<File>()).add(file);
                    byStem.computeIfAbsent(stem(name), key -> new ArrayList<File>()).add(file);
                }

                return FileVisitResult.CONTINUE;
            }

            @Override
            public FileVisitResult visitFileFailed(Path path, IOException e)
            {
                // A folder that may not be read is no reason to give up on the others
                return FileVisitResult.CONTINUE;
            }
        });

        Map<File, File> found = new LinkedHashMap<File, File>();

        for (File file : missing)
        {
            String name = file.getName().toLowerCase(Locale.ROOT);
            List<File> candidates = byName.get(name);

            if (candidates == null)
                candidates = byStem.get(stem(name));

            File chosen = choose(file, candidates);

            if (chosen != null)
                found.put(file, chosen);
            else if (candidates != null && ambiguous != null)
                ambiguous.add(file);
        }

        return found;
    }

    /** Puts the found files in the place of the old ones, in every cassette. Returns how many tracks changed. */
    static public int apply(Cassette[] cassettes, Map<File, File> moved) throws Exception
    {
        int changed = 0;

        for (Cassette cassette : cassettes)
            changed += cassette.relocate(moved);

        return changed;
    }
}
