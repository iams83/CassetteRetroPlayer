package iamd.cassetteplayer.audio;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import iamd.cassetteplayer.model.DeckSettings.TapeType;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Remote control for a "tape machine", a separate program or set of scripts of your own that
 * sends the sound of this player (and of other programs) through a tape simulation, for example a
 * PipeWire filter chain with a tape plugin. The player works without it; the key then stays dark.
 * It only calls two commands in the folder of the tape machine, <code>band-an</code> (on) and
 * <code>band-aus</code> (off), and changes a few values in the settings file <code>einstellung.conf</code>
 * next to them; it never touches the sound system itself.
 */
public class TapeMachine
{
    public enum State
    {
        /** The tape machine is not installed (or was not found). */
        MISSING,
        OFF,
        ON,
        /** A command is running. */
        BUSY
    }

    /** What the tape type switch changes in the settings file. Everything else stays as the user set it. */
    static final private String[] MANAGED = { "Tape Type", "Saturation", "Lowpass Frequency", "Noise Amount", "Noise Enabled" };

    static final private Pattern LINE = Pattern.compile("^(\\s*)([^#=]+?)(\\s*=\\s*)([^#\\s][^#]*?)?(\\s*(#.*)?)$");

    static final private int COMMAND_SECONDS = 90;

    final private File commandOn, commandOff, settingsFile, backupFile, stateFile;

    final private ExecutorService worker = Executors.newSingleThreadExecutor(runnable ->
    {
        Thread thread = new Thread(runnable, "tape machine");
        thread.setDaemon(true);
        return thread;
    });

    /** Commands that wait or run. Counted up by the window and down by the worker. */
    final private java.util.concurrent.atomic.AtomicInteger pending = new java.util.concurrent.atomic.AtomicInteger();
    private volatile String lastError = null;

    private TapeMachine(File folder, File stateFile)
    {
        this.commandOn = folder == null ? null : new File(folder, "band-an");
        this.commandOff = folder == null ? null : new File(folder, "band-aus");
        this.settingsFile = folder == null ? null : new File(folder, "einstellung.conf");
        this.backupFile = folder == null ? null : new File(folder, "einstellung.conf.vor-player");
        this.stateFile = stateFile;
    }

    /**
     * Looks for the tape machine: <code>-Dcassette.tapemachine=&lt;folder&gt;</code>, then <code>band-an</code>
     * in the search path. Always returns an object, it may be MISSING.
     */
    static public TapeMachine locate()
    {
        ArrayList<File> candidates = new ArrayList<File>();
        String configured = System.getProperty("cassette.tapemachine");

        if (configured != null)
        {
            candidates.add(new File(configured));
        }
        else
        {
            String path = System.getenv("PATH");

            if (path != null)
            {
                for (String entry : path.split(File.pathSeparator))
                {
                    File command = new File(entry, "band-an");

                    if (command.isFile())
                    {
                        try
                        {
                            // Usually a link into the folder of the tape machine
                            candidates.add(command.toPath().toRealPath().getParent().toFile());
                        }
                        catch (IOException e)
                        {
                            // Broken link: try the next one
                        }
                    }
                }
            }
        }

        File stateFile = null;
        String state = System.getProperty("cassette.tapemachine.state");
        String runtime = System.getenv("XDG_RUNTIME_DIR");

        if (state != null)
            stateFile = new File(state);
        else if (runtime != null)
            stateFile = new File(runtime, "bandmaschine" + File.separator + "vorher.json");

        for (File folder : candidates)
        {
            if (new File(folder, "band-an").canExecute() && new File(folder, "band-aus").canExecute())
                return new TapeMachine(folder, stateFile);
        }

        return new TapeMachine(null, stateFile);
    }

    public State getState()
    {
        if (this.commandOn == null)
            return State.MISSING;

        if (this.pending.get() > 0)
            return State.BUSY;

        return this.isOn() ? State.ON : State.OFF;
    }

    /** The tape machine notes the state before it was switched on in a file and removes it when it is off again. */
    private boolean isOn()
    {
        return this.stateFile != null && this.stateFile.exists();
    }

    /** True if the sound can be chosen here: the settings file is there. */
    public boolean hasSettings()
    {
        return this.settingsFile != null && this.settingsFile.isFile();
    }

    /** What went wrong with the last command, null if it worked. */
    public String getLastError()
    {
        return this.lastError;
    }

    public File getFolder()
    {
        return this.commandOn == null ? null : this.commandOn.getParentFile();
    }

    private void submit(final Job job, final Runnable whenDone)
    {
        if (this.commandOn == null)
            return;

        this.pending.incrementAndGet();

        this.worker.execute(new Runnable()
        {
            @Override
            public void run()
            {
                try
                {
                    lastError = null;
                    job.run();
                }
                catch (IOException | RuntimeException e)
                {
                    lastError = e.getMessage() != null ? e.getMessage() : e.toString();
                }
                catch (InterruptedException e)
                {
                    Thread.currentThread().interrupt();
                }
                finally
                {
                    pending.decrementAndGet();

                    if (whenDone != null)
                        whenDone.run();
                }
            }
        });
    }

    private interface Job
    {
        public void run() throws IOException, InterruptedException;
    }

    /** Switches the tape machine on or off in the background. <code>whenDone</code> runs on the worker thread. */
    public void switchTo(final boolean on, Runnable whenDone)
    {
        this.submit(new Job()
        {
            @Override
            public void run() throws IOException, InterruptedException
            {
                if (on == isOn())
                    return;

                int exit = execute(on ? commandOn : commandOff);

                if (on != isOn())
                    throw new IOException((on ? "band-an" : "band-aus") + " did not switch the tape machine " + (on ? "on" : "off") + " (exit code " + exit + ").");

                if (exit != 0)
                    throw new IOException((on ? "band-an" : "band-aus") + " reported a problem (exit code " + exit + "). Run it in a terminal to see what.");
            }
        }, whenDone);
    }

