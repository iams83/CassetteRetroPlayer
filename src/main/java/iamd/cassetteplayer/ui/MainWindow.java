package iamd.cassetteplayer.ui;

import iamd.cassetteplayer.Texts;
import iamd.cassetteplayer.audio.MechanicSounds;
import iamd.cassetteplayer.audio.TapeMachine;
import iamd.cassetteplayer.model.CassetteLibraryDataModel;
import iamd.cassetteplayer.model.CassettePlayerDataModel;
import iamd.cassetteplayer.model.DeckSettings;
import iamd.ui.BorderListPanelGenerator;

import java.awt.BorderLayout;
import java.awt.CardLayout;
import java.awt.Color;
import java.io.IOException;

import javax.swing.JPanel;

@SuppressWarnings("serial")
public class MainWindow extends JPanel
{
    public static enum CardPanel
    {
        LIBRARY, PLAYER, DESIGN_EDITOR, CONTENT_EDITOR
    }

    private CardPanel currentCardPanel;
    
    final public CassetteLibraryWidget libraryWidget;
    final public CassettePlayerWidget playerWidget;
    final public CassetteDesignEditorWidget designEditorWidget;
    final public CassetteContentEditorWidget contentEditorWidget;
    final public CassettePlayerButtonWidget playerButtonWidget;
    final public TipJLabel masterVolumeError;
    // Contributed by ro0tf1sh: deck front panel, settings, mechanic sounds and tape machine remote
    final public DeckSettings deckSettings = new DeckSettings();
    final public DeckPanel deckPanel;
    final public MechanicSounds mechanicSounds = new MechanicSounds();
    final public TapeMachine tapeMachine = TapeMachine.locate();
    final public iamd.cassetteplayer.audio.Recorder recorder = new iamd.cassetteplayer.audio.Recorder();
    /** Why the last take was not kept, or null. */
    public volatile String lastRecordingError = null;
    /** Contributed by ro0tf1sh: the media keys of the desktop (MPRIS on Linux), set when wired. */
    public iamd.cassetteplayer.MediaKeys mediaKeys = null;

    public MainWindow(CassetteLibraryDataModel libraryDataModel, CassettePlayerDataModel playerDataModel) throws IOException
    {
        super(new CardLayout());

        this.libraryWidget = new CassetteLibraryWidget(libraryDataModel);
        this.playerWidget = new CassettePlayerWidget(libraryDataModel, playerDataModel);
        this.designEditorWidget = new CassetteDesignEditorWidget(libraryDataModel);
        this.contentEditorWidget = new CassetteContentEditorWidget(libraryDataModel);
        this.playerButtonWidget = new CassettePlayerButtonWidget(playerDataModel);
        this.deckPanel = new DeckPanel(libraryDataModel, playerDataModel, this.deckSettings, this.tapeMachine);
        this.deckPanel.setCaseShown(() -> this.playerWidget.isCaseShown());
        this.deckPanel.setRecorder(this.recorder);
        this.playerWidget.setRecording(() -> this.recorder.isRecording());

        JPanel libraryPanelContainerGenerator = new JPanel(new BorderLayout());
        libraryPanelContainerGenerator.add(this.libraryWidget);
        libraryPanelContainerGenerator.add(new TipJLabel(Texts.t("Tip: Left-click on cassette to play it. Right-click for additional options"), true), BorderLayout.NORTH);
        
        BorderListPanelGenerator playerPanelContainerGenerator = new BorderListPanelGenerator(BorderLayout.NORTH);
        playerPanelContainerGenerator.add(this.masterVolumeError = new TipJLabel(Texts.t("Error: master volume adjustment is not available."), new Color(0xfdc1c5), false));
        playerPanelContainerGenerator.add(new TipJLabel(Texts.t("Tip: Use mouse wheel to adjust master volume."), true));

        JPanel playerPanel = new JPanel(new BorderLayout());
        playerPanel.add(playerPanelContainerGenerator.extractPanel(this.playerWidget));
        JPanel deck = new JPanel(new BorderLayout());
        deck.add(this.deckPanel, BorderLayout.NORTH);
        deck.add(this.playerButtonWidget, BorderLayout.SOUTH);
        playerPanel.add(deck, BorderLayout.SOUTH);
        
        this.masterVolumeError.setVisible(false);
        
        JPanel contentEditorPanel = new JPanel(new BorderLayout());
        contentEditorPanel.add(this.contentEditorWidget);
        contentEditorPanel.add(new TipJLabel(Texts.t("Tip: Right-click on tracks to change tracklist. Drag music files or playlists into tracklists to add new tracks."), true), BorderLayout.NORTH);

        this.currentCardPanel = CardPanel.LIBRARY;
        
        this.add(libraryPanelContainerGenerator, CardPanel.LIBRARY.name());
        this.add(playerPanel, CardPanel.PLAYER.name());
        this.add(this.designEditorWidget, CardPanel.DESIGN_EDITOR.name());
        this.add(contentEditorPanel, CardPanel.CONTENT_EDITOR.name());
    }

    public void selectPanel(CardPanel panel)
    {
    	this.currentCardPanel = panel;
    	
        ((CardLayout) this.getLayout()).show(this, panel.name());
    }

	public CardPanel getSelectedPanel()
	{
		return this.currentCardPanel;
	}
}
