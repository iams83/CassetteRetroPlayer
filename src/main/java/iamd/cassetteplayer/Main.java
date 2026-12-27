package iamd.cassetteplayer;

import java.awt.Dimension;
import java.awt.event.ActionEvent;
import java.awt.event.ActionListener;
import java.awt.event.KeyAdapter;
import java.awt.event.KeyEvent;
import java.awt.event.MouseEvent;
import java.awt.event.WindowAdapter;
import java.awt.event.WindowEvent;
import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.logging.Level;
import java.util.logging.Logger;

import javax.swing.JFrame;
import javax.swing.JMenuItem;
import javax.swing.JOptionPane;
import javax.swing.JPopupMenu;
import javax.swing.JToggleButton;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.UIManager;
import javax.swing.UnsupportedLookAndFeelException;
import javax.swing.event.ChangeEvent;
import javax.swing.event.ChangeListener;

import org.jaudiotagger.audio.exceptions.CannotReadException;
import org.jaudiotagger.audio.exceptions.InvalidAudioFrameException;
import org.jaudiotagger.audio.exceptions.ReadOnlyFileException;
import org.jaudiotagger.tag.TagException;

import iamd.cassetteplayer.audio.AudioFormats;
import iamd.cassetteplayer.audio.Loudness;
import iamd.cassetteplayer.audio.MechanicSounds;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel.Status;
import iamd.cassetteplayer.model.DeckSettings;
import iamd.cassetteplayer.model.Relocator;
import iamd.cassetteplayer.model.TrackSearch;
import iamd.cassetteplayer.serialize.CassetteLibrarySerialization;
import iamd.cassetteplayer.ui.CassetteContentEditorWidget;
import iamd.cassetteplayer.ui.CassetteDesignEditorWidget;
import iamd.cassetteplayer.ui.CassettePlayerButtonWidget;
import iamd.cassetteplayer.ui.CassettePlayerWidget;
import iamd.cassetteplayer.ui.CustomJToggleButton;
import iamd.cassetteplayer.ui.DeckPanel;
import iamd.cassetteplayer.ui.MainWindow;
import iamd.cassetteplayer.ui.MainWindow.CardPanel;
import iamd.cassetteplayer.ui.SearchDialog;
import iamd.ui.ErrorMessage;
import javazoom.jl.decoder.JavaLayerException;
import net.iharder.dnd.FileDrop;

public class Main
{
    private static final String VERSION = "0.1.2";

    /** Strong reference so java.util.logging does not GC and reset the log level. */
    private static final Logger JAUDIOTAGGER_LOGGER = Logger.getLogger("org.jaudiotagger");

    /** Contributed by ro0tf1sh: a take has ended; puts the file on the cassette as the last track of the side. */
    static void recordingEnded(MainWindow main, CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel,
            Cassette cassette, Cassette.Side side, File file, String error)
    {
        if (file != null)
        {
            try
            {
                CassetteSide[] sides = { cassette.getCassetteSide(Cassette.Side.A), cassette.getCassetteSide(Cassette.Side.B) };
                String[] headers = { sides[0].getHeaderLine(), sides[1].getHeaderLine() };
                String[] bodies = { sides[0].getBodyText(), sides[1].getBodyText() };

                cassette.stop();
                cassette.addTracks(side, new File[] { file });

                CassetteSide recorded = cassette.getCassetteSide(side);
                ArrayList<iamd.cassetteplayer.audio.MP3FilePlayerWrapper> tracks = recorded.getAudioPlayersWithNoNoise();
                String title = tracks.get(tracks.size() - 1).getTitle();

                for (int i = 0; i < 2; i ++)
                {
                    String body = bodies[i];

                    if (sides[i] == recorded && title != null)
                        body = body == null || body.isEmpty() ? title : body + " - " + title;

                    sides[i].setPrintedText(headers[i], body);
                }

                if (cassette.getCurrentSide() == side)
                    cassette.setCurrentFrame(recorded.getTrackStartFrame(tracks.size() - 1) + 1);

                cassette.invalidateCache();
                CassetteLibrarySerialization.save(libraryDataModel);
            }
            catch (IOException | JavaLayerException | InterruptedException | CannotReadException | TagException | ReadOnlyFileException | InvalidAudioFrameException | RuntimeException e)
            {
                error = "The recording is stored in " + file + ", but could not be put on the cassette: " + e;
            }
        }

        main.lastRecordingError = error;
        main.repaint();

        if (error != null)
        {
            System.err.println("Recording: " + error);

            if (!java.awt.GraphicsEnvironment.isHeadless())
                JOptionPane.showMessageDialog(main, error, Texts.t("Recording"), JOptionPane.WARNING_MESSAGE);
        }
    }

