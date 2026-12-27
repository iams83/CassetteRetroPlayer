package iamd.cassetteplayer.audio;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;

import org.jaudiotagger.audio.exceptions.CannotReadException;
import org.jaudiotagger.audio.exceptions.InvalidAudioFrameException;
import org.jaudiotagger.audio.exceptions.ReadOnlyFileException;
import org.jaudiotagger.tag.TagException;
import org.json.JSONObject;

import iamd.cassetteplayer.model.CassettePlayerDataModel;
import javazoom.jl.decoder.JavaLayerException;

public class MP3FilePlayerWrapper
{
    public interface Listener
    {
        public void onStop();
    }
    
    final private ArrayList<Listener> listeners = new ArrayList<Listener>();

    public void addListener(Listener listener)
    {
        // Contributed by ro0tf1sh: avoid duplicate listeners when a side is re-initialized
        if (!this.listeners.contains(listener))
            this.listeners.add(listener);
    }
    
	final private TrackPlayer.Listener defaultListener = new TrackPlayer.Listener()
	{
		@Override
		public void onStop()
		{
			for (Listener listener : listeners)
				listener.onStop();
		}
	};

	static public class MP3CachedData
	{
		final public File file;
		final public String artist;
		final public String album;
		final public String year;
		final public String title;
		final public String bitrate;
		final public String channels;
		final public double trackLength;

		private boolean isTotalFrameCountSet = false;
		private int totalFrameCount;
		
		private boolean isCurrentFrameSet = false;
		private int currentFrame;
		
		public MP3CachedData(TrackPlayer mp3FilePlayer)
		{
			this.file = mp3FilePlayer.getFile();
			this.artist = mp3FilePlayer.getArtist();
			this.album = mp3FilePlayer.getAlbum();
			this.year = mp3FilePlayer.getYear();
			this.title = mp3FilePlayer.getTitle();
			this.bitrate = mp3FilePlayer.getBitrate();
			this.channels = mp3FilePlayer.getChannels();
			this.trackLength = mp3FilePlayer.getTrackLength();
			this.totalFrameCount = mp3FilePlayer.getTotalFrameCount();
		}

		public MP3CachedData(JSONObject track)
		{
			this.file = new File(track.getString("file"));
			this.artist = track.getString("artist");
			this.album = track.getString("album");
			this.year = track.getString("year");
			this.title = track.getString("title");
			this.bitrate = track.getString("bitrate");
			this.channels = track.getString("channels");
			this.trackLength = track.getDouble("trackLength");
			this.totalFrameCount = track.getInt("totalFrameCount");
			
		}

		public JSONObject toJSONObject()
		{
	    	JSONObject track = new JSONObject();
	    	
	    	track.put("file", this.file.getAbsolutePath());
	    	track.put("artist", this.artist);
	    	track.put("album", this.album);
	    	track.put("year", this.year);
	    	track.put("title", this.title);
	    	track.put("bitrate", this.bitrate);
	    	track.put("channels", this.channels);
	    	track.put("trackLength", this.trackLength);
	    	track.put("totalFrameCount", this.totalFrameCount);
	    	
			return track;
		}

		public int getTotalFrameCount()
		{
			return this.totalFrameCount;
		}

		public void setTotalFrameCount(int maxTotalFrame)
		{
			this.totalFrameCount = maxTotalFrame;
			
			this.isTotalFrameCountSet = true;
		}
		
		public boolean isTotalFrameCountSet()
		{
			return this.isTotalFrameCountSet;
		}

		public void setCurrentFrame(int frame)
		{
			this.currentFrame = frame;
			
			this.isCurrentFrameSet = true;
		}
		
		public int getCurrentFrame()
		{
			return this.currentFrame;
		}
		
		public boolean isCurrentFrameSet()
		{
			return this.isCurrentFrameSet;
		}
	}
	
	final private CassettePlayerDataModel playerDataModel;
	final public File file;
	final private double frameTime;
	
	// Contributed by ro0tf1sh: both can be set by the background thread that prepares the next track
	private volatile TrackPlayer actualMp3FilePlayer;
	private volatile MP3CachedData cachedData;

	static final private java.util.concurrent.ExecutorService PREPARER = java.util.concurrent.Executors.newSingleThreadExecutor(runnable ->
	{
		Thread thread = new Thread(runnable, "next track");

		thread.setDaemon(true);

		return thread;
	});

