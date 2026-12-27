package iamd.cassetteplayer;

import java.util.Map;

/** Originally contributed by ro0tf1sh: the German texts, by their English wording. See {@link Texts}. */
final class TextsGerman
{
    private TextsGerman() { }

    static void fill(Map<String, String> m)
    {
        m.put("Find a track", "Titel suchen");
        m.put("Tip: Left-click on cassette to play it. Right-click for additional options", "Tipp: Linksklick auf eine Kassette spielt sie. Rechtsklick für weitere Möglichkeiten. Strg+F sucht einen Titel in allen Kassetten");
        m.put("Error: master volume adjustment is not available.", "Fehler: Die Lautstärke lässt sich hier nicht einstellen.");
        m.put("Tip: Right-click on tracks to change tracklist. Drag music files or playlists into tracklists to add new tracks.", "Tipp: Rechtsklick auf einen Titel ändert die Titelliste. Musikdateien oder Wiedergabelisten in eine Liste ziehen fügt Titel hinzu.");
        m.put("EJECT - Go to library", "EJECT - zurück ins Regal");
        m.put("Drag music files", "Musikdateien hierher ziehen,");
        m.put("to create a new cassette.", "um eine neue Kassette anzulegen.");
        m.put("Design:", "Bauart:");
        m.put("Case color:", "Gehäusefarbe:");
        m.put("Label color:", "Etikettfarbe:");
        m.put("Text color:", "Schriftfarbe:");
        m.put("Spool color:", "Spulenfarbe:");
        m.put("Header font:", "Schrift der Kopfzeile:");
        m.put("Text font:", "Schrift des Textes:");
        m.put("Side A", "Seite A");
        m.put("Side B", "Seite B");
        m.put("Return", "Zurück");
        m.put("Header line:", "Kopfzeile:");
        m.put("Body text:", "Text:");
        m.put("Move up", "Nach oben");
        m.put("Move down", "Nach unten");
        m.put("Remove", "Entfernen");
        m.put("Open file location...", "Ordner der Datei öffnen...");
        m.put("<HTML><U>Dismiss</U></HTML>", "<HTML><U>Ausblenden</U></HTML>");
        m.put("<HTML><U>Dismiss all</U></HTML>", "<HTML><U>Alle ausblenden</U></HTML>");
        m.put("Edit case design...", "Aussehen bearbeiten...");
        m.put("Edit content...", "Inhalt bearbeiten...");
        m.put("Delete", "Löschen");
        m.put("%d playlist entries are no music file on this computer and were left out:", "%d Einträge der Wiedergabeliste sind keine Musikdatei auf diesem Rechner und wurden ausgelassen:");
        m.put("Recording", "Aufnahme");
        m.put("The cassette library was changed by another program while this player was open.", "Die Kassetten-Bibliothek wurde von einem anderen Programm geändert, während dieser Player offen war.");
        m.put("It was left untouched. The changes made in this player were saved to:", "Sie blieb unangetastet. Die Änderungen aus diesem Player liegen in:");
        m.put("The cassette library could not be read.", "Die Kassetten-Bibliothek konnte nicht gelesen werden.");
        m.put("Before this player stores anything, the file is kept as a copy next to it.", "Bevor dieser Player etwas speichert, wird die Datei als Kopie daneben aufgehoben.");
        m.put("Tape machine", "Bandmaschine");
        m.put("Counter reset: sets the counter to 000 at this place of the tape", "Nulltaste: stellt das Zählwerk an dieser Bandstelle auf 000");
        m.put("Memory stop: rewinding stops where the counter reads 000", "Memory-Stopp: der Rücklauf hält, wo das Zählwerk 000 zeigt");
        m.put("Auto reverse off: the deck stops at the end of the side", "Auto-Reverse aus: das Deck hält am Ende der Seite");
        m.put("Auto reverse once: plays the other side, then stops", "Auto-Reverse einmal: spielt die andere Seite und hält dann");
        m.put("Auto reverse loop: turns at every end of the tape until you stop it", "Auto-Reverse Schleife: wendet an jedem Bandende, bis du stoppst");
        m.put("Track search back: winds to the start of this track, pressed again to the one before (Page Up)", "Titelsuche zurück: spult an den Anfang dieses Titels, noch einmal gedrückt zum Titel davor (Bild auf)");
        m.put("Track search forward: winds to the start of the next track and plays (Page Down)", "Titelsuche vor: spult zum Anfang des nächsten Titels und spielt (Bild ab)");
        m.put("Noises of the mechanism: motor while winding, the cassette door, the head turning", "Geräusche der Mechanik: Motor beim Spulen, Kassettenklappe, Wenden des Tonkopfs");
        m.put("Level: every track plays at the same loudness", "Pegel: jeder Titel spielt gleich laut");
        m.put("New tracks are measured once in the background", "Neue Titel werden einmal im Hintergrund gemessen");
        m.put("Still to measure: %d", "Noch zu messen: %d");
        m.put("Find: search a track in all cassettes (Ctrl+F)", "Suche: einen Titel in allen Kassetten finden (Strg+F)");
        m.put("The case of the cassette with the track list of both sides (key I)", "Die Hülle der Kassette mit der Titelliste beider Seiten (Taste I)");
        m.put("(off) Record: needs ffmpeg", "(aus) Aufnahme: braucht ffmpeg");
        m.put("(off) Record: put a cassette into the deck first", "(aus) Aufnahme: erst eine Kassette einlegen");
        m.put("Recording: press again (or stop) to end the take", "Aufnahme läuft: noch einmal drücken (oder Stopp) beendet sie");
        m.put("Record the microphone onto this side of the cassette, as a new track at its end", "Nimmt das Mikrofon auf diese Seite der Kassette auf, als neuen Titel an ihrem Ende");
        m.put("Record what the computer is playing onto this side of the cassette, as a new track at its end", "Nimmt auf, was der Rechner gerade spielt, auf diese Seite der Kassette, als neuen Titel an ihrem Ende");
        m.put("Source of a take: the microphone (the default input of the computer)", "Quelle der Aufnahme: das Mikrofon (der Standard-Eingang des Rechners)");
        m.put("Source of a take: what the computer is playing", "Quelle der Aufnahme: was der Rechner gerade spielt");
        m.put("Press to change", "Drücken wechselt");
        m.put("Tape machine not found (band-an and band-aus)", "Bandmaschine nicht gefunden (band-an und band-aus)");
        m.put("The player works without it", "Der Player läuft auch ohne sie");
        m.put("Other place: start with -Dcassette.tapemachine=<folder>", "Anderer Ort: mit -Dcassette.tapemachine=<Ordner> starten");
        m.put("Tape machine: working ...", "Bandmaschine: arbeitet ...");
        m.put("band-an did not switch the tape machine on (exit code %d)", "band-an hat die Bandmaschine nicht eingeschaltet (Rückgabewert %d)");
        m.put("band-aus did not switch the tape machine off (exit code %d)", "band-aus hat die Bandmaschine nicht ausgeschaltet (Rückgabewert %d)");
        m.put("band-an reported a problem (exit code %d)", "band-an meldet ein Problem (Rückgabewert %d)");
        m.put("band-aus reported a problem (exit code %d)", "band-aus meldet ein Problem (Rückgabewert %d)");
        m.put("Run it in a terminal to see what", "Im Terminal ausgeführt zeigt es, welches");
        m.put("band-aus did not switch the tape machine off, the sound was left as it is", "band-aus hat die Bandmaschine nicht ausgeschaltet, der Klang blieb, wie er ist");
        m.put("band-an did not switch the tape machine on again (exit code %d)", "band-an hat die Bandmaschine nicht wieder eingeschaltet (Rückgabewert %d)");
        m.put("Tape machine on: sends the sound through a tape simulation (also that of the other programs it takes care of)", "Bandmaschine an: schickt den Ton durch eine Band-Simulation (auch den der anderen Programme, um die sie sich kümmert)");
        m.put("Tape machine off: sends the sound through a tape simulation (also that of the other programs it takes care of)", "Bandmaschine aus: eingeschaltet schickt sie den Ton durch eine Band-Simulation (auch den der anderen Programme, um die sie sich kümmert)");
        m.put("Tape: the sound as the settings file of the tape machine says, the player changes nothing", "Band: der Klang, wie ihn die Einstellungsdatei der Bandmaschine vorgibt, der Player ändert nichts");
        m.put("Tape type I, normal: warm, saturates early, soft treble", "Bandsorte I, Normal: warm, sättigt früh, weiche Höhen");
        m.put("Tape type II, chrome: clearer, less saturation", "Bandsorte II, Chrom: klarer, weniger Sättigung");
        m.put("Tape type IV, metal: clearest, least saturation", "Bandsorte IV, Metall: am klarsten, am wenigsten Sättigung");
        m.put("A running tape machine restarts, a short gap in the sound", "Eine laufende Bandmaschine startet neu, kurze Lücke im Ton");
        m.put("Noise reduction: on takes the hiss of the tape away, off lets it hiss", "Rauschunterdrückung: an nimmt das Bandrauschen weg, aus lässt es rauschen");
        m.put("Works with tape type I, II or IV", "Wirkt bei Bandsorte I, II oder IV");
        m.put("Artist, title, album or cassette. Several words narrow the search.", "Künstler, Titel, Album oder Kassette. Mehrere Wörter grenzen die Suche ein.");
        m.put("More than %d tracks, the first %d are shown", "Mehr als %d Titel, die ersten %d werden gezeigt");
        m.put("End the recording first.", "Erst die Aufnahme beenden.");
        m.put("1 track", "1 Titel");
        m.put("Blank tape", "Leerband");
        m.put("Find missing files...", "Fehlende Dateien suchen...");
        m.put("Find missing files (%d)...", "Fehlende Dateien suchen (%d)...");
        m.put("Find missing files", "Fehlende Dateien suchen");
        m.put("Every file of every cassette is in its place", "Alle Dateien aller Kassetten sind an ihrem Platz");
        m.put("Look in a folder for music that was moved or converted, in all cassettes", "In einem Ordner nach Musik suchen, die verschoben oder umgewandelt wurde, für alle Kassetten");
        m.put("Folder to search for %d missing files (with its subfolders)", "Ordner, in dem %d fehlende Dateien gesucht werden (mit Unterordnern)");
        m.put("%d of %d missing files found, %d tracks put right.", "%d von %d fehlenden Dateien gefunden, %d Titel richtiggestellt.");
        m.put("%d names occur several times in this folder and were left alone, for example:", "%d Namen kommen in diesem Ordner mehrfach vor und wurden nicht angefasst, zum Beispiel:");
        m.put("%d tracks", "%d Titel");
        m.put("Export 3D OBJ...", "Als 3D-OBJ exportieren...");
        m.put("Exported 3D OBJ (with MTL & textures) to:\n%s\n\nOpen it now?", "3D-OBJ (mit MTL und Texturen) exportiert nach:\n%s\n\nJetzt öffnen?");
        m.put("Volume: drag the fader or scroll the mouse wheel", "Lautstärke: Regler ziehen oder am Mausrad drehen");
        m.put("Reset 3D view", "3D-Ansicht zurücksetzen");
    }
}