    /**
     * Contributed by ro0tf1sh: connects the window, the transport and the deck.
     */
    static public FileDrop.Listener wire(final MainWindow main, final CassetteLibraryDataModel libraryDataModel, final CassettePlayerDataModel playerDataModel)
    {
        final MechanicSounds sounds = main.mechanicSounds;

        // Contributed by ro0tf1sh: noises of the mechanism, track search and auto reverse
        sounds.setEnabled(main.deckSettings.isSounds());
        main.playerButtonWidget.setClickEnabled(main.deckSettings.isSounds());
        Loudness.setEnabled(main.deckSettings.isLevelling());
        main.recorder.setMicrophone(main.deckSettings.isMicrophone());

        /** Frame the track search winds to, -1 while nobody searches. */
        final int[] searchTarget = { -1 };
        /** How often the deck has turned the tape by itself since play was pressed. */
        final int[] reversals = { 0 };

        playerDataModel.addListener(new CassettePlayerDataModel.Listener()
        {
            @Override
            public void onMasterGainChanged(int masterGainPercentage)
            {
                sounds.setMasterGain(masterGainPercentage);
            }
        });

        FileDrop.Listener fileDropListener = new FileDrop.Listener()
        {
            @Override
            public void filesDropped(File[] audioFiles)
            {
                try
                {
                    playerDataModel.setStatus(CassettePlayerDataModel.Status.STOP);

                    Cassette currentCassette = libraryDataModel.getCurrentCassette();

                    if (currentCassette != null)
                    {
                        main.playerButtonWidget.playClick();
                        currentCassette.stop();
                    }

                    ArrayList<File> audioFileList = new ArrayList<File>();

                    // Contributed by ro0tf1sh: playlists become cassettes of their own, a pair "... A" / "... B"
                    // becomes one cassette with both sides. Everything else dropped together becomes one cassette.
                    ArrayList<String> skipped = new ArrayList<String>();
                    HashSet<File> donePlaylists = new HashSet<File>();

                    for (File file : audioFiles)
                    {
                        if (!file.isFile() || !AudioFormats.isPlaylist(file) || !donePlaylists.add(file.getAbsoluteFile()))
                            continue;

                        File other = AudioFormats.getOtherSide(file);

                        if (other != null)
                        {
                            donePlaylists.add(other.getAbsoluteFile());

                            boolean isSideA = file.getName().compareTo(other.getName()) < 0;

                            libraryDataModel.addCassette(Cassette.createFromSides(playerDataModel, AudioFormats.getCassetteName(file),
                                    AudioFormats.readPlaylist(isSideA ? file : other, skipped),
                                    AudioFormats.readPlaylist(isSideA ? other : file, skipped)));
                        }
                        else
                        {
                            List<File> tracks = AudioFormats.readPlaylist(file, skipped);

                            if (!tracks.isEmpty())
                            {
                                Cassette cassette = new Cassette(playerDataModel, tracks.toArray(new File[0]));

                                cassette.getCassetteSide(Cassette.Side.A).setHeaderLine(AudioFormats.getCassetteName(file));
                                cassette.getCassetteSide(Cassette.Side.B).setHeaderLine(AudioFormats.getCassetteName(file));

                                libraryDataModel.addCassette(cassette);
                            }
                        }
                    }

                    for (File file : audioFiles)
                        this.processDroppedFile(audioFileList, file);

                    if (!audioFileList.isEmpty())
                        libraryDataModel.addCassette(new Cassette(playerDataModel, audioFileList.toArray(new File[0])));

                    if (!skipped.isEmpty())
                    {
                        JOptionPane.showMessageDialog(main, Texts.t("%d playlist entries are no music file on this computer and were left out:", skipped.size()) + "\n"
                                + String.join("\n", skipped.subList(0, Math.min(10, skipped.size()))) + (skipped.size() > 10 ? "\n..." : ""),
                                "Cassette Retro Player", JOptionPane.WARNING_MESSAGE);
                    }
                }
                catch (IOException | InterruptedException | JavaLayerException | CannotReadException | TagException | ReadOnlyFileException | InvalidAudioFrameException e1)
                {
                    ErrorMessage.showErrorMessage(e1);
                }
            }

            private void processDroppedFile(ArrayList<File> audioFileList, File file)
            {
                if (file.isDirectory())
                {
                    for (File subFile : file.listFiles())
                        processDroppedFile(audioFileList, subFile);
                }
                else
                {
                    if (AudioFormats.isAudio(file))
                        audioFileList.add(file);
                }
            }
        };

        if (!java.awt.GraphicsEnvironment.isHeadless())
            new FileDrop(main.libraryWidget, fileDropListener);

        libraryDataModel.addListener(new CassetteLibraryDataModel.Listener()
        {
            @Override
            public void onCasseteListUpdated()
            {
                // Do nothing
            }

            @Override
            public void onCasseteClicked(MouseEvent e, Cassette cassette)
            {
                if (e != null && e.isPopupTrigger())
                {
                    JPopupMenu menu = new JPopupMenu();

                    JMenuItem editDesignMenuItem = new JMenuItem(Texts.t("Edit case design..."));
                    JMenuItem editContentMenuItem = new JMenuItem(Texts.t("Edit content..."));
                    JMenuItem deleteMenuItem = new JMenuItem(Texts.t("Delete"));

                    menu.add(editDesignMenuItem);

                    editDesignMenuItem.addActionListener(new ActionListener()
                    {
                        @Override
                        public void actionPerformed(ActionEvent e)
                        {
                            main.designEditorWidget.setCassette(cassette);

                            main.selectPanel(CardPanel.DESIGN_EDITOR);
                        }
                    });

                    menu.add(editContentMenuItem);

                    editContentMenuItem.addActionListener(new ActionListener()
                    {
                        @Override
                        public void actionPerformed(ActionEvent e)
                        {
                            main.contentEditorWidget.setCassette(cassette);

                            main.selectPanel(CardPanel.CONTENT_EDITOR);
                        }
                    });

                    menu.add(deleteMenuItem);

                    deleteMenuItem.addActionListener(new ActionListener()
                    {
                        @Override
                        public void actionPerformed(ActionEvent e)
                        {
                            libraryDataModel.removeCassette(cassette);
                        }
                    });

                    // Contributed by ro0tf1sh: find music files that were moved or converted
                    final int missing = Relocator.getMissing(libraryDataModel.getCassettes()).size();
                    JMenuItem findMissingMenuItem = new JMenuItem(missing == 0 ? Texts.t("Find missing files...") : Texts.t("Find missing files (%d)...", missing));

                    findMissingMenuItem.setEnabled(missing > 0);
                    findMissingMenuItem.setToolTipText(missing == 0 ? Texts.t("Every file of every cassette is in its place") : Texts.t("Look in a folder for music that was moved or converted, in all cassettes"));
                    menu.addSeparator();
                    menu.add(findMissingMenuItem);

                    findMissingMenuItem.addActionListener(new ActionListener()
                    {
                        @Override
                        public void actionPerformed(ActionEvent e)
                        {
                            findMissingFiles(main, libraryDataModel);
                        }
                    });

                    menu.show(e.getComponent(), e.getX(), e.getY());
                }
                else
                {
                    playerDataModel.setStatus(Status.STOP);

                    sounds.play(MechanicSounds.Sound.INSERT);

                    // Contributed by ro0tf1sh: measure tracks of the active cassette first
                    measureLoudness(libraryDataModel, cassette);

                    main.playerWidget.setCassete(cassette);

                    if (!playerDataModel.setMasterGain(main.playerWidget.masterGainWidget.slider.getValue()))
                    {
                        main.playerWidget.masterGainWidget.slider.setValue(100);

                        main.masterVolumeError.setVisible(true);
                    }

                    main.selectPanel(CardPanel.PLAYER);
                }
            }
        });

        Timer rewinder = new Timer(30, new ActionListener()
        {
            @Override
            public void actionPerformed(ActionEvent e)
            {
                try
                {
                    Cassette currentCassette = libraryDataModel.getCurrentCassette();

                    if (currentCassette == null)
                        return;

                    boolean found = false;

                    if (playerDataModel.getStatus() == CassettePlayerDataModel.Status.FFWD)
                    {
                        for (int i = 0; i < 20; i ++)
                        {
                            if (!currentCassette.ffwd())
                            {
                                if (i != 0)
                                    main.playerButtonWidget.playClick();
                                break;
                            }

                            if (searchTarget[0] >= 0 && currentCassette.getCurrentFrame() >= searchTarget[0])
                            {
                                found = true;
                                break;
                            }
                        }
                    }
                    else if (playerDataModel.getStatus() == CassettePlayerDataModel.Status.RWND)
                    {
                        // Contributed by ro0tf1sh: memory stop (only when rewinding from past 000, not during track search)
                        boolean memory = main.deckSettings.isMemoryStop() && searchTarget[0] < 0 && main.deckPanel.getCounterUnwrapped() > 0;

                        for (int i = 0; i < 20; i ++)
                        {
                            if (!currentCassette.rwnd())
                            {
                                if (i != 0)
                                    main.playerButtonWidget.playClick();
                                break;
                            }

                            if (memory && main.deckPanel.getCounterUnwrapped() <= 0)
                            {
                                main.playerButtonWidget.doClick(Status.STOP);
                                break;
                            }

                            if (searchTarget[0] >= 0 && currentCassette.getCurrentFrame() <= searchTarget[0])
                            {
                                found = true;
                                break;
                            }
                        }
                    }

                    Status status = playerDataModel.getStatus();

                    sounds.setWinding(!found && (status == Status.FFWD || status == Status.RWND));

                    // Contributed by ro0tf1sh: track search arrived at target -> start playback
                    if (found)
                    {
                        searchTarget[0] = -1;

                        main.playerButtonWidget.doClick(Status.PLAY);
                    }
                }
                catch (JavaLayerException | IOException | InterruptedException e1)
                {
                    ErrorMessage.showErrorMessage(e1);
                }
            }
        })
        {
            @Override
            public void stop()
            {
                super.stop();

                sounds.setWinding(false);
            }
        };

        main.playerWidget.addListener(new CassettePlayerWidget.Listener()
        {
            @Override
            public void autoStop()
            {
                Cassette cassette = libraryDataModel.getCurrentCassette();
                DeckSettings.AutoReverse autoReverse = main.deckSettings.getAutoReverse();

                searchTarget[0] = -1;

                // Contributed by ro0tf1sh: auto reverse (only at end of tape while playing, never after winding)
                if (cassette != null && playerDataModel.getStatus() == Status.PLAY
                        && cassette.getTotalFrameCount() > 0 && cassette.getCurrentFrame() >= cassette.getTotalFrameCount()
                        && (autoReverse == DeckSettings.AutoReverse.LOOP || (autoReverse == DeckSettings.AutoReverse.ONCE && reversals[0] < 1)))
                {
                    reversals[0] ++;

                    try
                    {
                        Cassette.Side outgoingSide = cassette.getCurrentSide();

                        cassette.stop();
                        cassette.reverse();

                        sounds.play(MechanicSounds.Sound.REVERSE);

                        // Flip in true 3D, then start playing the other side (stopping if nothing playable)
                        main.playerWidget.startFlip(cassette, outgoingSide, () ->
                        {
                            try
                            {
                                if (playerDataModel.getStatus() == Status.PLAY && !cassette.play())
                                {
                                    sounds.play(MechanicSounds.Sound.AUTO_STOP);
                                    main.playerButtonWidget.playClick();
                                    playerDataModel.setStatus(Status.STOP);
                                    main.playerButtonWidget.popAllButtons();
                                }
                            }
                            catch (IOException | JavaLayerException e1)
                            {
                                ErrorMessage.showErrorMessage(e1);
                            }
                        });
                        return;
                    }
                    catch (IOException | InterruptedException e1)
                    {
                        ErrorMessage.showErrorMessage(e1);
                    }
                }

                sounds.play(MechanicSounds.Sound.AUTO_STOP);

                main.playerButtonWidget.playClick();

                playerDataModel.setStatus(Status.STOP);

                main.playerButtonWidget.popAllButtons();
            }

            @Override
            public void onCassetteClicked(MouseEvent e)
            {
                if (e.isPopupTrigger())
                {
                    JPopupMenu menu = new JPopupMenu();

                    JMenuItem editDesignMenuItem = new JMenuItem(Texts.t("Edit case design..."));

                    menu.add(editDesignMenuItem);

                    editDesignMenuItem.addActionListener(new ActionListener()
                    {
                        @Override
                        public void actionPerformed(ActionEvent e)
                        {
                            main.designEditorWidget.setCassette(libraryDataModel.getCurrentCassette());

                            main.selectPanel(CardPanel.DESIGN_EDITOR);
                        }
                    });

                    menu.show(e.getComponent(), e.getX(), e.getY());
                }
            }
        });

        main.playerWidget.masterGainWidget.slider.addChangeListener(new ChangeListener()
        {
            @Override
            public void stateChanged(ChangeEvent e)
            {
                if (!playerDataModel.setMasterGain(main.playerWidget.masterGainWidget.slider.getValue()))
                {
                    main.playerWidget.masterGainWidget.slider.setValue(100);

                    main.masterVolumeError.setVisible(true);
                }
            }
        });

        main.playerButtonWidget.addListener(new CassettePlayerButtonWidget.Listener()
        {
            @Override
            public void onButtonClicked(Status status)
            {
                // Contributed by ro0tf1sh: while a take runs, every transport key only ends the take
                if (main.recorder.isRecording())
                {
                    main.recorder.stop();
                    SwingUtilities.invokeLater(() -> main.playerButtonWidget.popAllButtons());
                    return;
                }

                // Contributed by ro0tf1sh: any transport key ends track search; play resets auto-reverse cycle
                searchTarget[0] = -1;

                if (status == Status.PLAY)
                    reversals[0] = 0;

                try
                {
                    if (!main.playerButtonWidget.isPaused())
                    {
                        Cassette currentCassette = libraryDataModel.getCurrentCassette();

                        playerDataModel.setStatus(status);

                        if (status == CassettePlayerDataModel.Status.PLAY)
                            currentCassette.play();
                        else
                            currentCassette.stop();

                        if (status == CassettePlayerDataModel.Status.RWND || status == CassettePlayerDataModel.Status.FFWD)
                            rewinder.start();
                        else
                            rewinder.stop();
                    }

                    if (status == CassettePlayerDataModel.Status.STOP)
                    {
                        SwingUtilities.invokeLater(new Runnable()
                        {
                            @Override
                            public void run()
                            {
                                main.playerButtonWidget.popAllButtons();
                            }
                        });
                    }
                }
                catch (IOException | JavaLayerException | InterruptedException e1)
                {
                    ErrorMessage.showErrorMessage(e1);
                }
            }

            @Override
            public void onPauseClicked()
            {
                if (main.recorder.isRecording())
                {
                    main.recorder.stop();
                    SwingUtilities.invokeLater(() -> main.playerButtonWidget.popAllButtons());
                    return;
                }

                try
                {
                    Cassette currentCassette = libraryDataModel.getCurrentCassette();

                    searchTarget[0] = -1;

                    if (playerDataModel.getStatus() == Status.STOP)
                    {
                        JToggleButton button = main.playerButtonWidget.getPressedButton();

                        main.playerButtonWidget.popAllButtons();

                        if (button != null)
                            button.doClick();
                    }
                    else
                    {
                        playerDataModel.setStatus(Status.STOP);

                        currentCassette.stop();

                        rewinder.stop();
                    }
                }
                catch (IOException | InterruptedException e1)
                {
                    ErrorMessage.showErrorMessage(e1);
                }
            }

            @Override
            public void onEjectClicked()
            {
                main.recorder.stop();

                try
                {
                    Cassette currentCassette = libraryDataModel.getCurrentCassette();

                    playerDataModel.setStatus(Status.MENU);

                    searchTarget[0] = -1;
                    sounds.play(MechanicSounds.Sound.EJECT);
                    main.playerWidget.setCaseShown(false);

                    currentCassette.stop();

                    rewinder.stop();

                    SwingUtilities.invokeLater(new Runnable()
                    {
                        @Override
                        public void run()
                        {
                            main.playerButtonWidget.popAllButtons();
                        }
                    });

                    main.playerWidget.setCassete(null);

                    main.selectPanel(CardPanel.LIBRARY);
                }
                catch (IOException | InterruptedException e1)
                {
                    ErrorMessage.showErrorMessage(e1);
                }
            }

            @Override
            public void onReverseClicked()
            {
                if (main.recorder.isRecording())
                {
                    main.recorder.stop();
                    SwingUtilities.invokeLater(() -> main.playerButtonWidget.popAllButtons());
                    return;
                }

                try
                {
                    Cassette currentCassette = libraryDataModel.getCurrentCassette();

                    playerDataModel.setStatus(Status.STOP);

                    currentCassette.stop();

                    rewinder.stop();

                    SwingUtilities.invokeLater(new Runnable()
                    {
                        @Override
                        public void run()
                        {
                            main.playerButtonWidget.popAllButtons();
                        }
                    });

                    Cassette.Side outgoingSide = currentCassette.getCurrentSide();

                    currentCassette.reverse();

                    searchTarget[0] = -1;
                    sounds.play(MechanicSounds.Sound.REVERSE);

                    main.playerWidget.startFlip(currentCassette, outgoingSide, null);
                }
                catch (IOException | InterruptedException e1)
                {
                    ErrorMessage.showErrorMessage(e1);
                }
            }
        });

        main.deckPanel.addListener(new DeckPanel.Listener()
        {
            @Override
            public void onSearchTrack(int direction)
            {
                Cassette cassette = libraryDataModel.getCurrentCassette();

                if (cassette == null)
                    return;

                if (main.recorder.isRecording())
                {
                    main.recorder.stop();
                    return;
                }

                CassetteSide side = cassette.getCurrentCassetteSide();
                int frame = cassette.getCurrentFrame();
                int index = side.getTrackIndexAt(frame);
                int target;

                if (direction > 0)
                {
                    // Nothing to find behind the last piece of music
                    if (index + 1 >= side.getAudioPlayers().size() || side.getAudioPlayers().get(index + 1).file == null)
                        return;

                    target = side.getTrackStartFrame(index + 1);
                }
                else
                {
                    int start = side.getTrackStartFrame(index);
                    double secondsIntoTrack = (frame - start) * side.getAudioPlayers().get(index).getFrameSeconds();

                    // First back to the start of this track, from there to the one before
                    target = secondsIntoTrack > 3 || index == 0 ? start : side.getTrackStartFrame(index - 1);
                }

                if (main.playerButtonWidget.isPaused())
                    main.playerButtonWidget.togglePause();

                if (target == frame)
                {
                    main.playerButtonWidget.doClick(Status.PLAY);
                    return;
                }

                main.playerButtonWidget.doClick(target > frame ? Status.FFWD : Status.RWND);

                // After the click: every transport key clears the target
                searchTarget[0] = target;
            }

            @Override
            public void onSettingsChanged()
            {
                sounds.setEnabled(main.deckSettings.isSounds());
                main.playerButtonWidget.setClickEnabled(main.deckSettings.isSounds());
                Loudness.setEnabled(main.deckSettings.isLevelling());
                main.recorder.setMicrophone(main.deckSettings.isMicrophone());
                measureLoudness(libraryDataModel, libraryDataModel.getCurrentCassette());
                measureLoudness(libraryDataModel, null);
            }

            @Override
            public void onKeyPressed()
            {
                main.playerButtonWidget.playClick();
            }

            @Override
            public void onFindKey()
            {
                find(main, libraryDataModel, playerDataModel);
            }

            @Override
            public void onCaseKey()
            {
                main.playerWidget.setCaseShown(!main.playerWidget.isCaseShown());
            }

            @Override
            public void onRecordKey()
            {
                if (main.recorder.isRecording())
                {
                    main.recorder.stop();
                    return;
                }

                final Cassette cassette = libraryDataModel.getCurrentCassette();

                if (cassette == null || playerDataModel.getStatus() == Status.MENU)
                    return;

                try
                {
                    searchTarget[0] = -1;
                    playerDataModel.setStatus(Status.STOP);
                    cassette.stop();
                    rewinder.stop();
                    main.playerButtonWidget.popAllButtons();

                    final Cassette.Side side = cassette.getCurrentSide();
                    String name = cassette.getCassetteSide(Cassette.Side.A).getHeaderLine();
                    java.util.Date now = new java.util.Date();
                    java.util.Map<String, String> tags = new java.util.LinkedHashMap<String, String>();

                    tags.put("title", "Recording " + new java.text.SimpleDateFormat("dd.MM.yyyy HH:mm").format(now));
                    tags.put("album", name == null ? "" : name);
                    tags.put("date", new java.text.SimpleDateFormat("yyyy-MM-dd").format(now));

                    File folder = iamd.cassetteplayer.audio.Recorder.getFolder(name);
                    String stamp = new java.text.SimpleDateFormat("yyyy-MM-dd HH.mm.ss").format(now);
                    File target = new File(folder, stamp + ".flac");

                    for (int i = 2; target.exists() || new File(folder, target.getName() + ".part").exists(); i ++)
                        target = new File(folder, stamp + " (" + i + ").flac");

                    main.recorder.start(target, tags, new iamd.cassetteplayer.audio.Recorder.Listener()
                    {
                        @Override
                        public void onRecordingEnded(File file, double seconds, String error)
                        {
                            recordingEnded(main, libraryDataModel, playerDataModel, cassette, side, file, error);
                        }
                    });
                }
                catch (IOException | InterruptedException e)
                {
                    recordingEnded(main, libraryDataModel, playerDataModel, cassette, cassette.getCurrentSide(), null, e.getMessage());
                }
            }
        });

        // Contributed by ro0tf1sh: media keys and media applet of the desktop (MPRIS on Linux)
        main.mediaKeys = new MediaKeys(word -> onMediaKey(main, libraryDataModel, playerDataModel, word));

        Timer mediaTimer = new Timer(400, e -> main.mediaKeys.update(getMediaState(main, libraryDataModel, playerDataModel)));

        mediaTimer.setRepeats(true);
        mediaTimer.start();

        main.designEditorWidget.addListener(new CassetteDesignEditorWidget.Listener()
        {
            @Override
            public void onLeave()
            {
                if (playerDataModel.getStatus() == Status.MENU)
                    main.selectPanel(CardPanel.LIBRARY);
                else
                    main.selectPanel(CardPanel.PLAYER);
            }
        });

        main.contentEditorWidget.addListener(new CassetteContentEditorWidget.Listener()
        {
            @Override
            public void onLeave()
            {
                if (playerDataModel.getStatus() == Status.MENU)
                    main.selectPanel(CardPanel.LIBRARY);
                else
                    main.selectPanel(CardPanel.PLAYER);
            }
        });

        return fileDropListener;
    }

