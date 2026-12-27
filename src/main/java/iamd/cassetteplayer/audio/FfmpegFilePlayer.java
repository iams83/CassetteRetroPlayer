package iamd.cassetteplayer.audio;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Locale;

import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioSystem;
import javax.sound.sampled.FloatControl;
import javax.sound.sampled.LineUnavailableException;
import javax.sound.sampled.SourceDataLine;
import javax.swing.SwingUtilities;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.ui.ErrorMessage;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Plays everything ffmpeg can decode (Opus, FLAC, AAC, Ogg Vorbis, WAV ...). ffmpeg delivers
 * plain samples through a pipe, this class sends them to the sound card. The file is never loaded as a
 * whole, starting in the middle of a track costs nothing.
 */
public class FfmpegFilePlayer implements TrackPlayer
{
    /** Samples per frame, as an MP3 frame, so both kinds of track move the tape alike. */
    static final public int FRAME_SAMPLES = 1152;
    static final private int CHANNELS = 2;
    static final private int FRAME_BYTES = FRAME_SAMPLES * CHANNELS * 2;
    /** Rates every sound card takes. Anything else (88.2, 96, 192 kHz) is resampled to 48 kHz. */
    static final private int[] DIRECT_RATES = { 44100, 48000 };

    final private ArrayList<Listener> listeners = new ArrayList<Listener>();

    final private CassettePlayerDataModel playerDataModel;
    final private File file;
    final private String artist, album, title, year, bitrate, channels;
    final private int sampleRate;
    final private double frameTime;

    private int frameCount;
    private int currentFrame = 0;

    private Thread thread;
    private volatile boolean closed;
    private volatile Process process;
    private volatile SourceDataLine line;
    private volatile int startFrame;

    public FfmpegFilePlayer(CassettePlayerDataModel playerDataModel, File file) throws IOException
    {
        this.playerDataModel = playerDataModel;
        this.file = file;

        if (!file.isFile())
            throw new IOException("File not found: " + file);

        String json = Ffmpeg.run(Arrays.asList(Ffmpeg.getFfprobe(), "-v", "error", "-select_streams", "a:0",
                "-show_entries", "format=duration,bit_rate:format_tags:stream=codec_name,sample_rate,channels,bit_rate,duration:stream_tags",
                "-of", "json", file.getPath()), 30);

        try
        {
            JSONObject probe = new JSONObject(json);
            JSONArray streams = probe.optJSONArray("streams");

            if (streams == null || streams.length() == 0)
                throw new IOException("No audio in " + file);

            JSONObject stream = streams.getJSONObject(0);
            JSONObject format = probe.optJSONObject("format");

            if (format == null)
                format = new JSONObject();

            // Ogg and Opus keep the tags at the stream, everything else at the container
            JSONObject[] tags = { format.optJSONObject("tags"), stream.optJSONObject("tags") };

            this.artist = tag(tags, "artist");
            this.album = tag(tags, "album");
            String title = tag(tags, "title");
            this.title = title.isEmpty() ? file.getName().replaceFirst("\\.[^.]+$", "") : title;
            String date = tag(tags, "date").isEmpty() ? tag(tags, "year") : tag(tags, "date");
            this.year = date.matches("\\d{4}.*") ? date.substring(0, 4) : "";

            int sourceRate = number(stream.optString("sample_rate", "44100"), 44100).intValue();
            this.sampleRate = Arrays.stream(DIRECT_RATES).anyMatch(rate -> rate == sourceRate) ? sourceRate : 48000;
            this.frameTime = 1. * FRAME_SAMPLES / this.sampleRate;

            double duration = number(format.optString("duration", ""), -1.).doubleValue();

            if (duration <= 0)
                duration = number(stream.optString("duration", ""), -1.).doubleValue();

            if (duration <= 0)
                throw new IOException("Length unknown: " + file);

            this.frameCount = Math.max(1, (int) Math.ceil(duration / this.frameTime));

            String codec = stream.optString("codec_name", "");
            double bitsPerSecond = number(stream.optString("bit_rate", ""), -1.).doubleValue();

            if (bitsPerSecond <= 0)
                bitsPerSecond = number(format.optString("bit_rate", ""), -1.).doubleValue();

            if (Arrays.asList("flac", "alac", "ape", "wavpack", "tta").contains(codec) || codec.startsWith("pcm_"))
                this.bitrate = "Lossless";
            else if (bitsPerSecond > 0)
                this.bitrate = Math.round(bitsPerSecond / 1000) + " Kbps";
            else
                this.bitrate = codec.toUpperCase(Locale.ROOT);

            int channelCount = stream.optInt("channels", 2);
            this.channels = channelCount == 1 ? "Mono" : channelCount == 2 ? "Stereo" : channelCount + " channels";
        }
        catch (JSONException e)
        {
            throw new IOException("Cannot read " + file, e);
        }
    }

