package iamd.cassetteplayer;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.function.Consumer;

import javax.swing.SwingUtilities;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The media keys of the keyboard and the media applet of the desktop.
 *
 * On Linux desktops a player shows itself on the session bus under the name org.mpris.MediaPlayer2.*
 * (MPRIS); keyboard, applet, headset button and phone remote then all find it. Java has no access to that
 * bus by itself, so a small Python script (mpris.py, in resources next to this class) does the talking: the
 * player writes its state to the script and reads the wishes of the desktop from it.
 *
 * Everything here is optional. On Windows or without python3 / GLib / session bus the player works as
 * before, only the media keys bridge stays inactive.
 *
 *   -Dcassette.mediakeys=off   do not start the bridge at all
 */
final public class MediaKeys
{
    static public class State
    {
        /** Playing, Paused or Stopped, as MPRIS spells them. */
        public String status = "Stopped";
        public boolean loaded = false;
        public String title = "", artist = "", album = "";
        /** Of the track, in seconds. */
        public double length = 0, position = 0;
        /** A number that changes with the track. */
        public int track = 0;
        /** None, Track or Playlist. */
        public String loop = "None";

        /** What a change of has to be told at once. The position alone is only told now and then. */
        String key()
        {
            return this.status + "\n" + this.loaded + "\n" + this.title + "\n" + this.artist + "\n" + this.album + "\n" + this.track + "\n" + this.loop + "\n" + Math.round(this.length);
        }

        String toJson()
        {
            return new org.json.JSONObject().put("status", this.status).put("loaded", this.loaded).put("title", this.title)
                    .put("artist", this.artist).put("album", this.album).put("length", Math.round(this.length * 1e6))
                    .put("position", Math.round(this.position * 1e6)).put("track", this.track).put("loop", this.loop).toString();
        }
    }

    final private LinkedBlockingQueue<String> lines = new LinkedBlockingQueue<String>(8);
    private volatile Process process = null;
    private volatile boolean ready = false;
    private String lastKey = null;
    private double lastPosition = 0;
    private long lastSent = 0;

    /** Starts the bridge. The wishes of the desktop (play, pause, playpause, stop, next, previous, raise) reach the listener on the event thread. */
    public MediaKeys(final Consumer<String> listener)
    {
        if ("off".equalsIgnoreCase(System.getProperty("cassette.mediakeys", "")) || System.getProperty("os.name", "").startsWith("Windows"))
            return;

        String python = null;

        for (String folder : System.getenv().getOrDefault("PATH", "/usr/bin:/bin").split(File.pathSeparator))
        {
            if (!folder.isEmpty() && new File(folder, "python3").canExecute())
            {
                python = new File(folder, "python3").getPath();
                break;
            }
        }

        if (python == null)
            return;

        final Process bridge;

        try (InputStream script = MediaKeys.class.getResourceAsStream("mpris.py"))
        {
            if (script == null)
                return;

            bridge = new ProcessBuilder(python, "-c", new String(script.readAllBytes(), StandardCharsets.UTF_8))
                    .redirectError(ProcessBuilder.Redirect.DISCARD).start();
        }
        catch (IOException e)
        {
            return;
        }

        this.process = bridge;

        Thread reader = new Thread("cassette-mediakeys-in")
        {
            @Override
            public void run()
            {
                try (BufferedReader in = new BufferedReader(new InputStreamReader(bridge.getInputStream(), StandardCharsets.UTF_8)))
                {
                    for (String line = in.readLine(); line != null; line = in.readLine())
                    {
                        final String word = line.trim();

                        if (word.equals("ready"))
                            ready = true;
                        else if (word.equals("unavailable"))
                            break;
                        else if (!word.isEmpty())
                            SwingUtilities.invokeLater(() -> listener.accept(word));
                    }
                }
                catch (IOException e)
                {
                    // The bridge is gone
                }

                ready = false;
                process = null;
                bridge.destroy();
                lines.offer("");
            }
        };

        Thread writer = new Thread("cassette-mediakeys-out")
        {
            @Override
            public void run()
            {
                try (BufferedWriter out = new BufferedWriter(new OutputStreamWriter(bridge.getOutputStream(), StandardCharsets.UTF_8)))
                {
                    while (process != null)
                    {
                        String line = lines.take();

                        if (line.isEmpty())
                            continue;

                        out.write(line);
                        out.write('\n');
                        out.flush();
                    }
                }
                catch (IOException | InterruptedException e)
                {
                    // The bridge is gone
                }
            }
        };

        reader.setDaemon(true);
        writer.setDaemon(true);
        reader.start();
        writer.start();

        Runtime.getRuntime().addShutdownHook(new Thread(() -> bridge.destroy()));
    }

    /** Whether the desktop can see the player. */
    public boolean isActive()
    {
        return this.ready && this.process != null;
    }

    /** For tests: waits until the player is on the bus, or the time is over. */
    public boolean waitUntilActive(long milliseconds) throws InterruptedException
    {
        long end = System.currentTimeMillis() + milliseconds;

        while (!isActive() && this.process != null && System.currentTimeMillis() < end)
            Thread.sleep(20);

        return isActive();
    }

    /**
     * Tells the desktop the state of the player. Called often, it only passes on what changed: status and
     * track at once, the position when it jumped (winding, another place) and otherwise every few seconds.
     */
    public void update(State state)
    {
        if (this.process == null)
            return;

        long now = System.currentTimeMillis();
        String key = state.key();
        double expected = this.lastPosition + ("Playing".equals(state.status) ? (now - this.lastSent) / 1000. : 0);
        boolean jumped = Math.abs(state.position - expected) > 1.5;

        if (key.equals(this.lastKey) && !jumped && now - this.lastSent < 5000)
            return;

        this.lastKey = key;
        this.lastPosition = state.position;
        this.lastSent = now;

        // A full queue means the bridge does not read: drop the oldest, the newest state is what counts
        while (!this.lines.offer(state.toJson()))
            this.lines.poll();
    }

    public void close()
    {
        Process bridge = this.process;

        this.process = null;

        if (bridge != null)
            bridge.destroy();

        this.lines.offer("");
    }
}