    /**
     * Contributed by ro0tf1sh: measures loudness of tracks in the background (EBU R 128).
     */
    static private void measureLoudness(CassetteLibraryDataModel libraryDataModel, Cassette first)
    {
        if (!Loudness.isEnabled())
            return;

        ArrayList<File> files = new ArrayList<File>();

        for (Cassette cassette : first != null ? new Cassette[] { first } : libraryDataModel.getCassettes())
        {
            for (Cassette.Side side : Cassette.Side.values())
            {
                for (iamd.cassetteplayer.audio.MP3FilePlayerWrapper track : cassette.getCassetteSide(side).getAudioPlayersWithNoNoise())
                    files.add(track.file);
            }
        }

        Loudness.request(files, first != null);
    }

    /** Contributed by ro0tf1sh: asks for a track with the search window and goes there. */
    static public void find(MainWindow main, CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel)
    {
        if (main.getSelectedPanel() != CardPanel.LIBRARY && main.getSelectedPanel() != CardPanel.PLAYER)
            return;

        if (main.recorder.isRecording())
        {
            JOptionPane.showMessageDialog(main, Texts.t("End the recording first."), Texts.t("Find a track"), JOptionPane.INFORMATION_MESSAGE);
            return;
        }

        TrackSearch.Hit hit = new SearchDialog(SwingUtilities.getWindowAncestor(main),
                query -> TrackSearch.find(libraryDataModel.getCassettes(), query, SearchDialog.LIMIT)).ask();

        if (hit != null)
            goTo(main, libraryDataModel, playerDataModel, hit);
    }