	/**
	 * Contributed by ro0tf1sh: opens the file of this track in the background so track transitions do not block the EDT.
	 */
	public void prepare()
	{
		if (this.actualMp3FilePlayer != null || this.file == null)
			return;

		PREPARER.execute(() ->
		{
			try
			{
				this.getActualMP3FilePlayer();
			}
			catch (RuntimeException e)
			{
				System.err.println("Cannot prepare " + this.file + ": " + e);
			}
		});
	}

    public MP3FilePlayerWrapper(CassettePlayerDataModel playerDataModel, File file, InputStream is, double frameTime) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
		this.playerDataModel = playerDataModel;
		this.file = file;
		this.frameTime = frameTime;
		
		if (is != null)
		{
			try
			{
				this.buildActualMp3FilePlayer(is);
	        }
	        catch (IOException | JavaLayerException | CannotReadException | TagException | ReadOnlyFileException | InvalidAudioFrameException | InterruptedException e)
	        {
				e.printStackTrace();
			}
		}
	}

	public MP3FilePlayerWrapper(CassettePlayerDataModel playerDataModel, MP3CachedData cachedData) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
	{
		this.playerDataModel = playerDataModel;
		this.file = cachedData.file;
		this.frameTime = -1;
		this.cachedData = cachedData;
	}

	private synchronized TrackPlayer getActualMP3FilePlayer()
	{
		if (this.actualMp3FilePlayer != null)
			return this.actualMp3FilePlayer;

		try
		{
			// Contributed by ro0tf1sh: everything but MP3 is decoded by ffmpeg
			if (!AudioFormats.isBuiltIn(this.file))
			{
				this.adopt(new FfmpegFilePlayer(this.playerDataModel, this.file));
			}
			else
			{
				try (FileInputStream fis = new FileInputStream(this.file))
				{
					this.buildActualMp3FilePlayer(fis);
				}
			}
		}
		catch (IOException | JavaLayerException | CannotReadException | TagException | ReadOnlyFileException | InvalidAudioFrameException | InterruptedException | RuntimeException e)
		{
			// Contributed by ro0tf1sh: a file that is gone or broken keeps its place on the tape and is skipped
			System.err.println("Cannot open " + this.file + ": " + e);

			MP3CachedData known = this.cachedData;

			MissingTrackPlayer missing = new MissingTrackPlayer(this.file, known);

			if (known != null && known.isCurrentFrameSet())
				missing.setCurrentFrame(known.getCurrentFrame());

			this.actualMp3FilePlayer = missing;

			if (known == null)
				this.cachedData = new MP3CachedData(this.actualMp3FilePlayer);
		}

		return this.actualMp3FilePlayer;
	}

	private void buildActualMp3FilePlayer(InputStream fis) throws IOException, JavaLayerException,
			CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException, InterruptedException
	{
		this.adopt(new MP3FilePlayer(this.playerDataModel, this.file, fis, this.frameTime));
	}

	private void adopt(TrackPlayer player) throws IOException, InterruptedException
	{
		this.actualMp3FilePlayer = player;

		if (this.cachedData != null)
		{
			if (this.cachedData.isCurrentFrameSet())
				this.actualMp3FilePlayer.setCurrentFrame(this.cachedData.getCurrentFrame());

			if (this.cachedData.isTotalFrameCountSet())
				this.actualMp3FilePlayer.setTotalFrameCount(this.cachedData.getTotalFrameCount());
		}

		this.cachedData = new MP3CachedData(this.actualMp3FilePlayer);
		this.actualMp3FilePlayer.addListener(this.defaultListener);
	}

	private MP3CachedData getCachedData()
	{
		if (this.cachedData == null)
	        this.getActualMP3FilePlayer();
		
		return this.cachedData;
	}

	public static MP3FilePlayerWrapper createFromFile(CassettePlayerDataModel playerDataModel, File file) throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
		return new MP3FilePlayerWrapper(playerDataModel, file, null, -1);
    }

	public static MP3FilePlayerWrapper createFromFile(CassettePlayerDataModel playerDataModel, MP3CachedData file) throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
		return new MP3FilePlayerWrapper(playerDataModel, file);
    }

	/** Contributed by ro0tf1sh: tags and length of a file, read once. Fails if the file cannot be read. */
	public static MP3CachedData readFile(CassettePlayerDataModel playerDataModel, File file) throws FileNotFoundException, IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
	{
		MP3FilePlayerWrapper wrapper = createFromFile(playerDataModel, file);
		MP3CachedData cachedData = wrapper.getKnownFile();

		if (cachedData == null || wrapper.isMissing())
			throw new IOException("Cannot read " + file);

		return cachedData;
	}

    public static MP3FilePlayerWrapper createNoise(CassettePlayerDataModel playerDataModel, int maxTotalFrame) throws IOException, JavaLayerException, CannotReadException, TagException, ReadOnlyFileException, InvalidAudioFrameException
    {
        try (InputStream is = MP3FilePlayerWrapper.class.getResourceAsStream("brownnoise.mp3"))
        {
            double frameTime = 0.026122448979591834;
            
            MP3FilePlayerWrapper mp3FilePlayer = new MP3FilePlayerWrapper(playerDataModel, null, is, frameTime);
    
            if (mp3FilePlayer.getTotalFrameCount() > maxTotalFrame)
                mp3FilePlayer.setTotalFrameCount(maxTotalFrame);
            
            return mp3FilePlayer;
        }
    }

	public String getArtist()
	{
		return this.getCachedData().artist;
	}

	public String getAlbum()
	{
		return this.getCachedData().album;
	}

	public String getYear()
	{
		return this.getCachedData().year;
	}

	public String getTitle()
	{
		return this.getCachedData().title;
	}

	public String getBitRate()
	{
		return this.getCachedData().bitrate;
	}

	public String getChannel()
	{
		return this.getCachedData().channels;
	}

	public boolean ffwd() throws JavaLayerException, IOException, InterruptedException
	{
		return this.getActualMP3FilePlayer().ffwd();
	}

	public boolean rwnd() throws IOException, InterruptedException
	{
		return this.getActualMP3FilePlayer().rwnd();
	}

	public boolean play() throws IOException, JavaLayerException
	{
		return this.getActualMP3FilePlayer().play();
	}

	public void stop() throws IOException, InterruptedException 
	{
		this.getActualMP3FilePlayer().stop();
	}

	public int getCurrentFrame() 
	{
		// Contributed by ro0tf1sh: do not open an unplayed track just to query its frame position
		if (this.actualMp3FilePlayer == null && this.cachedData != null)
			return this.cachedData.isCurrentFrameSet() ? this.cachedData.getCurrentFrame() : 0;

		return this.getActualMP3FilePlayer().getCurrentFrame();
	}

	public synchronized void setCurrentFrame(int frame) throws IOException, InterruptedException
	{
		this.getCachedData().setCurrentFrame(frame);
		
		if (this.actualMp3FilePlayer != null)
			this.actualMp3FilePlayer.setCurrentFrame(frame);
	}

	private synchronized void setTotalFrameCount(int maxTotalFrame)
	{
		this.getCachedData().setTotalFrameCount(maxTotalFrame);
		
		if (this.actualMp3FilePlayer != null)
			this.actualMp3FilePlayer.setTotalFrameCount(maxTotalFrame);
	}

	public int getTotalFrameCount() 
	{
		return this.getCachedData().getTotalFrameCount();
	}

	public double getTrackLength() 
	{
		return this.getCachedData().trackLength;
	}

	/** Contributed by ro0tf1sh: seconds per frame of this track (filler noise is MP3 at 44.1 kHz). */
	public double getFrameSeconds()
	{
		if (this.file == null)
			return 1152. / 44100;

		MP3CachedData data = this.getCachedData();
		int frames = data.getTotalFrameCount();

		return frames > 0 && data.trackLength > 0 ? data.trackLength / frames : 1152. / 44100;
	}

	public String getTrackLengthAsString()
	{
		return MP3FilePlayer.getTrackLengthAsString(this.getTrackLength());
	}

	/** Contributed by ro0tf1sh: the file is gone or cannot be read. */
	public boolean isMissing()
	{
		return this.file != null && this.getActualMP3FilePlayer() instanceof MissingTrackPlayer;
	}

	public MP3CachedData getKnownFile()
	{
		// Contributed by ro0tf1sh: read the file if nothing is cached yet
		return this.file != null ? this.getCachedData() : this.cachedData;
	}
}
