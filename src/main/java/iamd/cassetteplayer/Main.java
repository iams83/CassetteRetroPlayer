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

    /**
     * Contributed by ro0tf1sh: connects the window, the transport and the deck.
     */
    static public FileDrop.Listener wire(final MainWindow main, final CassetteLibraryDataModel libraryDataModel, final CassettePlayerDataModel playerDataModel)
    {
        final MechanicSounds sounds = main.mechanicSounds;

        // Contributed by ro0tf1sh: noises of the mechanism, track search and auto reverse
        sounds.setEnabled(main.deckSettings.isSounds());
        Loudness.setEnabled(main.deckSettings.isLevelling());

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
                        cassette.stop();
                        cassette.reverse();

                        main.playerWidget.setCassete(cassette);

                        sounds.play(MechanicSounds.Sound.REVERSE);

                        // A side with nothing playable on it: stop instead of turning forever
                        if (cassette.play())
                            return;
                    }
                    catch (IOException | InterruptedException | JavaLayerException e1)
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

                    currentCassette.reverse();

                    searchTarget[0] = -1;
                    sounds.play(MechanicSounds.Sound.REVERSE);

                    main.playerWidget.setCassete(currentCassette);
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
                Loudness.setEnabled(main.deckSettings.isLevelling());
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
        });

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

        if (hit.cassetteIndex >= cassettes.length || cassettes[hit.cassetteIndex] != hit.cassette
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