    /**
     * Contributed by ro0tf1sh: puts the cassette of this track into the deck, on its side, at the start
     * of the track, and plays.
     */
    static public boolean goTo(MainWindow main, CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel, TrackSearch.Hit hit)
    {
        Cassette[] cassettes = libraryDataModel.getCassettes();

        if (main.recorder.isRecording() || hit.cassetteIndex >= cassettes.length || cassettes[hit.cassetteIndex] != hit.cassette
                || hit.trackIndex >= hit.cassette.getCassetteSide(hit.side).getAudioPlayers().size())
            return false;

        try
        {
            if (main.getSelectedPanel() == CardPanel.PLAYER && libraryDataModel.getCurrentCassette() != null)
            {
                if (main.playerButtonWidget.isPaused())
                    main.playerButtonWidget.togglePause();

                libraryDataModel.getCurrentCassette().stop();
            }

            libraryDataModel.setCurrentCassetteIndex(null, hit.cassetteIndex);

            hit.cassette.setCurrentSide(hit.side);
            hit.cassette.setCurrentFrame(hit.cassette.getCassetteSide(hit.side).getTrackStartFrame(hit.trackIndex));

            main.playerButtonWidget.doClick(Status.PLAY);

            return true;
        }
        catch (IOException | InterruptedException e)
        {
            ErrorMessage.showErrorMessage(e);

            return false;
        }
    }