    /**
     * Writes the sound of a tape type into the settings file of the tape machine. A running tape machine reads
     * the file only when it starts, so it is switched off and on again, which leaves a short gap in the sound.
     *
     * @param before the tape type that was set until now
     */
    public void applySound(final TapeType before, final TapeType type, final boolean dolby, Runnable whenDone)
    {
        this.submit(new Job()
        {
            @Override
            public void run() throws IOException, InterruptedException
            {
                if (!hasSettings())
                    throw new IOException("The settings file of the tape machine was not found: " + settingsFile);

                boolean wasOn = isOn();

                // band-aus writes what was changed in the window of the plugin back into the file. Only then it is complete.
                if (wasOn)
                {
                    execute(commandOff);

                    if (isOn())
                        throw new IOException("band-aus did not switch the tape machine off, the sound was left as it is.");
                }

                Map<String, String> values = new LinkedHashMap<String, String>();

                if (type == TapeType.CONF)
                {
                    // Back to the user's own sound
                    if (backupFile.isFile())
                    {
                        Map<String, String> own = read(backupFile);

                        for (String key : MANAGED)
                        {
                            if (own.containsKey(key))
                                values.put(key, own.get(key));
                        }
                    }
                }
                else
                {
                    // Leaving the user's own sound: remember it
                    if (before == TapeType.CONF || !backupFile.isFile())
                        Files.copy(settingsFile.toPath(), backupFile.toPath(), StandardCopyOption.REPLACE_EXISTING);

                    values.putAll(getPreset(type));
                    // Dolby takes the hiss away. Without it the tape is allowed to hiss.
                    values.put("Noise Enabled", dolby ? "0" : "1");
                }

                if (!values.isEmpty())
                    write(settingsFile, values);

                if (wasOn)
                {
                    int exit = execute(commandOn);

                    if (!isOn())
                        throw new IOException("band-an did not switch the tape machine on again (exit code " + exit + ").");
                }
            }
        }, whenDone);
    }

    /**
     * The sound of the three tape types, as values of the TapeMachine plugin. An interpretation, not a
     * measurement: normal tape is warm, saturates early and loses the top octave, metal stays clear.
     */
    static public Map<String, String> getPreset(TapeType type)
    {
        Map<String, String> values = new LinkedHashMap<String, String>();

        switch (type)
        {
            case I:
                values.put("Tape Type", "0");
                values.put("Saturation", "35");
                values.put("Lowpass Frequency", "14000");
                values.put("Noise Amount", "8");
                break;
            case II:
                values.put("Tape Type", "1");
                values.put("Saturation", "22");
                values.put("Lowpass Frequency", "16000");
                values.put("Noise Amount", "5");
                break;
            case IV:
                values.put("Tape Type", "2");
                values.put("Saturation", "12");
                values.put("Lowpass Frequency", "19000");
                values.put("Noise Amount", "3");
                break;
            default:
                break;
        }

        return values;
    }

    static public Map<String, String> read(File file) throws IOException
    {
        Map<String, String> values = new LinkedHashMap<String, String>();

        for (String line : Files.readAllLines(file.toPath(), StandardCharsets.UTF_8))
        {
            Matcher matcher = LINE.matcher(line);

            if (matcher.matches() && matcher.group(4) != null)
                values.put(matcher.group(2), matcher.group(4).trim());
        }

        return values;
    }

    /** Replaces only the values, names, spacing and comments stay. Written in one piece. */
    static private void write(File file, Map<String, String> values) throws IOException
    {
        String text = new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8);
        String[] lines = text.split("\n", -1);
        List<String> missing = new ArrayList<String>(values.keySet());

        for (int i = 0; i < lines.length; i ++)
        {
            Matcher matcher = LINE.matcher(lines[i]);

            if (matcher.matches() && matcher.group(4) != null && values.containsKey(matcher.group(2)))
            {
                String value = values.get(matcher.group(2));
                String rest = matcher.group(5);
                int comment = rest.indexOf('#');

                if (comment != -1)
                {
                    // The comment stays in its column
                    int width = Math.max(1, matcher.group(4).length() + comment - value.length());

                    rest = " ".repeat(width) + rest.substring(comment);
                }

                lines[i] = matcher.group(1) + matcher.group(2) + matcher.group(3) + value + rest;
                missing.remove(matcher.group(2));
            }
        }

        if (!missing.isEmpty())
            throw new IOException("Not in the settings file of the tape machine: " + missing);

        Path temporary = Files.createTempFile(file.toPath().toAbsolutePath().getParent(), "einstellung", ".tmp");

        try
        {
            Files.write(temporary, String.join("\n", lines).getBytes(StandardCharsets.UTF_8));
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
    }

    private int execute(File command) throws IOException, InterruptedException
    {
        File nullDevice = new File(System.getProperty("os.name", "").startsWith("Windows") ? "NUL" : "/dev/null");
        Process process = new ProcessBuilder(command.getPath())
                .redirectInput(ProcessBuilder.Redirect.from(nullDevice))
                .redirectOutput(ProcessBuilder.Redirect.DISCARD)
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start();

        if (!process.waitFor(COMMAND_SECONDS, TimeUnit.SECONDS))
        {
            process.destroyForcibly();
            throw new IOException(command.getName() + " did not finish within " + COMMAND_SECONDS + " s.");
        }

        return process.exitValue();
    }
}
