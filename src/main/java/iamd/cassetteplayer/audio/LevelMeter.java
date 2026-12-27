package iamd.cassetteplayer.audio;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Level of the music that is being played, for the meters of the deck. The decoders feed
 * the samples they send to the sound card, the user interface reads the level whenever it repaints.
 */
final public class LevelMeter
{
    private LevelMeter() { }

    /** Mean square of the last block per channel, 1.0 = full scale. */
    static private volatile double[] meanSquare = new double[] { 0, 0 };
    static private volatile long lastFeed = 0;

    /** 16 bit little endian, interleaved. */
    static public void feed(byte[] pcm, int length, int channels)
    {
        double[] sum = new double[2];
        int frames = length / (2 * channels);

        if (frames == 0)
            return;

        for (int i = 0, offset = 0; i < frames; i ++, offset += 2 * channels)
        {
            for (int c = 0; c < channels && c < 2; c ++)
            {
                int sample = (short) ((pcm[offset + 2 * c] & 0xff) | (pcm[offset + 2 * c + 1] << 8));

                sum[c] += (double) sample * sample;
            }
        }

        publish(sum, frames, channels);
    }

    /** Interleaved samples as the MP3 decoder delivers them. */
    static public void feed(short[] pcm, int length, int channels)
    {
        double[] sum = new double[2];
        int frames = length / channels;

        if (frames == 0)
            return;

        for (int i = 0, offset = 0; i < frames; i ++, offset += channels)
        {
            for (int c = 0; c < channels && c < 2; c ++)
                sum[c] += (double) pcm[offset + c] * pcm[offset + c];
        }

        publish(sum, frames, channels);
    }

    static private void publish(double[] sum, int frames, int channels)
    {
        double left = sum[0] / frames / (32768. * 32768.);
        double right = channels > 1 ? sum[1] / frames / (32768. * 32768.) : left;

        meanSquare = new double[] { left, right };
        lastFeed = System.nanoTime();
    }

    /**
     * Level of a channel (0 left, 1 right) in dB relative to full scale, -90 when nothing is playing.
     * The value is that of the last block (about 26 ms), the meter adds its own inertia.
     */
    static public double getLevelDb(int channel)
    {
        if (System.nanoTime() - lastFeed > 150_000_000L)
            return -90;

        double value = meanSquare[channel];

        return value <= 1e-9 ? -90 : Math.max(-90, 10 * Math.log10(value));
    }

    static public void reset()
    {
        lastFeed = 0;
    }
}