    /** Contributed by ro0tf1sh: asks for a folder and looks there for missing music files. */
    static private void findMissingFiles(MainWindow main, CassetteLibraryDataModel libraryDataModel)
    {
        List<File> missing = Relocator.getMissing(libraryDataModel.getCassettes());

        if (missing.isEmpty())
            return;

        File start = missing.get(0).getParentFile();

        while (start != null && !start.isDirectory())
            start = start.getParentFile();

        javax.swing.JFileChooser chooser = new javax.swing.JFileChooser(start);

        chooser.setFileSelectionMode(javax.swing.JFileChooser.DIRECTORIES_ONLY);
        chooser.setDialogTitle(Texts.t("Folder to search for %d missing files (with its subfolders)", missing.size()));

        if (chooser.showOpenDialog(main) != javax.swing.JFileChooser.APPROVE_OPTION)
            return;

        main.setCursor(java.awt.Cursor.getPredefinedCursor(java.awt.Cursor.WAIT_CURSOR));

        try
        {
            List<File> ambiguous = new ArrayList<File>();
            java.util.Map<File, File> found = Relocator.search(missing, chooser.getSelectedFile(), ambiguous);
            int changed = Relocator.apply(libraryDataModel.getCassettes(), found);

            if (changed > 0)
                CassetteLibrarySerialization.save(libraryDataModel);

            String message = Texts.t("%d of %d missing files found, %d tracks put right.", found.size(), missing.size(), changed);

            if (!ambiguous.isEmpty())
                message += "\n\n" + Texts.t("%d names occur several times in this folder and were left alone, for example:", ambiguous.size()) + "\n" + ambiguous.get(0).getName();

            JOptionPane.showMessageDialog(main, message, Texts.t("Find missing files"), JOptionPane.INFORMATION_MESSAGE);
        }
        catch (Exception e)
        {
            ErrorMessage.showErrorMessage(e);
        }
        finally
        {
            main.setCursor(java.awt.Cursor.getDefaultCursor());
            main.repaint();
        }
    }

