package iamd.cassetteplayer.model;

import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;

public class CassettePlayerDataModel
{
    public interface Listener
    {
        public void onMasterGainChanged(int masterGainPercentage);
    }
    
    // Contributed by ro0tf1sh: audio threads add/remove listeners and read status/volume concurrently with EDT
    final private List<Listener> listeners = new CopyOnWriteArrayList<Listener>();

    public void addListener(Listener listener)
    {
        this.listeners.add(listener);
    }

    public void removeListener(Listener listener)
    {
        this.listeners.remove(listener);
    }
    
    public enum Status
    {
        MENU,
    	STOP,
        RWND, 
        PLAY, 
        FFWD;
    }
    
    private volatile Status status;
    
    private volatile int masterGainPercentage = 75;

    public Status getStatus()
    {
        return this.status;
    }

    public void setStatus(Status status)
    {
        this.status = status;
    }

    public int getMasterGain()
    {
        return this.masterGainPercentage;
    }

    public boolean setMasterGain(int value)
    {
        if (this.masterGainPercentage == -1)
            return false;

        if (value != -1)
            value = Math.max(0, Math.min(100, value));
        
        if (this.masterGainPercentage != value)
        {
            this.masterGainPercentage = value;
            
            for (Listener listener : this.listeners)
                listener.onMasterGainChanged(this.masterGainPercentage);
        }
        
        return true;
    }
}
