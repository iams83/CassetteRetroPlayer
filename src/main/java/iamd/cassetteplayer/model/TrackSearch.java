package iamd.cassetteplayer.model;

import java.text.Normalizer;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

import iamd.cassetteplayer.Cassette;
import iamd.cassetteplayer.CassetteSide;
import iamd.cassetteplayer.audio.MP3FilePlayerWrapper;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * Finds a track in all cassettes of the library.
 *
 * Every word of the query has to occur somewhere in artist, title, album, file name or the name of the
 * cassette. Case and accents do not matter ("bjork" finds "Björk"). Nothing is read from disk: the search
 * uses what the library already knows.
 */
final public class TrackSearch
{
    static public class Hit
    {
        final public Cassette cassette;
        /** Place of the cassette in the library. */
        final public int cassetteIndex;
        final public Cassette.Side side;
        /** Place of the track on its side, blank tape counted. */
        final public int trackIndex;
        final public String artist, title, cassetteName;
        /** Where the track starts on its side. */
        final public double startSeconds;

        Hit(Cassette cassette, int cassetteIndex, Cassette.Side side, int trackIndex, String artist, String title, String cassetteName, double startSeconds)
        {
            this.cassette = cassette;
            this.cassetteIndex = cassetteIndex;
            this.side = side;
            this.trackIndex = trackIndex;
            this.artist = artist;
            this.title = title;
            this.cassetteName = cassetteName;
            this.startSeconds = startSeconds;
        }

        /** One line for a list: what it is and where it lies. */
        public String getTrackText()
        {
            return this.artist.isEmpty() ? this.title : this.artist + " - " + this.title;
        }

        public String getPlaceText()
        {
            int seconds = (int) Math.floor(this.startSeconds + 1e-6);

            return this.cassetteName + "  \u00b7  " + this.side.name() + "  \u00b7  " + String.format("%02d:%02d", seconds / 60, seconds % 60);
        }

        @Override
        public String toString()
        {
            return getTrackText() + "   [" + getPlaceText() + "]";
        }
    }

    private TrackSearch() { }

    /** Lower case, accents removed: the form in which query and tracks are compared. */
    static public String fold(String text)
    {
        if (text == null)
            return "";

        return Normalizer.normalize(text, Normalizer.Form.NFD).replaceAll("\\p{M}+", "").toLowerCase(Locale.ROOT).replace("\u00df", "ss");
    }

    static private String clean(String text)
    {
        return text == null ? "" : text.trim();
    }

    /** The name of a cassette as its label says, side A before side B. */
    static public String getName(Cassette cassette)
    {
        for (Cassette.Side side : Cassette.Side.values())
        {
            String header = clean(cassette.getCassetteSide(side).getHeaderLine());

            if (!header.isEmpty())
                return header;
        }

        return "";
    }

    /** All tracks that contain every word of the query, in the order of the library. Empty for an empty query. */
    static public List<Hit> find(Cassette[] cassettes, String query, int limit)
    {
        List<Hit> hits = new ArrayList<Hit>();
        List<String> words = new ArrayList<String>();

        for (String word : fold(query).trim().split("\\s+"))
        {
            if (!word.isEmpty())
                words.add(word);
        }

        if (words.isEmpty())
            return hits;

        for (int c = 0; c < cassettes.length; c ++)
        {
            Cassette cassette = cassettes[c];
            String name = getName(cassette);

            for (Cassette.Side sideName : Cassette.Side.values())
            {
                CassetteSide side = cassette.getCassetteSide(sideName);
                List<MP3FilePlayerWrapper> tracks = side.getAudioPlayers();
                double start = 0;

                for (int i = 0; i < tracks.size(); i ++)
                {
                    MP3FilePlayerWrapper track = tracks.get(i);
                    double length = track.getTotalFrameCount() * track.getFrameSeconds();

                    if (track.file != null)
                    {
                        String fileName = track.file.getName();
                        int dot = fileName.lastIndexOf('.');
                        String plainName = dot > 0 ? fileName.substring(0, dot) : fileName;
                        String artist = clean(track.getArtist()), title = clean(track.getTitle());
                        String all = fold(artist + " " + title + " " + clean(track.getAlbum()) + " " + plainName + " " + name);
                        boolean match = true;

                        for (String word : words)
                        {
                            if (!all.contains(word))
                            {
                                match = false;
                                break;
                            }
                        }

                        if (match)
                        {
                            hits.add(new Hit(cassette, c, sideName, i, title.isEmpty() ? "" : artist, title.isEmpty() ? plainName : title, name, start));

                            if (hits.size() >= limit)
                                return hits;
                        }
                    }

                    start += length;
                }
            }
        }

        return hits;
    }
}
