/*
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 * Licensed under the Apache License, Version 2.0.
 */
package iamd.cassetteplayer.audio;

import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioSystem;
import javax.sound.sampled.Clip;
import javax.sound.sampled.FloatControl;

/**
 * A short noise of the deck, kept as samples in memory. Its line to the sound card is opened when the noise is
 * first asked for and closed again a few seconds after it has faded.
 *
 * All work with the line is done by one background thread, so opening a line never holds up the window. The
 * methods can be called from any thread and return at once.
 */
final public class NoiseClip
{
    /** A line that was not used for this long is closed. */
    static final private long IDLE_MILLIS = 4000;

    static final private ScheduledExecutorService WORKER = Executors.newSingleThreadScheduledExecutor(runnable ->
    {
        Thread thread = new Thread(runnable, "deck noises");

        thread.setDaemon(true);

        return thread;
    });

    final private String name;
    final private AudioFormat format;
    final private byte[] pcm;

    // only the worker thread reads and writes these
    private Clip clip = null;
    private boolean looping = false, reported = false;
    private long lastUse = 0;

    /** The samples are used as they are, the caller must not change them afterwards. */
    public NoiseClip(String name, AudioFormat format, byte[] pcm)
    {
        this.name = name;
        this.format = format;
        this.pcm = pcm;
    }

    /** Plays the noise once from its beginning. Volume 0..100 as the slider of the player, negative: as it is. */
    public void play(int gainPercentage)
    {
        WORKER.execute(() -> this.start(gainPercentage, false));
    }

    /** Plays the noise over and over until {@link #stop()}. */
    public void loop(int gainPercentage)
    {
        WORKER.execute(() -> this.start(gainPercentage, true));
    }

    public void stop()
    {
        WORKER.execute(() ->
        {
            this.looping = false;

            if (this.clip != null)
                this.clip.stop();

            this.closeLater();
        });
    }

    private void start(int gainPercentage, boolean loop)
    {
        try
        {
            if (this.clip == null)
            {
                this.clip = AudioSystem.getClip();
                this.clip.open(this.format, this.pcm, 0, this.pcm.length);
            }

            this.clip.stop();
            this.clip.setFramePosition(0);

            if (gainPercentage >= 0 && this.clip.isControlSupported(FloatControl.Type.MASTER_GAIN))
            {
                MasterGain.set((FloatControl) this.clip.getControl(FloatControl.Type.MASTER_GAIN), gainPercentage);
            }

            if (loop)
                this.clip.loop(Clip.LOOP_CONTINUOUSLY);
            else
                this.clip.start();

            this.looping = loop;
        }
        catch (Exception | LinkageError e)
        {
            if (!this.reported)
                System.err.println("Deck noise " + this.name + " not available: " + e);

            this.reported = true;
            this.looping = false;
            this.close();
        }

        this.closeLater();
    }

    private void closeLater()
    {
        this.lastUse = System.nanoTime();

        WORKER.schedule(this::closeIfIdle, IDLE_MILLIS, TimeUnit.MILLISECONDS);
    }

    private void closeIfIdle()
    {
        if (this.clip == null || this.looping)
            return;

        if (System.nanoTime() - this.lastUse < (IDLE_MILLIS - 50) * 1_000_000L)
            return;

        if (this.clip.isRunning())
        {
            WORKER.schedule(this::closeIfIdle, IDLE_MILLIS, TimeUnit.MILLISECONDS);

            return;
        }

        this.close();
    }

    private void close()
    {
        if (this.clip != null)
        {
            try
            {
                this.clip.close();
            }
            catch (RuntimeException e)
            {
                // a line that will not close is given up
            }

            this.clip = null;
        }
    }
}
