package iamd.cassetteplayer.audio;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;

import javax.sound.sampled.FloatControl;
import javax.swing.SwingUtilities;

import org.jaudiotagger.audio.AudioFile;
import org.jaudiotagger.audio.AudioFileIO;
import org.jaudiotagger.audio.AudioHeader;
import org.jaudiotagger.audio.exceptions.CannotReadException;
import org.jaudiotagger.audio.exceptions.InvalidAudioFrameException;
import org.jaudiotagger.audio.exceptions.ReadOnlyFileException;
import org.jaudiotagger.tag.FieldKey;
import org.jaudiotagger.tag.Tag;
import org.jaudiotagger.tag.TagException;

import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.ui.ErrorMessage;
import javazoom.jl.decoder.JavaLayerException;

public class MP3FilePlayer implements TrackPlayer
{
    final private ArrayList<Listener> listeners = new ArrayList<Listener>();

    public void addListener(Listener listener)
    {
        this.listeners.add(listener);
    }
    
    final private CassettePlayerDataModel playerDataModel;
    
    final public File file;
    final public String artist, album, title, year;
    final public double frameTime;
    final public String bitrate;
    final public String channels;

    /** Only the blank tape (no file) is kept in memory. A file is read from the disk while it plays. */
    private byte[] mediaContent = null;
    private AudioPlayer player = null;
    private int currentFrame = 0;
    private int frameCount;
    
    private Thread thread;

    public MP3FilePlayer(CassettePlayerDataModel playerDataModel, File file, InputStream fis, double frameTime) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        this.playerDataModel = playerDataModel;
        
        if (file != null)
        {
            AudioFile f = AudioFileIO.read(file);
            Tag tag = f.getTag();
            this.file = file;
            this.artist = tag.getFirst(FieldKey.ARTIST);
            this.album = tag.getFirst(FieldKey.ALBUM);
            this.title = tag.getFirst(FieldKey.TITLE);
            this.year = tag.getFirst(FieldKey.YEAR);
            
            if (frameTime > 0)
            {
                this.frameTime = frameTime;
                this.bitrate = null;
                this.channels = null;
            }
            else
            {
                AudioHeader ah = f.getAudioHeader();
                
                String bitrate;
                try
                {
                    bitrate = Integer.parseInt(ah.getBitRate()) + " Kbps";
                }
                catch(NumberFormatException e)
                {
                    bitrate = ah.getBitRate();
                }

                this.bitrate = bitrate;
                this.channels = ah.getChannels();
                this.frameTime = ah.getPreciseTrackLength() / ah.getNoOfSamples();
            }
        }
        else
        {
            this.file = null;
            this.artist = this.album = this.title = this.year = null;
            this.frameTime = frameTime;
            this.bitrate = null;
            this.channels = null;
        }
            
        // Contributed by ro0tf1sh: the blank tape (no file) is the same ten seconds of noise everywhere
        if (file == null && blankContent != null)
        {
            this.mediaContent = blankContent;
            this.frameCount = blankFrameCount;

            return;
        }

        // Contributed by ro0tf1sh: count MP3 frames streaming from disk instead of keeping the whole file in RAM
        if (file != null)
        {
            AudioPlayer audioPlayer = new AudioPlayer(new java.io.BufferedInputStream(fis, 1 << 18));

            while (audioPlayer.skipFrame()) { /* Skip frames until the end */ }

            this.frameCount = audioPlayer.getCurrentFrame();

            return;
        }

        byte[] buffer = new byte[1024 * 1024];
        
        try (ByteArrayOutputStream baos = new ByteArrayOutputStream())
        {
            int read = 0;
            
            while ((read = fis.read(buffer)) != -1)
                baos.write(buffer, 0, read);
            
            this.mediaContent = baos.toByteArray();
        }
        
        try (ByteArrayInputStream bais = new ByteArrayInputStream(this.mediaContent))
        {
            AudioPlayer audioPlayer = new AudioPlayer(bais);
            
            while (audioPlayer.skipFrame()) { /* Skip frames until the end */ }
            
            this.frameCount = audioPlayer.getCurrentFrame();
        }

