package iamd.cassetteplayer.model;

import java.util.prefs.Preferences;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The switches of the deck. They are remembered between sessions.
 */
public class DeckSettings
{
    public enum AutoReverse
    {
        /** Stop at the end of the side. */
        OFF,
        /** Play the other side once, then stop. */
        ONCE,
        /** Turn at every end until someone presses stop. */
        LOOP
    }

    public enum TapeType
    {
        /** The sound of the tape machine as its own settings file says. The player changes nothing. */
        CONF,
        /** Type I, normal (ferric). */
        I,
        /** Type II, chrome. */
        II,
        /** Type IV, metal. */
        IV
    }

    final private Preferences preferences = Preferences.userNodeForPackage(DeckSettings.class);

    private AutoReverse autoReverse = read(AutoReverse.class, "autoReverse", AutoReverse.OFF);
    private TapeType tapeType = read(TapeType.class, "tapeType", TapeType.CONF);
    private boolean sounds = preferences.getBoolean("mechanicSounds", true);
    private boolean dolby = preferences.getBoolean("dolby", true);
    private boolean levelling = preferences.getBoolean("levelling", true);
    private boolean memoryStop = preferences.getBoolean("memoryStop", false);
    private boolean microphone = preferences.getBoolean("recordMicrophone", false);

    private <E extends Enum<E>> E read(Class<E> type, String key, E fallback)
    {
        try
        {
            return Enum.valueOf(type, this.preferences.get(key, fallback.name()));
        }
        catch (IllegalArgumentException e)
        {
            return fallback;
        }
    }

    public AutoReverse getAutoReverse() { return this.autoReverse; }
    public TapeType getTapeType()       { return this.tapeType; }
    public boolean isSounds()           { return this.sounds; }
    public boolean isDolby()            { return this.dolby; }
    /** The same loudness from track to track. */
    public boolean isLevelling()        { return this.levelling; }
    /** Rewinding stops where the counter reads 000. */
    public boolean isMemoryStop()       { return this.memoryStop; }
    /** A take records the microphone (the default input) instead of what the computer plays. */
    public boolean isMicrophone()       { return this.microphone; }

    public void setLevelling(boolean levelling)
    {
        this.levelling = levelling;
        this.preferences.putBoolean("levelling", levelling);
    }

    public void setMemoryStop(boolean memoryStop)
    {
        this.memoryStop = memoryStop;
        this.preferences.putBoolean("memoryStop", memoryStop);
    }

    public void setMicrophone(boolean microphone)
    {
        this.microphone = microphone;
        this.preferences.putBoolean("recordMicrophone", microphone);
    }

    public void setAutoReverse(AutoReverse autoReverse)
    {
        this.autoReverse = autoReverse;
        this.preferences.put("autoReverse", autoReverse.name());
    }

    public void setTapeType(TapeType tapeType)
    {
        this.tapeType = tapeType;
        this.preferences.put("tapeType", tapeType.name());
    }

    public void setSounds(boolean sounds)
    {
        this.sounds = sounds;
        this.preferences.putBoolean("mechanicSounds", sounds);
    }

    public void setDolby(boolean dolby)
    {
        this.dolby = dolby;
        this.preferences.putBoolean("dolby", dolby);
    }
}
