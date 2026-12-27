package iamd.cassetteplayer.audio;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;
import java.util.concurrent.TimeUnit;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Finds and starts ffmpeg and ffprobe.
 */
final public class Ffmpeg
{
    private Ffmpeg() { }

    static private String ffmpeg, ffprobe;
    static private boolean searched = false;

    static private String find(String name)
    {
        // -Dcassette.ffmpeg=/path/to/ffmpeg and -Dcassette.ffprobe=... take precedence over the search path
        String configured = System.getProperty("cassette." + name);

        if (configured != null)
            return new File(configured).canExecute() ? configured : null;

        String path = System.getenv("PATH");

        if (path == null)
            return null;

        for (String folder : path.split(File.pathSeparator))
        {
            for (String suffix : new String[] { "", ".exe" })
            {
                File candidate = new File(folder, name + suffix);

                if (candidate.isFile() && candidate.canExecute())
                    return candidate.getPath();
            }
        }

        return null;
    }

    static private synchronized void search()
    {
        if (!searched)
        {
            ffmpeg = find("ffmpeg");
            ffprobe = find("ffprobe");
            searched = true;
        }
    }

    static public boolean isAvailable()
    {
        search();

        return ffmpeg != null && ffprobe != null;
    }

    static public String getFfmpeg() throws IOException
    {
        search();

        if (ffmpeg == null)
            throw new IOException("ffmpeg was not found. It is needed to play anything but MP3. Install ffmpeg or start with -Dcassette.ffmpeg=<path>.");

        return ffmpeg;
    }

    static public String getFfprobe() throws IOException
    {
        search();

        if (ffprobe == null)
            throw new IOException("ffprobe was not found. It is needed to read anything but MP3. Install ffmpeg or start with -Dcassette.ffprobe=<path>.");

        return ffprobe;
    }

    /** Runs a short command and returns what it printed. Fails if it does not end in time or reports an error. */
    static public String run(List<String> command, int timeoutSeconds) throws IOException
    {
        Process process = new ProcessBuilder(command)
                .redirectInput(ProcessBuilder.Redirect.from(new File(System.getProperty("os.name").startsWith("Windows") ? "NUL" : "/dev/null")))
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start();

        try (InputStream is = process.getInputStream())
        {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            is.transferTo(output);

            if (!process.waitFor(timeoutSeconds, TimeUnit.SECONDS))
                throw new IOException("No answer within " + timeoutSeconds + " s: " + command.get(0));

            if (process.exitValue() != 0)
                throw new IOException(new File(command.get(0)).getName() + " failed (" + process.exitValue() + ") for " + command.get(command.size() - 1));

            return new String(output.toByteArray(), StandardCharsets.UTF_8);
        }
        catch (InterruptedException e)
        {
            Thread.currentThread().interrupt();
            throw new IOException(e);
        }
        finally
        {
            process.destroyForcibly();
        }
    }
}
