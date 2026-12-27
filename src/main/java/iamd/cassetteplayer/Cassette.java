package iamd.cassetteplayer;

import java.awt.Dimension;
import java.awt.Graphics2D;
import java.awt.Shape;
import java.awt.geom.AffineTransform;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedList;
import java.util.function.Predicate;

import org.jaudiotagger.audio.exceptions.CannotReadException;
import org.jaudiotagger.audio.exceptions.InvalidAudioFrameException;
import org.jaudiotagger.audio.exceptions.ReadOnlyFileException;
import org.jaudiotagger.tag.TagException;

import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper.MP3CachedData;
import iamd.cassetteplayer.model.CassetteDesignDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import javazoom.jl.decoder.JavaLayerException;

public class Cassette
{
    public enum Side
    {
        A, B;

        public Side reverse()
        {
            if (this == A)
                return B;
            else
                return A;
        }
    }
    
    final private CassettePlayerDataModel playerDataModel;
    
    final private CassetteDesignDataModel designDataModel = new CassetteDesignDataModel();
    
    final private CassettePainter cassettePainter = new CassettePainter();
    
    final private CassetteSide sides[] = new CassetteSide[2];

    private Side currentSide = Side.A;
    
    public Cassette(CassettePlayerDataModel playerDataModel, File ... audioFiles) throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {        
        this.playerDataModel = playerDataModel;
        
        LinkedList<File> audioFilesList = new LinkedList<File>(Arrays.asList(audioFiles));
        
        CassetteSide sideA = this.sides[Side.A.ordinal()] = new CassetteSide(Side.A);
        CassetteSide sideB = this.sides[Side.B.ordinal()] = new CassetteSide(Side.B);

        // Contributed by ro0tf1sh: balance sides by playing time, not by the number of frames
        while (!audioFilesList.isEmpty())
        {
            if (sideA.getDurationSeconds() <= sideB.getDurationSeconds())
                sideA.getAudioPlayers().add(MP3FilePlayerWrapper.createFromFile(playerDataModel, audioFilesList.removeFirst()));
            else
                sideB.getAudioPlayers().add(0, MP3FilePlayerWrapper.createFromFile(playerDataModel, audioFilesList.removeLast()));
        }
        
        this.initialize();
    }

    public Cassette(CassettePlayerDataModel playerDataModel, ArrayList<MP3CachedData> audioFilesA, ArrayList<MP3CachedData> audioFilesB) throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {        
        this.playerDataModel = playerDataModel;
        
        CassetteSide sideA = this.sides[Side.A.ordinal()] = new CassetteSide(Side.A);
        CassetteSide sideB = this.sides[Side.B.ordinal()] = new CassetteSide(Side.B);

        for (MP3CachedData file : audioFilesA)
            sideA.getAudioPlayers().add(MP3FilePlayerWrapper.createFromFile(playerDataModel, file));

        for (MP3CachedData file : audioFilesB)
            sideB.getAudioPlayers().add(MP3FilePlayerWrapper.createFromFile(playerDataModel, file));

        this.initialize();
    }

    /** Contributed by ro0tf1sh: a cassette whose two sides are given, as from two playlists. */
    static public Cassette createFromSides(CassettePlayerDataModel playerDataModel, String name, java.util.List<File> sideA, java.util.List<File> sideB)
            throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        ArrayList<MP3CachedData> tracksA = new ArrayList<>(), tracksB = new ArrayList<>();

        for (File file : sideA)
            tracksA.add(MP3FilePlayerWrapper.readFile(playerDataModel, file));

        for (File file : sideB)
            tracksB.add(MP3FilePlayerWrapper.readFile(playerDataModel, file));

        Cassette cassette = new Cassette(playerDataModel, tracksA, tracksB);

        cassette.getCassetteSide(Side.A).setHeaderLine(name);
        cassette.getCassetteSide(Side.B).setHeaderLine(name);

