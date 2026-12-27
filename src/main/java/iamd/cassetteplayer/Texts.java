package iamd.cassetteplayer;

import java.util.HashMap;
import java.util.Locale;
import java.util.Map;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The language of menus, tips and messages.
 *
 * The program is written in English. On a German system every text is looked up here by its English wording
 * and shown in German; a text without an entry stays English, so nothing can go missing. The lettering of
 * the front panel (COUNTER, REC, DOLBY NR ...) stays as on a real deck.
 *
 *   -Dcassette.language=en   English on a German system (the test benches use it)
 *   -Dcassette.language=de   German on any system
 */
final public class Texts
{
    static final private Map<String, String> GERMAN = new HashMap<String, String>();
    static final private boolean german;

    static
    {
        String language = System.getProperty("cassette.language", Locale.getDefault().getLanguage());

        german = "de".equalsIgnoreCase(language.trim());

        TextsGerman.fill(GERMAN);
    }

    private Texts() { }

    static public boolean isGerman() { return german; }

    /** The text in the language of the user. With arguments it is a format as for String.format. */
    static public String t(String english, Object... arguments)
    {
        String text = german ? GERMAN.getOrDefault(english, english) : english;

        return arguments.length == 0 ? text : String.format(text, arguments);
    }

    /**
     * A text made of several sentences, some of them with numbers that change (the tips of the deck keys):
     * every sentence is looked up by itself, a number in it stands for %d. What has no entry stays English.
     */
    static public String sentences(String english)
    {
        return german ? toGerman(english) : english;
    }

    /** The German of a text of several sentences, whatever the language of the user is. */
    static public String toGerman(String english)
    {
        if (english == null)
            return null;

        if (GERMAN.containsKey(english))
            return GERMAN.get(english);

        StringBuilder text = new StringBuilder();

        for (String sentence : english.split("(?<=\\.) "))
        {
            boolean stop = sentence.endsWith(".") && !sentence.endsWith("...");
            String plain = stop ? sentence.substring(0, sentence.length() - 1) : sentence;
            String translated = GERMAN.get(plain);

            if (translated == null)
            {
                java.util.regex.Matcher numbers = java.util.regex.Pattern.compile("[0-9]+").matcher(plain);
                java.util.List<Object> found = new java.util.ArrayList<Object>();

                while (numbers.find())
                    found.add(Long.valueOf(numbers.group()));

                String pattern = GERMAN.get(plain.replaceAll("[0-9]+", "%d"));

                translated = pattern != null && !found.isEmpty() ? String.format(pattern, found.toArray()) : plain;
            }

            if (text.length() > 0)
                text.append(' ');

            text.append(translated).append(stop ? "." : "");
        }

        return text.toString();
    }

    /** For tests: every English text that has a German one. */
    static public Map<String, String> getGerman() { return java.util.Collections.unmodifiableMap(GERMAN); }
}
