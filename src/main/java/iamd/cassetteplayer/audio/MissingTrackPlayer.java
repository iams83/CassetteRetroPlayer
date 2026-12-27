package iamd.cassetteplayer.audio;

import java.io.File;

import iamd.cassetteplayer.audio.MP3FilePlayerWrapper.MP3CachedData;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Stands in for a track whose file is gone or cannot be read. It keeps its place and its
 * length on the tape, cannot be played and is skipped. Without it one missing file broke the whole cassette.
 */
public class MissingTrackPlayer implements TrackPlayer
{
    final private File file;
    final private MP3CachedData known;

    private int frameCount;
    private int currentFrame = 0;

    public MissingTrackPlayer(File file, MP3CachedData known)
    {
        this.file = file;
        this.known = known;
        this.frameCount = known != null ? known.getTotalFrameCount() : 0;
    }

    @Override public void addListener(Listener listener) { }
    @Override public File getFile()       { return this.file; }
    @Override public String getArtist()   { return this.known != null ? this.known.artist : ""; }
    @Override public String getAlbum()    { return this.known != null ? this.known.album : ""; }
    @Override public String getTitle()    { return "(missing) " + (this.known != null && this.known.title != null && !this.known.title.isEmpty() ? this.known.title : this.file.getName()); }
    @Override public String getYear()     { return this.known != null ? this.known.year : ""; }
    @Override public String getBitrate()  { return this.known != null ? this.known.bitrate : ""; }
    @Override public String getChannels() { return this.known != null ? this.known.channels : ""; }

    /** Moves to its own end, so the side goes on with the next track. */
    @Override
    public boolean play()
    {
        this.currentFrame = this.frameCount;

        return false;
    }

    @Override public void stop() { }

    @Override
    public boolean ffwd()
    {
        if (this.currentFrame < this.frameCount)
        {
            this.currentFrame ++;
            return true;
        }

        return false;
    }

    @Override
    public boolean rwnd()
    {
        if (this.currentFrame > 0)
        {
            this.currentFrame --;
            return true;
        }

        return false;
    }

    @Override public int getCurrentFrame() { return this.currentFrame; }
    @Override public void setCurrentFrame(int frame) { this.currentFrame = Math.max(0, Math.min(this.frameCount, frame)); }
    @Override public int getTotalFrameCount() { return this.frameCount; }
    @Override public void setTotalFrameCount(int frameCount) { this.frameCount = frameCount; }
    @Override public double getTrackLength() { return this.known != null ? this.known.trackLength : 0; }
    @Override public void debug() { System.out.println("missing: " + this.file); }
}
