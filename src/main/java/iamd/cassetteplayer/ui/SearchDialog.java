package iamd.cassetteplayer.ui;

import java.awt.BorderLayout;
import java.awt.Color;
import java.awt.Component;
import java.awt.Dimension;
import java.awt.Font;
import java.awt.Window;
import java.awt.event.ActionEvent;
import java.awt.event.KeyEvent;
import java.awt.event.MouseAdapter;
import java.awt.event.MouseEvent;
import java.util.List;
import java.util.function.Function;

import javax.swing.AbstractAction;
import javax.swing.BorderFactory;
import javax.swing.DefaultListCellRenderer;
import javax.swing.DefaultListModel;
import javax.swing.JComponent;
import javax.swing.JDialog;
import javax.swing.JLabel;
import javax.swing.JList;
import javax.swing.JPanel;
import javax.swing.JScrollPane;
import javax.swing.JTextField;
import javax.swing.KeyStroke;
import javax.swing.ListSelectionModel;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;

import iamd.cassetteplayer.Texts;
import iamd.cassetteplayer.model.TrackSearch;

/**
 * Originally contributed by ro0tf1sh (https://github.com/ro0tf1sh/cassette-retro-player).
 *
 * The window of the track search. Type, the list follows every key; arrow keys choose, Enter
 * (or a double click) puts the cassette into the deck at this track, Escape closes.
 */
@SuppressWarnings("serial")
public class SearchDialog extends JDialog
{
    static final public int LIMIT = 300;

    private TrackSearch.Hit chosen = null;

    public SearchDialog(Window owner, Function<String, List<TrackSearch.Hit>> search)
    {
        super(owner, Texts.t("Find a track"), ModalityType.APPLICATION_MODAL);

        final JTextField field = new JTextField();
        final DefaultListModel<TrackSearch.Hit> model = new DefaultListModel<TrackSearch.Hit>();
        final JList<TrackSearch.Hit> list = new JList<TrackSearch.Hit>(model);
        final JLabel count = new JLabel(Texts.t("Artist, title, album or cassette. Several words narrow the search."));

        field.setFont(field.getFont().deriveFont(16f));
        list.setSelectionMode(ListSelectionModel.SINGLE_SELECTION);
        list.setFocusable(false);
        list.setCellRenderer(new DefaultListCellRenderer()
        {
            @Override
            public Component getListCellRendererComponent(JList<?> owner, Object value, int index, boolean selected, boolean focus)
            {
                TrackSearch.Hit hit = (TrackSearch.Hit) value;
                JPanel row = new JPanel(new BorderLayout(12, 0));
                JLabel track = new JLabel(hit.getTrackText()), place = new JLabel(hit.getPlaceText());

                row.setBorder(BorderFactory.createEmptyBorder(3, 6, 3, 6));
                row.setBackground(selected ? owner.getSelectionBackground() : owner.getBackground());
                track.setForeground(selected ? owner.getSelectionForeground() : owner.getForeground());
                track.setFont(owner.getFont().deriveFont(Font.BOLD));
                place.setForeground(selected ? owner.getSelectionForeground() : Color.GRAY);
                row.add(track, BorderLayout.CENTER);
                row.add(place, BorderLayout.EAST);

                return row;
            }
        });

        field.getDocument().addDocumentListener(new DocumentListener()
        {
            private void update()
            {
                List<TrackSearch.Hit> hits = search.apply(field.getText());

                model.clear();

                for (TrackSearch.Hit hit : hits)
                    model.addElement(hit);

                if (!hits.isEmpty())
                    list.setSelectedIndex(0);

                if (field.getText().trim().isEmpty())
                    count.setText(Texts.t("Artist, title, album or cassette. Several words narrow the search."));
                else if (hits.size() >= LIMIT)
                    count.setText(Texts.t("More than %d tracks, the first %d are shown", LIMIT, LIMIT));
                else
                    count.setText(hits.size() == 1 ? Texts.t("1 track") : Texts.t("%d tracks", hits.size()));
            }

            @Override public void insertUpdate(DocumentEvent e)  { update(); }
            @Override public void removeUpdate(DocumentEvent e)  { update(); }
            @Override public void changedUpdate(DocumentEvent e) { update(); }
        });

        for (final int step : new int[] { -1, 1, -10, 10 })
        {
            int key = step == -1 ? KeyEvent.VK_UP : step == 1 ? KeyEvent.VK_DOWN : step < 0 ? KeyEvent.VK_PAGE_UP : KeyEvent.VK_PAGE_DOWN;

            field.getInputMap().put(KeyStroke.getKeyStroke(key, 0), "move" + step);
            field.getActionMap().put("move" + step, new AbstractAction()
            {
                @Override
                public void actionPerformed(ActionEvent e)
                {
                    if (model.isEmpty())
                        return;

                    int index = Math.max(0, Math.min(model.size() - 1, list.getSelectedIndex() + step));

                    list.setSelectedIndex(index);
                    list.ensureIndexIsVisible(index);
                }
            });
        }

        final Runnable choose = new Runnable()
        {
            @Override
            public void run()
            {
                if (list.getSelectedValue() != null)
                {
                    chosen = list.getSelectedValue();
                    dispose();
                }
            }
        };

        field.addActionListener(e -> choose.run());

        list.addMouseListener(new MouseAdapter()
        {
            @Override
            public void mouseClicked(MouseEvent e)
            {
                if (e.getClickCount() == 2)
                    choose.run();
            }
        });

        getRootPane().getInputMap(JComponent.WHEN_IN_FOCUSED_WINDOW).put(KeyStroke.getKeyStroke(KeyEvent.VK_ESCAPE, 0), "close");
        getRootPane().getActionMap().put("close", new AbstractAction()
        {
            @Override
            public void actionPerformed(ActionEvent e)
            {
                dispose();
            }
        });

        JPanel content = new JPanel(new BorderLayout(0, 6));

        content.setBorder(BorderFactory.createEmptyBorder(10, 10, 8, 10));
        content.add(field, BorderLayout.NORTH);
        content.add(new JScrollPane(list), BorderLayout.CENTER);
        content.add(count, BorderLayout.SOUTH);

        setContentPane(content);
        setDefaultCloseOperation(DISPOSE_ON_CLOSE);
        setPreferredSize(new Dimension(720, 460));
        pack();
        setLocationRelativeTo(owner);
    }

    /** Shows the window and waits. The chosen track, or null if the window was closed without one. */
    public TrackSearch.Hit ask()
    {
        setVisible(true);

        return this.chosen;
    }
}