        return cassette;
    }

    void initialize() throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        CassetteSide sideA = this.getCassetteSide(Side.A);
        CassetteSide sideB = this.getCassetteSide(Side.B);

        Predicate<MP3FilePlayerWrapper> noiseSelector = new Predicate<MP3FilePlayerWrapper>()
        {
            @Override
            public boolean test(MP3FilePlayerWrapper t)
            {
                return t.file == null;
            }
        };
        
        sideA.getAudioPlayers().removeIf(noiseSelector);
        sideB.getAudioPlayers().removeIf(noiseSelector);
        
        // Contributed by ro0tf1sh: make both sides equal in playing time (filling shorter side with blank tape)
        CassetteSide shorter = sideA.getDurationSeconds() <= sideB.getDurationSeconds() ? sideA : sideB;
        CassetteSide longer = shorter == sideA ? sideB : sideA;
        int blankFrames = (int) Math.round((longer.getDurationSeconds() - shorter.getDurationSeconds()) / BLANK_FRAME_SECONDS);

        while (blankFrames > 0)
        {
            MP3FilePlayerWrapper blank = MP3FilePlayerWrapper.createNoise(this.playerDataModel, blankFrames);

            if (blank.getTotalFrameCount() <= 0)
                break;

            shorter.getAudioPlayers().add(blank);
            blankFrames -= blank.getTotalFrameCount();
        }
        
        sideA.initialize();
        sideB.initialize();
    }

    /** Length of a frame of the blank tape (MP3 at 44.1 kHz). */
    static final private double BLANK_FRAME_SECONDS = 1152. / 44100;

    public CassetteSide getCassetteSide(Side side)
    {
        return this.sides[side.ordinal()];
    }
    
    public Side getCurrentSide()
    {
        return this.currentSide;
    }
    
    public CassetteSide getCurrentCassetteSide()
    {
        return this.getCassetteSide(this.currentSide);
    }
    
    public int getTotalFrameCount()
    {
        return this.getCurrentCassetteSide().getTotalFrameCount();
    }

    public int getCurrentFrame()
    {
        return this.getCurrentCassetteSide().getCurrentFrame();
    }

    public boolean ffwd() throws JavaLayerException, IOException, InterruptedException
    {
        return this.getCurrentCassetteSide().ffwd();
    }

    public boolean rwnd() throws IOException, InterruptedException
    {
        return this.getCurrentCassetteSide().rwnd();
    }

    public boolean play() throws IOException, JavaLayerException
    {
        return this.getCurrentCassetteSide().play();
    }

    public void stop() throws IOException, InterruptedException
    {
        this.getCurrentCassetteSide().stop();
    }

    public void setCurrentFrame(int frame) throws IOException, InterruptedException
    {
        this.getCurrentCassetteSide().setCurrentFrame(frame);
    }

    public double getProgress()
    {
        int total = this.getTotalFrameCount();

        // Guard against 0/0 (NaN) on an empty cassette
        return total > 0 ? 1. * this.getCurrentFrame() / total : 0;
    }

    public void setProgress(double progress) throws IOException, InterruptedException
    {
        int frame = (int) Math.round(progress * this.getTotalFrameCount());
        
        if (frame < 0)
            frame = 0;
        
        if (frame >= this.getTotalFrameCount())
            frame = this.getTotalFrameCount();
        
        this.setCurrentFrame(frame);
    }

    public void setCurrentSide(Side side) throws IOException, InterruptedException
    {
        if (this.currentSide != side)
            reverse();
    }

    public void reverse() throws IOException, InterruptedException
    {
        // Contributed by ro0tf1sh: turning the cassette keeps the place on the tape in time
        double played = this.getCurrentCassetteSide().getPositionSeconds();

        this.currentSide = this.currentSide.reverse();

        CassetteSide side = this.getCurrentCassetteSide();

        this.setCurrentFrame(side.getFrameAtSeconds(side.getDurationSeconds() - played));
    }

    public CassetteDesignDataModel getDesignDataModel()
    {
        return this.designDataModel;
    }

    /** Contributed by ro0tf1sh: the part of the last picture that changes while the tape runs. */
    public java.awt.Rectangle getMovingBounds()
    {
        return this.cassettePainter.getMovingBounds();
    }

    /** Physical Side-A normalized tape progress (0 = full on left, 1 = full on right), continuous across flips. */
    public float getPhysicalProgressSideA()
    {
        CassetteSide active = this.getCurrentCassetteSide();
        double p = active.getPositionSeconds() / Math.max(0.01, active.getDurationSeconds());
        p = Math.max(0.0, Math.min(1.0, p));
        return (float) (this.currentSide == Side.A ? p : (1.0 - p));
    }

    public Shape paint(Graphics2D g2, Dimension size, AffineTransform tx2, Side side, int rotation)
    {
        return this.cassettePainter.paintCassette(g2, size, tx2, this.designDataModel,
                this.getCassetteSide(Side.A), this.getCassetteSide(Side.B),
                side, this.getPhysicalProgressSideA(), rotation);
    }

    /** Renders the true 3D 180-degree left-to-right flip directly from the live 3D cassette mesh. */
    public void paintFlip3D(Graphics2D g2, AffineTransform tx2, Dimension panelSize, Side outgoingSide, double flipProgress, int rotation)
    {
        this.cassettePainter.paintFlip3D(g2, tx2, panelSize, this.designDataModel,
                this.getCassetteSide(Side.A), this.getCassetteSide(Side.B),
                this.getPhysicalProgressSideA(), outgoingSide, flipProgress, rotation);
    }

    /** Renders the cassette at an arbitrary interactive 3D yaw/pitch angle (for the design editor preview). */
    public void paintOrbit3D(Graphics2D g2, AffineTransform tx2, Dimension panelSize, float yawRad, float pitchRad, int rotation, boolean highQuality)
    {
        this.cassettePainter.paintOrbit3D(g2, tx2, panelSize, this.designDataModel,
                this.getCassetteSide(Side.A), this.getCassetteSide(Side.B),
                this.getPhysicalProgressSideA(), yawRad, pitchRad, rotation, highQuality);
    }

    /** Exports the exact 3D mesh rendered on screen to Wavefront OBJ + MTL + PNG label textures. */
    public void exportObj(File objFile, int rotation) throws IOException
    {
        this.cassettePainter.exportObj(objFile, this.designDataModel,
                this.getCassetteSide(Side.A), this.getCassetteSide(Side.B),
                this.getPhysicalProgressSideA(), this.currentSide, rotation);
    }

    public void invalidateCache()
    {
        this.cassettePainter.invalidateCache();
    }

    public void moveTrackUp(Side side, int index) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        if (index <= 0)
        {
            ArrayList<MP3FilePlayerWrapper> audioPlayersBWithNoNoise = this.getCassetteSide(side.reverse()).getAudioPlayersWithNoNoise();
            
            ArrayList<MP3FilePlayerWrapper> audioPlayersA = this.getCassetteSide(side).getAudioPlayers();
            ArrayList<MP3FilePlayerWrapper> audioPlayersB = this.getCassetteSide(side.reverse()).getAudioPlayers();

            audioPlayersB.add(audioPlayersBWithNoNoise.size() - 1, audioPlayersA.remove(0));

            this.initialize();
        }
        else
        {
            ArrayList<MP3FilePlayerWrapper> audioPlayersAWithNoNoise = this.getCassetteSide(side).getAudioPlayersWithNoNoise();

            if (index < audioPlayersAWithNoNoise.size())
            {
                ArrayList<MP3FilePlayerWrapper> audioPlayersA = this.getCassetteSide(side).getAudioPlayers();
                
                audioPlayersA.add(index - 1, audioPlayersA.remove(index));
            }
        }
    }

    public void moveTrackDown(Side side, int index) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        ArrayList<MP3FilePlayerWrapper> audioPlayersAWithNoNoise = this.getCassetteSide(side).getAudioPlayersWithNoNoise();

        if (index >= audioPlayersAWithNoNoise.size())
        {
            ArrayList<MP3FilePlayerWrapper> audioPlayersA = this.getCassetteSide(side).getAudioPlayers();
            ArrayList<MP3FilePlayerWrapper> audioPlayersB = this.getCassetteSide(side.reverse()).getAudioPlayers();

            audioPlayersB.add(0, audioPlayersA.remove(audioPlayersAWithNoNoise.size() - 1));
            
            this.initialize();
        }
        else if (index >= 0)
        {
            moveTrackUp(side, index + 1);
        } 
    }

    /**
     * Contributed by ro0tf1sh: puts other files in the place of tracks (old file to new file), for music
     * that was moved or converted. What is written on the cassette and where the tape stands (in time) stay.
     */
    public int relocate(java.util.Map<File, File> moved) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException, InterruptedException
    {
        int changed = 0;

        for (Side side : Side.values())
        {
            for (MP3FilePlayerWrapper track : this.getCassetteSide(side).getAudioPlayers())
            {
                if (track.file != null && moved.get(track.file) != null)
                    changed ++;
            }
        }

        if (changed == 0)
            return 0;

        this.stop();

        CassetteSide[] sides = { this.getCassetteSide(Side.A), this.getCassetteSide(Side.B) };
        String[] headers = { sides[0].getHeaderLine(), sides[1].getHeaderLine() };
        String[] bodies = { sides[0].getBodyText(), sides[1].getBodyText() };
        double position = this.getCurrentCassetteSide().getPositionSeconds();

        for (CassetteSide side : sides)
        {
            ArrayList<MP3FilePlayerWrapper> tracks = side.getAudioPlayers();

            for (int i = 0; i < tracks.size(); i ++)
            {
                File now = tracks.get(i).file != null ? moved.get(tracks.get(i).file) : null;

                if (now != null)
                    tracks.set(i, MP3FilePlayerWrapper.createFromFile(this.playerDataModel, now));
            }
        }

        this.initialize();

        for (int i = 0; i < 2; i ++)
            sides[i].setPrintedText(headers[i], bodies[i]);

        this.setCurrentFrame(this.getCurrentCassetteSide().getFrameAtSeconds(Math.min(position, this.getCurrentCassetteSide().getDurationSeconds())));
        this.invalidateCache();

        return changed;
    }

    public void addTracks(Side side, File[] files) throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        ArrayList<MP3FilePlayerWrapper> audioPlayersA = this.getCassetteSide(side).getAudioPlayers();
        
        for (File file : files)
        {
            audioPlayersA.add(MP3FilePlayerWrapper.createFromFile(this.playerDataModel, file));
        }
        
        this.initialize();
    }

    public void removeTrack(Side side, int index) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        if (index >= 0 && index < this.getCassetteSide(side).getAudioPlayers().size())
        {
            this.getCassetteSide(side).getAudioPlayers().remove(index);
            
            this.initialize();
        }
    }
}