    /** Contributed by ro0tf1sh: what the desktop is told about the player, see MediaKeys. */
    static public MediaKeys.State getMediaState(MainWindow main, CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel)
    {
        MediaKeys.State state = new MediaKeys.State();
        Cassette cassette = libraryDataModel.getCurrentCassette();
        Status status = playerDataModel.getStatus();

        if (cassette == null || status == Status.MENU)
            return state;

        CassetteSide side = cassette.getCurrentCassetteSide();
        int index = side.getCurrentTrackIndex();

        state.loaded = true;
        state.status = status == Status.PLAY && !main.playerButtonWidget.isPaused() ? "Playing" : "Paused";
        state.album = TrackSearch.getName(cassette) + " (" + side.getSide().name() + ")";
        state.loop = main.deckSettings.getAutoReverse() == DeckSettings.AutoReverse.LOOP ? "Playlist" : "None";

        if (index >= 0 && index < side.getAudioPlayers().size())
        {
            iamd.cassetteplayer.audio.MP3FilePlayerWrapper track = side.getAudioPlayers().get(index);

            state.track = System.identityHashCode(track) & 0x7fffffff;
            state.length = track.getTotalFrameCount() * track.getFrameSeconds();
            state.position = Math.max(0, (side.getCurrentFrame() - side.getTrackStartFrame(index)) * track.getFrameSeconds());

            if (track.file == null)
            {
                state.title = Texts.t("Blank tape");
            }
            else
            {
                String title = track.getTitle(), artist = track.getArtist();

                state.title = title == null || title.trim().isEmpty() ? track.file.getName() : title.trim();
                state.artist = artist == null ? "" : artist.trim();
            }
        }

        return state;
    }