    static private String tag(JSONObject[] sources, String key)
    {
        for (JSONObject tags : sources)
        {
            if (tags == null)
                continue;

            for (String name : tags.keySet())
            {
                if (name.equalsIgnoreCase(key))
                {
                    String value = String.valueOf(tags.get(name)).trim();

                    if (!value.isEmpty())
                        return value;
                }
            }
        }

        return "";
    }

    static private Number number(String text, Number fallback)
    {
        try
        {
            return Double.parseDouble(text);
        }
        catch (NumberFormatException e)
        {
            return fallback;
        }
    }

    @Override public void addListener(Listener listener) { this.listeners.add(listener); }
    @Override public File getFile()       { return this.file; }
    @Override public String getArtist()   { return this.artist; }
    @Override public String getAlbum()    { return this.album; }
    @Override public String getTitle()    { return this.title; }
    @Override public String getYear()     { return this.year; }
    @Override public String getBitrate()  { return this.bitrate; }
    @Override public String getChannels() { return this.channels; }

    @Override
    public boolean play() throws IOException
    {
        if (this.currentFrame >= this.frameCount)
            return false;

        if (this.thread != null)
            return true;

        final int firstFrame = this.currentFrame;
        final int lastFrame = this.frameCount;
        // The same loudness from track to track, if the deck is set so and the file is measured
        final float[] level = { Loudness.getFactor(this.file) };
        final int[] levelGeneration = { Loudness.getGeneration() };
        final File levelFile = this.file;

        // Opened here, not in the thread: a missing ffmpeg or a busy sound card is reported to the caller
        final Process decoder = new ProcessBuilder(Ffmpeg.getFfmpeg(), "-nostdin", "-v", "error",
                "-ss", String.format(Locale.ROOT, "%.6f", firstFrame * this.frameTime),
                "-i", this.file.getPath(), "-map", "0:a:0", "-vn", "-sn", "-dn",
                "-f", "s16le", "-acodec", "pcm_s16le", "-ac", String.valueOf(CHANNELS), "-ar", String.valueOf(this.sampleRate), "-")
                .redirectError(ProcessBuilder.Redirect.DISCARD)
                .start();

        final SourceDataLine output;

        try
        {
            AudioFormat format = new AudioFormat(this.sampleRate, 16, CHANNELS, true, false);

            output = AudioSystem.getSourceDataLine(format);
            output.open(format, FRAME_BYTES * 8);
        }
        catch (LineUnavailableException | IllegalArgumentException e)
        {
            decoder.destroyForcibly();
            throw new IOException("The sound card does not take " + this.sampleRate + " Hz stereo: " + e.getMessage(), e);
        }

        this.closed = false;
        this.process = decoder;
        this.line = output;
        this.startFrame = firstFrame;

        this.thread = new Thread("ffmpeg " + this.file.getName())
        {
            @Override
            public void run()
            {
                final Thread self = this;
                boolean reachedEnd = false;
                IOException failure = null;
                CassettePlayerDataModel.Listener gainListener = null;

                try (InputStream pcm = decoder.getInputStream())
                {
                    final FloatControl gain = output.isControlSupported(FloatControl.Type.MASTER_GAIN)
                            ? (FloatControl) output.getControl(FloatControl.Type.MASTER_GAIN) : null;

                    gainListener = new CassettePlayerDataModel.Listener()
                    {
                        @Override
                        public void onMasterGainChanged(int masterGainPercentage)
                        {
                            if (gain == null)
                                playerDataModel.setMasterGain(-1);
                            else
                                gain.setValue(gain.getMinimum() + (gain.getMaximum() - gain.getMinimum()) * masterGainPercentage / 100);
                        }
                    };

                    playerDataModel.addListener(gainListener);

                    if (playerDataModel.getMasterGain() != -2)
                        gainListener.onMasterGainChanged(playerDataModel.getMasterGain());

                    output.start();

                    byte[] buffer = new byte[FRAME_BYTES];
                    int frame = firstFrame;

                    while (!closed && frame < lastFrame)
                    {
                        int read = pcm.readNBytes(buffer, 0, FRAME_BYTES);

                        if (read <= 0)
                            break;

                        read -= read % (2 * CHANNELS);

                        // The key of the deck works at once, not only from the next track on
                        if (levelGeneration[0] != Loudness.getGeneration())
                        {
                            levelGeneration[0] = Loudness.getGeneration();
                            level[0] = Loudness.getFactor(levelFile);
                        }

                        if (level[0] != 1f)
                            Loudness.apply(buffer, read, level[0]);

                        LevelMeter.feed(buffer, read, CHANNELS);
                        output.write(buffer, 0, read);
                        frame ++;
                    }

                    if (!closed)
                    {
                        output.drain();
                        reachedEnd = !closed;
                    }
                }
                catch (IOException e)
                {
                    if (!closed)
                        failure = e;
                }
                finally
                {
                    decoder.destroyForcibly();

                    if (gainListener != null)
                        playerDataModel.removeListener(gainListener);
                }

                final boolean ended = reachedEnd;
                final IOException error = failure;

                SwingUtilities.invokeLater(new Runnable()
                {
                    @Override
                    public void run()
                    {
                        // Someone stopped (and maybe restarted) the track in the meantime: nothing to report
                        if (FfmpegFilePlayer.this.thread != self)
                            return;

                        FfmpegFilePlayer.this.thread = null;
                        FfmpegFilePlayer.this.line = null;
                        FfmpegFilePlayer.this.process = null;
                        FfmpegFilePlayer.this.currentFrame = Math.min(FfmpegFilePlayer.this.frameCount, startFrame + (int) (output.getLongFramePosition() / FRAME_SAMPLES));

                        output.close();

                        if (error != null)
                        {
                            ErrorMessage.showErrorMessage(error);
                        }
                        else if (ended)
                        {
                            // The length in the file header is not exact to the frame
                            FfmpegFilePlayer.this.currentFrame = FfmpegFilePlayer.this.frameCount;

                            for (Listener listener : FfmpegFilePlayer.this.listeners)
                                listener.onStop();
                        }
                    }
                });
            }
        };

        this.thread.setDaemon(true);
        this.thread.start();

        return true;
    }

