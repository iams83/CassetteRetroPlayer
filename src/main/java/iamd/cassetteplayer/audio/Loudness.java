package iamd.cassetteplayer.audio;

import java.io.BufferedReader;
import java.io.BufferedWriter;
import java.io.File;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collection;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.LinkedBlockingDeque;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The same loudness from track to track.
 *
 * Every music file is measured once (EBU R 128, the way radio and the streaming services do it) by ffmpeg in
 * the background, at the lowest priority. The result is kept in a small file next to the library, together
 * with size and date of the music file: a changed file is measured again. The music files are only read.
 *
 * On playing, a track is turned up or down to {@link #TARGET_LUFS}. It is never turned up further than its
 * loudest peak allows, so nothing clips, and never more than {@link #MAX_BOOST_DB}. A track that is not
 * measured yet plays unchanged and gets its level from the next start on.
 */
final public class Loudness
{
    static final public double TARGET_LUFS = -14, MAX_BOOST_DB = 9, MAX_CUT_DB = 14, PEAK_CEILING_DB = -1;
    /** Below this the file is silence or noise floor: nothing to level. */
    static final private double SILENCE_LUFS = -50;
    static final private int WORKERS = 2;

    static private class Entry
    {
        final long size, modified;
        final double lufs, peak;

        Entry(long size, long modified, double lufs, double peak)
        {
            this.size = size;
            this.modified = modified;
            this.lufs = lufs;
            this.peak = peak;
        }
    }

    static final private Map<String, Entry> known = new ConcurrentHashMap<String, Entry>();
    static final private LinkedBlockingDeque<File> queue = new LinkedBlockingDeque<File>();
    static final private Set<String> waiting = ConcurrentHashMap.newKeySet();
    static final private AtomicInteger busy = new AtomicInteger();
    static final private Object storeLock = new Object();

    static final private Set<Process> running = ConcurrentHashMap.newKeySet();

    static private volatile boolean enabled = true;
    static private boolean loaded = false, started = false;
    static private int unsaved = 0;

    private Loudness() { }

    static private File getStore()
    {
        return new File(System.getProperty("user.home"), ".cassettelibrary.loudness.tsv");
    }

    static private volatile int generation = 0;

    static public void setEnabled(boolean enabled)
    {
        if (Loudness.enabled != enabled)
        {
            Loudness.enabled = enabled;
            generation ++;
        }
    }

    /**
     * Changes whenever levelling is switched on or off. A player that is in the middle of a track compares it
     * and asks for its factor again, so the key of the deck works at once and not only from the next track on.
     * A measurement that ends meanwhile does not count: the loudness must not jump in the middle of a song.
     */
    static public int getGeneration()              { return generation; }
    static public boolean isEnabled()              { return enabled; }

    static private void load()
    {
        synchronized (storeLock)
        {
            if (loaded)
                return;

            loaded = true;

            File store = getStore();

            if (!store.isFile())
                return;

            try (BufferedReader reader = Files.newBufferedReader(store.toPath(), StandardCharsets.UTF_8))
            {
                for (String line = reader.readLine(); line != null; line = reader.readLine())
                {
                    String[] parts = line.split("\t");

                    if (parts.length != 5)
                        continue;

                    try
                    {
                        known.put(parts[4], new Entry(Long.parseLong(parts[0]), Long.parseLong(parts[1]),
                                Double.parseDouble(parts[2]), Double.parseDouble(parts[3])));
                    }
                    catch (NumberFormatException e)
                    {
                        // A damaged line: that file is simply measured again
                    }
                }
            }
            catch (IOException e)
            {
                // No list: everything is measured again
            }
        }
    }

    /** Written to a file beside and moved over the old one, so a crash never leaves half a list. */
    static private void save()
    {
        synchronized (storeLock)
        {
            unsaved = 0;

            File store = getStore(), part = new File(store.getPath() + ".part");

            try
            {
                try (BufferedWriter writer = Files.newBufferedWriter(part.toPath(), StandardCharsets.UTF_8))
                {
                    for (Map.Entry<String, Entry> entry : new TreeMap<String, Entry>(known).entrySet())
                    {
                        Entry e = entry.getValue();

                        if (entry.getKey().indexOf('\n') >= 0 || entry.getKey().indexOf('\t') >= 0)
                            continue;

                        writer.write(String.format(Locale.ROOT, "%d\t%d\t%.2f\t%.2f\t%s\n", e.size, e.modified, e.lufs, e.peak, entry.getKey()));
                    }
                }

                try
                {
                    Files.move(part.toPath(), store.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
                }
                catch (AtomicMoveNotSupportedException e)
                {
                    Files.move(part.toPath(), store.toPath(), StandardCopyOption.REPLACE_EXISTING);
                }
            }
            catch (IOException e)
            {
                part.delete();
            }
        }
    }

    static private Entry lookup(File file)
    {
        load();

        Entry entry = known.get(file.getAbsolutePath());

        return entry != null && entry.size == file.length() && entry.modified == file.lastModified() ? entry : null;
    }

    /** Whether this file has been measured. */
    static public boolean isKnown(File file)
    {
        return file != null && lookup(file) != null;
    }

    /** The measured loudness in LUFS, or NaN while it is not known. */
    static public double getLufs(File file)
    {
        Entry entry = file != null ? lookup(file) : null;

        return entry != null ? entry.lufs : Double.NaN;
    }

    /** By how many dB this file is turned up (+) or down (-) when levelling is on. 0 while it is not measured. */
    static public double getGainDb(File file)
    {
        Entry entry = file != null ? lookup(file) : null;

        if (entry == null || entry.lufs < SILENCE_LUFS)
            return 0;

        double gain = TARGET_LUFS - entry.lufs;

        if (gain > 0)
            gain = Math.max(0, Math.min(gain, Math.min(MAX_BOOST_DB, PEAK_CEILING_DB - entry.peak)));

        return Math.max(-MAX_CUT_DB, gain);
    }

    /**
     * The factor for the samples of this file, 1 if levelling is off or the file is not measured yet. A file
     * that is not measured is put at the head of the queue.
     */
    static public float getFactor(File file)
    {
        if (!enabled || file == null)
            return 1f;

        if (lookup(file) == null)
        {
            request(java.util.Collections.singletonList(file), true);
            return 1f;
        }

        return (float) Math.pow(10, getGainDb(file) / 20);
    }

    /** Scales 16 bit little endian samples in place. */
    static public void apply(byte[] pcm, int length, float factor)
    {
        for (int i = 0; i + 1 < length; i += 2)
        {
            int sample = Math.round(((pcm[i] & 0xff) | (pcm[i + 1] << 8)) * factor);

            sample = Math.max(-32768, Math.min(32767, sample));
            pcm[i] = (byte) sample;
            pcm[i + 1] = (byte) (sample >> 8);
        }
    }

    static public void apply(short[] pcm, int length, float factor)
    {
        for (int i = 0; i < length; i ++)
            pcm[i] = (short) Math.max(-32768, Math.min(32767, Math.round(pcm[i] * factor)));
    }

    /** Has these files measured in the background, the first of them next if front is set. */
    static public void request(Collection<File> files, boolean front)
    {
        if (!enabled || !Ffmpeg.isAvailable())
            return;

        List<File> wanted = new ArrayList<File>();

        for (File file : files)
        {
            if (file != null && file.isFile() && lookup(file) == null && (waiting.add(file.getAbsolutePath()) || front))
                wanted.add(file);
        }

        if (front)
        {
            for (int i = wanted.size() - 1; i >= 0; i --)
            {
                queue.remove(wanted.get(i));
                queue.addFirst(wanted.get(i));
            }
        }
        else
        {
            queue.addAll(wanted);
        }

        synchronized (storeLock)
        {
            if (started || wanted.isEmpty())
                return;

            started = true;
        }

        // When the player closes: what is measured so far is kept, a measurement under way is not left behind
        Runtime.getRuntime().addShutdownHook(new Thread("cassette-loudness-end")
        {
            @Override
            public void run()
            {
                for (Process process : running)
                    process.destroyForcibly();

                boolean write;

                synchronized (storeLock)
                {
                    write = unsaved > 0;
                }

                if (write)
                    save();
            }
        });

        for (int i = 0; i < WORKERS; i ++)
        {
            Thread worker = new Thread("cassette-loudness-" + i)
            {
                @Override
                public void run()
                {
                    work();
                }
            };

            worker.setDaemon(true);
            worker.setPriority(Thread.MIN_PRIORITY);
            worker.start();
        }
    }

    static private void work()
    {
        while (true)
        {
            File file;

            try
            {
                file = queue.take();
            }
            catch (InterruptedException e)
            {
                return;
            }

            busy.incrementAndGet();

            try
            {
                if (lookup(file) == null)
                {
                    long size = file.length(), modified = file.lastModified();
                    double[] measured = measure(file);

                    known.put(file.getAbsolutePath(), new Entry(size, modified, measured[0], measured[1]));

                    synchronized (storeLock)
                    {
                        unsaved ++;
                    }
                }
            }
            catch (IOException | RuntimeException e)
            {
                // Not measurable (damaged, gone in the meantime): the track keeps playing unchanged
            }
            finally
            {
                waiting.remove(file.getAbsolutePath());

                boolean last = busy.decrementAndGet() == 0 && queue.isEmpty();
                boolean write;

                synchronized (storeLock)
                {
                    write = unsaved > 0 && (last || unsaved >= 25);
                }

                if (write)
                    save();
            }
        }
    }

    /** How many files still wait to be measured or are being measured. */
    static public int getPending()
    {
        return queue.size() + busy.get();
    }

    /** For tests: waits until nothing is left to measure. False if that took longer than the time given. */
    static public boolean waitUntilIdle(long milliseconds) throws InterruptedException
    {
        long end = System.currentTimeMillis() + milliseconds;

        while (getPending() > 0 || !waiting.isEmpty())
        {
            if (System.currentTimeMillis() > end)
                return false;

            Thread.sleep(20);
        }

        return true;
    }

    static final private Pattern INTEGRATED = Pattern.compile("^\\s*I:\\s+(-?[0-9.]+|-?inf|nan)\\s+LUFS"), PEAK = Pattern.compile("^\\s*Peak:\\s+(-?[0-9.]+|-?inf|nan)\\s+dBFS");

    static private double number(String text)
    {
        return text.contains("inf") || text.contains("nan") ? -120 : Double.parseDouble(text);
    }

    /** Measures one file: integrated loudness in LUFS and true peak in dBFS. Takes about a second per track. */
    static public double[] measure(File file) throws IOException
    {
        List<String> command = new ArrayList<String>();
        File nice = new File("/usr/bin/nice");

        if (nice.canExecute())
        {
            command.add(nice.getPath());
            command.add("-n");
            command.add("19");
        }

        command.addAll(java.util.Arrays.asList(Ffmpeg.getFfmpeg(), "-nostdin", "-hide_banner", "-v", "info", "-nostats",
                "-i", file.getPath(), "-map", "0:a:0", "-vn", "-sn", "-dn",
                "-af", "ebur128=peak=true:framelog=verbose", "-f", "null", "-"));

        Process process = new ProcessBuilder(command).redirectErrorStream(true).start();

        running.add(process);

        double lufs = Double.NaN, peak = Double.NaN;

        try (BufferedReader reader = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8)))
        {
            // The summary comes last; the same words appear nowhere before it
            for (String line = reader.readLine(); line != null; line = reader.readLine())
            {
                Matcher matcher = INTEGRATED.matcher(line);

                if (matcher.find())
                    lufs = number(matcher.group(1));

                matcher = PEAK.matcher(line);

                if (matcher.find())
                    peak = number(matcher.group(1));
            }

            process.waitFor();
        }
        catch (InterruptedException e)
        {
            Thread.currentThread().interrupt();
            throw new IOException("interrupted", e);
        }
        finally
        {
            process.destroyForcibly();
            running.remove(process);
        }

        if (Double.isNaN(lufs) || Double.isNaN(peak))
            throw new IOException("ffmpeg gave no loudness for " + file);

        return new double[] { lufs, peak };
    }
}