    /** Contributed by ro0tf1sh: handles desktop MPRIS actions (play, pause, playpause, stop, next, previous, raise). */
    static public void onMediaKey(MainWindow main, CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel, String word)
    {
        if (word.equals("raise"))
        {
            java.awt.Window window = SwingUtilities.getWindowAncestor(main);

            if (window != null)
                window.toFront();

            return;
        }

        if (main.getSelectedPanel() != CardPanel.PLAYER || libraryDataModel.getCurrentCassette() == null || main.recorder.isRecording())
            return;

        boolean playing = playerDataModel.getStatus() == Status.PLAY && !main.playerButtonWidget.isPaused();

        if (word.equals("next") || word.equals("previous"))
        {
            main.deckPanel.press(word.equals("next") ? "Track search forward" : "Track search back");
        }
        else if (word.equals("stop") || (playing && (word.equals("pause") || word.equals("playpause"))))
        {
            main.playerButtonWidget.doClick(Status.STOP);

            if (main.playerButtonWidget.isPaused())
                main.playerButtonWidget.togglePause();
        }
        else if (!playing && (word.equals("play") || word.equals("playpause")))
        {
            main.playerButtonWidget.doClick(Status.PLAY);

            if (main.playerButtonWidget.isPaused())
                main.playerButtonWidget.togglePause();
        }
    }

