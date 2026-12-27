package iamd.cassetteplayer.audio;

import java.util.EnumMap;
import java.util.Random;

import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioSystem;
import javax.sound.sampled.Clip;
import javax.sound.sampled.FloatControl;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The noises of the mechanism. They are computed when the program starts, there are no
 * sound files. Everything is quiet on purpose: it should be felt more than heard.
 */
final public class MechanicSounds
{
    public enum Sound
    {
        /** A cassette is pushed into the deck. */
        INSERT,
        /** The door opens and the cassette comes out. */
        EJECT,
        /** The head carriage drops at the end of the tape. */
        AUTO_STOP,
        /** The head turns for the other side. */
        REVERSE,
        /** The motor while winding, loops. */
        WIND
    }

    static final private int RATE = 44100;

    /**
     * How loud the noises are against the music, in percent of what they were rendered at.
     * -Dcassette.mechanic.volume=<0..100> changes it.
     */
    static final public int DEFAULT_VOLUME = 22;
    static final private double VOLUME = readVolume() / 100.;

    /** The same factor for other noises of the deck (the click of the transport keys). */
    static public double getVolumeFactor() { return VOLUME; }

    static public int readVolume()
    {
        try
        {
            return Math.max(0, Math.min(100, Integer.parseInt(System.getProperty("cassette.mechanic.volume", "" + DEFAULT_VOLUME).trim())));
        }
        catch (NumberFormatException e)
        {
            return DEFAULT_VOLUME;
        }
    }

    final private EnumMap<Sound, Clip> clips = new EnumMap<>(Sound.class);

    private boolean enabled = true;
    private boolean winding = false;
    private int masterGainPercentage = 100;
    final private EnumMap<Sound, Integer> playCount = new EnumMap<>(Sound.class);

    public MechanicSounds()
    {
        // -Dcassette.silent=true: no noises at all, for test benches
        if (Boolean.getBoolean("cassette.silent"))
            return;

        for (Sound sound : Sound.values())
        {
            try
            {
                byte[] pcm = toPcm(render(sound));
                Clip clip = AudioSystem.getClip();

                clip.open(new AudioFormat(RATE, 16, 1, true, false), pcm, 0, pcm.length);

                this.clips.put(sound, clip);
            }
            catch (Exception e)
            {
                // No sound card, no free line: the deck simply stays silent
                System.err.println("Mechanic sound " + sound + " not available: " + e);
            }
        }
    }

    /** Samples of a sound, -1..1. Public so a test can look at them. */
    static public double[] render(Sound sound)
    {
        Random random = new Random(sound.ordinal() * 7919L + 17);

        switch (sound)
        {
            case INSERT:
                // A cassette settling in the well: two soft, dull clicks of plastic.
                return mix(0.55, clunk(random, 0.00, 0.030, 0.9), clunk(random, 0.075, 0.018, 0.45));
            case EJECT:
                return mix(0.46, thump(random, 0.00, 0.06, 260, 0.6), thump(random, 0.09, 0.16, 110, 1.0), rattle(random, 0.12, 0.30));
            case AUTO_STOP:
                return mix(0.40, thump(random, 0.00, 0.09, 170, 1.0));
            case REVERSE:
                return mix(0.50, thump(random, 0.00, 0.05, 300, 0.7), thump(random, 0.20, 0.05, 300, 0.7), thump(random, 0.26, 0.08, 150, 0.8));
            default:
                return wind(random);
        }
    }

    /** A dull knock: a low tone that dies away fast, with a short burst of noise at its start. */
    static private double[] thump(Random random, double start, double length, double frequency, double level)
    {
        double[] samples = new double[(int) ((start + length + 0.12) * RATE)];
        int first = (int) (start * RATE);
        double lowpass = 0;

        for (int i = first; i < samples.length; i ++)
        {
            double t = 1. * (i - first) / RATE;
            double tone = Math.sin(2 * Math.PI * frequency * t * (1 - 0.9 * t)) * Math.exp(-t / (length * 0.45));
            lowpass += 0.25 * (random.nextGaussian() - lowpass);
            double click = lowpass * Math.exp(-t / 0.006);

            samples[i] = level * (0.8 * tone + 0.6 * click);
        }

        return samples;
    }

    /**
     * A soft click of plastic on plastic: muffled noise without any tone, that swells within two milliseconds
     * and dies away within a few hundredths of a second.
     */
    static private double[] clunk(Random random, double start, double decay, double level)
    {
        double[] samples = new double[(int) ((start + 6 * decay + 0.01) * RATE)];
        int first = (int) (start * RATE);
        double lowpass = 0, lowpass2 = 0;

        for (int i = first; i < samples.length; i ++)
        {
            double t = 1. * (i - first) / RATE;

            // two low-passes in a row, around 700 Hz: dull, nothing sharp is left
            lowpass += 0.10 * (random.nextGaussian() - lowpass);
            lowpass2 += 0.10 * (lowpass - lowpass2);

            samples[i] = level * 3.2 * lowpass2 * Math.min(1, t / 0.002) * Math.exp(-t / decay);
        }

        return samples;
    }