        blankFrameCount = this.frameCount;
        blankContent = this.mediaContent;
    }

    private InputStream openStream() throws IOException
    {
        if (this.file == null)
            return new ByteArrayInputStream(this.mediaContent);

        return new java.io.BufferedInputStream(new java.io.FileInputStream(this.file), 1 << 16);
    }

    /** The noise of blank tape, shared by all its pieces. Only read from, never changed. */
    static private volatile byte[] blankContent = null;
    static private volatile int blankFrameCount = 0;

    public boolean play() throws IOException, JavaLayerException
    {
        if (this.currentFrame == this.frameCount)
            return false;
        
        if (this.thread == null)
        {
            final InputStream inputStream = this.openStream();

            this.player = new AudioPlayer(inputStream);
            // Contributed by ro0tf1sh: the blank tape (no file) is never levelled
            this.player.levelFile = this.file;
            this.player.gain = Loudness.getFactor(this.file);
            
            for (int i = 0; i < this.currentFrame - 1; i ++)
                this.player.skipFrame();
            
            final int firstFrame = this.currentFrame, lastFrame = this.frameCount;

            this.thread = new Thread()
            {
                public void run()
                {
                    // Contributed by ro0tf1sh: keep thread/player references to detect a stop/restart race
                    final Thread self = this;
                    final AudioPlayer player = MP3FilePlayer.this.player;
                    CassettePlayerDataModel.Listener playerDataModelListener = null;
                    
                    try
                    {
                        player.play(1);
                        
                        FloatControl masterGainControl = player.getControl(FloatControl.Type.MASTER_GAIN);

                        playerDataModelListener = new CassettePlayerDataModel.Listener()
                        {
                            @Override
                            public void onMasterGainChanged(int masterGainPercentage)
                            {
                                if (masterGainControl == null)
                                {
                                    playerDataModel.setMasterGain(-1);
                                }
                                else
                                {
                                    MasterGain.set(masterGainControl, masterGainPercentage);
                                }
                            }
                        };
                        
                        playerDataModel.addListener(playerDataModelListener);
                        
                        int masterGain = playerDataModel.getMasterGain();
                        
                        if (masterGain != -2)
                        	playerDataModelListener.onMasterGainChanged(masterGain);
                        
                        player.play(lastFrame - firstFrame);
                        
                        inputStream.close();
                        
                        SwingUtilities.invokeLater(new Runnable()
                        {
                            @Override
                            public void run()
                            {
                                // Contributed by ro0tf1sh: ignore stale end-of-track notice from a stopped run
                                if (MP3FilePlayer.this.thread != self)
                                    return;

                                try
                                {
                                    MP3FilePlayer.this.stop();
                                }
                                catch (IOException | InterruptedException e1)
                                {
                                    ErrorMessage.showErrorMessage(e1);
                                }
                                
                                if (MP3FilePlayer.this.getCurrentFrame() == MP3FilePlayer.this.frameCount)
                                {
                                    for (Listener listener : MP3FilePlayer.this.listeners)
                                        listener.onStop();
                                }
                            }
                        });
                    }
                    catch (RuntimeException e1)
                    {
                        // Contributed by ro0tf1sh: report unexpected playback failures and stop the track instead of leaving PLAY stuck
                        SwingUtilities.invokeLater(new Runnable()
                        {
                            @Override
                            public void run()
                            {
                                if (MP3FilePlayer.this.thread != self)
                                    return;

                                try
                                {
                                    MP3FilePlayer.this.stop();
                                }
                                catch (IOException | InterruptedException | RuntimeException e2)
                                {
                                    // report the original failure below
                                }

                                ErrorMessage.showErrorMessage(e1);
                            }
                        });
                    }
                    catch (JavaLayerException | IOException e1)
                    {
                        SwingUtilities.invokeLater(new Runnable()
                        {
                            @Override
                            public void run()
                            {
                                ErrorMessage.showErrorMessage(e1);
                            }
                        });
                    }
                    finally
                    {
                        if (playerDataModelListener != null)
                            playerDataModel.removeListener(playerDataModelListener);

                        try
                        {
                            inputStream.close();
                        }
                        catch (IOException e)
                        {
                            // read-only stream
                        }
                    }
                }
            };
            
            this.thread.start();
        }
        
        return true;
    }

    public void stop() throws IOException, InterruptedException
    {
        if (this.thread != null)
        {
            this.player.close();
            
            this.thread.join();

            this.currentFrame = this.player.getCurrentFrame();

            this.thread = null;
            
            this.player = null;
        }
    }

    @Override public File getFile()       { return this.file; }
    @Override public String getArtist()   { return this.artist; }
    @Override public String getAlbum()    { return this.album; }
    @Override public String getTitle()    { return this.title; }
    @Override public String getYear()     { return this.year; }
    @Override public String getBitrate()  { return this.bitrate; }
    @Override public String getChannels() { return this.channels; }

    @Override
    public void setTotalFrameCount(int frameCount)
    {
        this.frameCount = frameCount;
    }
    
    public int getTotalFrameCount()
    {
        return this.frameCount;
    }

    public int getCurrentFrame()
    {
        if (this.thread != null)
            return this.player.getCurrentFrame();
        else
            return this.currentFrame;
    }

    public boolean ffwd() throws JavaLayerException, IOException, InterruptedException
    {
        if (this.thread != null)
            this.stop();
            
        if (this.currentFrame < this.frameCount)
        {
            this.currentFrame ++;
            return true;
        }
        
        return false;
    }

    public boolean rwnd() throws IOException, InterruptedException
    {
        if (this.thread != null)
            this.stop();
            
        if (this.currentFrame > 0)
        {
            this.currentFrame --;
            return true;
        }
        
        return false;
    }

    public void setCurrentFrame(int frame) throws IOException, InterruptedException
    {
        if (this.thread != null)
            this.stop();
            
        this.currentFrame = frame;
    }

    public double getTrackLength()
    {
        return this.getTotalFrameCount() * this.frameTime;
    }

    public String getTrackLengthAsString()
    {
        return MP3FilePlayer.getTrackLengthAsString(this.getTrackLength());
    }
    
    static public String getTrackLengthAsString(double trackLengthDbl)
    {
        int trackLength = (int) Math.round(trackLengthDbl);

        int durationSec = trackLength % 60;
        int durationMin = trackLength / 60;
        
        if (durationMin >= 60)
        {
            int durationHour = durationMin / 60;

            durationMin %= 60;

            return String.format("%d:%02d:%02d", durationHour, durationMin, durationSec);
        }
        else
            return String.format("%d:%02d", durationMin, durationSec);
    }
}