    /** The frame that is audible right now: what was sent to the sound card minus what still waits in its buffer. */
    private int getAudibleFrame()
    {
        SourceDataLine output = this.line;

        if (output == null)
            return this.currentFrame;

        int frame = this.startFrame + (int) (output.getLongFramePosition() / FRAME_SAMPLES);

        return Math.max(0, Math.min(this.frameCount, frame));
    }

    @Override
    public void stop() throws InterruptedException
    {
        Thread playing = this.thread;

        if (playing == null)
            return;

        SourceDataLine output = this.line;
        Process decoder = this.process;

        this.currentFrame = this.getAudibleFrame();
        this.closed = true;

        // From here on the track counts as stopped: the end-of-track notice of the playing thread, which may
        // already be on its way, finds another state and does nothing.
        this.thread = null;
        this.line = null;
        this.process = null;

        // Releases a write that waits for room in the buffer of the sound card
        output.stop();
        output.flush();

        if (decoder != null)
            decoder.destroyForcibly();

        playing.join();
        output.close();
    }

    @Override
    public int getCurrentFrame()
    {
        return this.thread != null ? this.getAudibleFrame() : this.currentFrame;
    }

    @Override
    public void setCurrentFrame(int frame) throws InterruptedException
    {
        this.stop();

        this.currentFrame = Math.max(0, Math.min(this.frameCount, frame));
    }

    @Override
    public int getTotalFrameCount()
    {
        return this.frameCount;
    }

    @Override
    public void setTotalFrameCount(int frameCount)
    {
        this.frameCount = frameCount;
    }

    @Override
    public boolean ffwd() throws InterruptedException
    {
        this.stop();

        if (this.currentFrame < this.frameCount)
        {
            this.currentFrame ++;
            return true;
        }

        return false;
    }

    @Override
    public boolean rwnd() throws InterruptedException
    {
        this.stop();

        if (this.currentFrame > 0)
        {
            this.currentFrame --;
            return true;
        }

        return false;
    }

    @Override
    public double getTrackLength()
    {
        return this.frameCount * this.frameTime;
    }

    @Override
    public void debug()
    {
        System.out.println(this.getCurrentFrame() + "/" + this.getTotalFrameCount() + " " + this.artist + " " + this.album + " " + this.title);
    }
}