    static public void main(String[] args) throws IOException
    {
        if (System.getProperty("os.name", "").startsWith("Windows"))
        {
            try
            {
                UIManager.setLookAndFeel("com.sun.java.swing.plaf.windows.WindowsLookAndFeel");
            }
            catch (ClassNotFoundException | InstantiationException
                    | IllegalAccessException | UnsupportedLookAndFeelException e1)
            {
                e1.printStackTrace();
            }
        }

        // Contributed by ro0tf1sh: silence noisy per-file INFO logs from jaudiotagger
        JAUDIOTAGGER_LOGGER.setLevel(Level.SEVERE);

        CassetteLibraryDataModel libraryDataModel = new CassetteLibraryDataModel();
        CassettePlayerDataModel playerDataModel = new CassettePlayerDataModel();
        MainWindow main = new MainWindow(libraryDataModel, playerDataModel);

        FileDrop.Listener fileDropListener = wire(main, libraryDataModel, playerDataModel);

        CassetteLibrarySerialization.open(playerDataModel, libraryDataModel);
        measureLoudness(libraryDataModel, null);

        main.selectPanel(CardPanel.LIBRARY);

        JFrame frame = new JFrame("Cassette Retro Player " + VERSION);
        frame.setIconImage(CassettePainter.CASSETTE_IMAGE);
        frame.setSize(new Dimension(800, 800));
        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        frame.setLocationByPlatform(true);
        frame.add(main);
        frame.setVisible(true);

        frame.addWindowListener(new WindowAdapter()
        {
            @Override
            public void windowClosing(WindowEvent e)
            {
                main.recorder.stopAndWait();
                CassetteLibrarySerialization.save(libraryDataModel);
            }
        });

        frame.addKeyListener(new KeyAdapter()
        {
            @Override
            public void keyReleased(KeyEvent e)
            {
                // Contributed by ro0tf1sh: Ctrl+F searches a track in all cassettes
                if (e.getKeyCode() == KeyEvent.VK_F && (e.isControlDown() || e.isMetaDown()))
                {
                    find(main, libraryDataModel, playerDataModel);
                    return;
                }

                if (main.getSelectedPanel() == CardPanel.PLAYER)
                {
                    if (e.getKeyCode() == KeyEvent.VK_ESCAPE)
                    {
                        if (main.playerButtonWidget.isButtonPressed(Status.PLAY))
                            main.playerButtonWidget.doClick(Status.STOP);
                        else
                            main.playerButtonWidget.eject();
                    }
                    if (e.getKeyCode() == KeyEvent.VK_BACK_SPACE)
                    {
                        if (!main.playerButtonWidget.isButtonPressed(Status.PLAY))
                            main.playerButtonWidget.eject();
                    }
                    if (e.getKeyCode() == KeyEvent.VK_SPACE)
                    {
                        if (main.playerButtonWidget.isButtonPressed(Status.PLAY))
                            main.playerButtonWidget.doClick(Status.STOP);
                        else
                            main.playerButtonWidget.doClick(Status.PLAY);

                        if (main.playerButtonWidget.isPaused())
                            main.playerButtonWidget.togglePause();
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_LEFT)
                    {
                        main.playerButtonWidget.doClick(Status.RWND);

                        if (main.playerButtonWidget.isPaused())
                            main.playerButtonWidget.togglePause();
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_RIGHT)
                    {
                        main.playerButtonWidget.doClick(Status.FFWD);

                        if (main.playerButtonWidget.isPaused())
                            main.playerButtonWidget.togglePause();
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_PAGE_DOWN || e.getKeyCode() == KeyEvent.VK_PAGE_UP)
                    {
                        main.deckPanel.press(e.getKeyCode() == KeyEvent.VK_PAGE_DOWN ? "Track search forward" : "Track search back");
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_I || e.getKeyCode() == KeyEvent.VK_INSERT)
                    {
                        main.playerWidget.setCaseShown(!main.playerWidget.isCaseShown());
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_R)
                    {
                        main.deckPanel.press("Record");
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_0 || e.getKeyCode() == KeyEvent.VK_NUMPAD0)
                    {
                        main.deckPanel.resetCounter();
                    }
                }
                else if (main.getSelectedPanel() == CardPanel.LIBRARY)
                {
                    if (e.getKeyCode() == KeyEvent.VK_ENTER)
                    {
                        main.libraryWidget.openCurrentCassette();
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_LEFT)
                    {
                        main.libraryWidget.selectAnotherCassette(-1, 0);
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_RIGHT)
                    {
                        main.libraryWidget.selectAnotherCassette(1, 0);
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_UP)
                    {
                        main.libraryWidget.selectAnotherCassette(0, -1);
                    }
                    else if (e.getKeyCode() == KeyEvent.VK_DOWN)
                    {
                        main.libraryWidget.selectAnotherCassette(0, 1);
                    }
                }
            }
        });

        if (args.length == 1)
        {
            File file = new File(args[0]);

            if (file.isDirectory())
            {
                if (!main.libraryWidget.selectCassetteFromFolder(file))
                {
                    fileDropListener.filesDropped(new File[] { file });

                    main.libraryWidget.selectLastCassette();
                }

                main.libraryWidget.openCurrentCassette();
            }
        }

        frame.setMinimumSize(new Dimension(
                7 * CustomJToggleButton.BUTTON_IMAGE.getWidth(),
                7 * CustomJToggleButton.BUTTON_IMAGE.getHeight()));
    }
}
