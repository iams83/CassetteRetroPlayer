package iamd.cassetteplayer.audio;

import java.io.File;
import java.io.IOException;

import javazoom.jl.decoder.JavaLayerException;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * What the cassette needs from a track, independent of the decoder behind it.
 * Positions are counted in frames, a frame is 1152 samples (the size of an MP3 frame).
 */
public interface TrackPlayer
{
    public interface Listener
    {
        /** The track was played to its end (not: stopped by the user). */
        public void onStop();
    }

    public void addListener(Listener listener);

    public File getFile();
    public String getArtist();
    public String getAlbum();
    public String getTitle();
    public String getYear();
    public String getBitrate();
    public String getChannels();

    public boolean play() throws IOException, JavaLayerException;
    public void stop() throws IOException, InterruptedException;
    public boolean ffwd() throws JavaLayerException, IOException, InterruptedException;
    public boolean rwnd() throws IOException, InterruptedException;

    public int getCurrentFrame();
    public void setCurrentFrame(int frame) throws IOException, InterruptedException;
    public int getTotalFrameCount();
    public void setTotalFrameCount(int frameCount);
    public double getTrackLength();

    public void debug();
}
