/*
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 * Licensed under the Apache License, Version 2.0.
 */
package iamd.cassetteplayer.audio;

import javax.sound.sampled.FloatControl;

/** The volume slider of the player on a line of the sound card. */
final public class MasterGain
{
    private MasterGain()
    {
    }

    /** Sets the control to a place between its lowest and highest value, 0..100 as the slider shows it. */
    static public void set(FloatControl control, int percentage)
    {
        control.setValue(control.getMinimum() + (control.getMaximum() - control.getMinimum()) * Math.max(0, Math.min(100, percentage)) / 100);
    }
}