    /** The spring and the plastic of the door. */
    static private double[] rattle(Random random, double start, double length)
    {
        double[] samples = new double[(int) ((start + length) * RATE)];
        int first = (int) (start * RATE);
        double lowpass = 0;

        for (int i = first; i < samples.length; i ++)
        {
            double t = 1. * (i - first) / RATE;
            lowpass += 0.12 * (random.nextGaussian() - lowpass);

            samples[i] = 0.5 * lowpass * Math.exp(-t / (length * 0.3)) * (0.6 + 0.4 * Math.sin(2 * Math.PI * 38 * t));
        }

        return samples;
    }

    /**
     * The motor and the reels while winding, exactly one second that loops without a seam: every tone has a
     * whole number of cycles in the loop and the noise is faded into itself.
     */
    static private double[] wind(Random random)
    {
        int length = RATE;
        int overlap = RATE / 10;
        double[] noise = new double[length + overlap];
        double lowpass = 0, lowpass2 = 0;

        for (int i = 0; i < noise.length; i ++)
        {
            lowpass += 0.08 * (random.nextGaussian() - lowpass);
            lowpass2 += 0.3 * (lowpass - lowpass2);
            noise[i] = lowpass2;
        }

        double[] samples = new double[length];

        for (int i = 0; i < length; i ++)
        {
            double t = 1. * i / RATE;
            double n = noise[i];

            if (i < overlap)
            {
                double fade = 1. * i / overlap;

                n = n * fade + noise[length + i] * (1 - fade);
            }

            double motor = 0.30 * Math.sin(2 * Math.PI * 187 * t) + 0.16 * Math.sin(2 * Math.PI * 374 * t) + 0.08 * Math.sin(2 * Math.PI * 561 * t);
            double reels = 1 + 0.25 * Math.sin(2 * Math.PI * 23 * t);

            samples[i] = 0.16 * (motor + 2.2 * n) * reels;
        }

        return samples;
    }

    static private double[] mix(double level, double[]... parts)
    {
        int length = 0;

        for (double[] part : parts)
            length = Math.max(length, part.length);

        double[] samples = new double[length];

        for (double[] part : parts)
        {
            for (int i = 0; i < part.length; i ++)
                samples[i] += level * part[i];
        }

        // The last 5 ms always end in silence, so nothing clicks when the clip stops
        int fade = RATE / 200;

        for (int i = 0; i < fade && i < length; i ++)
            samples[length - 1 - i] *= 1. * i / fade;

        return samples;
    }

    static private byte[] toPcm(double[] samples)
    {
        byte[] pcm = new byte[2 * samples.length];

        for (int i = 0; i < samples.length; i ++)
        {
            int value = (int) Math.round(Math.max(-1, Math.min(1, samples[i])) * VOLUME * 32767);

            pcm[2 * i] = (byte) value;
            pcm[2 * i + 1] = (byte) (value >> 8);
        }

        return pcm;
    }

    public void setEnabled(boolean enabled)
    {
        this.enabled = enabled;

        if (!enabled)
            this.setWinding(false);
    }

    /** Volume as the volume slider of the player, 0..100. Negative: the sound card has no volume control. */
    public void setMasterGain(int percentage)
    {
        this.masterGainPercentage = percentage;
    }

    private void applyGain(Clip clip)
    {
        if (this.masterGainPercentage >= 0 && clip.isControlSupported(FloatControl.Type.MASTER_GAIN))
        {
            FloatControl gain = (FloatControl) clip.getControl(FloatControl.Type.MASTER_GAIN);

            gain.setValue(gain.getMinimum() + (gain.getMaximum() - gain.getMinimum()) * this.masterGainPercentage / 100);
        }
    }

    public void play(Sound sound)
    {
        Clip clip = this.clips.get(sound);

        if (!this.enabled || sound == Sound.WIND)
            return;

        this.playCount.merge(sound, 1, Integer::sum);

        if (clip == null)
            return;

        clip.stop();
        clip.setFramePosition(0);
        this.applyGain(clip);
        clip.start();
    }

    /** How often a noise was asked for while the noises were switched on. */
    public int getPlayCount(Sound sound)
    {
        return this.playCount.getOrDefault(sound, 0);
    }

    public boolean isWinding()
    {
        return this.winding;
    }

    /** Switches the winding noise on and off. Calling it again with the same value costs nothing. */
    public void setWinding(boolean winding)
    {
        winding = winding && this.enabled;

        if (winding == this.winding)
            return;

        this.winding = winding;

        Clip clip = this.clips.get(Sound.WIND);

        if (clip == null)
            return;

        if (winding)
        {
            clip.setFramePosition(0);
            this.applyGain(clip);
            clip.loop(Clip.LOOP_CONTINUOUSLY);
        }
        else
        {
            clip.stop();
        }
    }
}
