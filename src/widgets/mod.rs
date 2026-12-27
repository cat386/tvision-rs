//! Стандартные представления Turbo Vision.

pub mod accordion;
pub mod background;
pub mod badge;
pub mod bar_widgets;
pub mod breadcrumbs;
pub mod button;
pub mod chart;
pub mod cluster;
pub mod cmdpalette;
pub mod colorsel;
pub mod combo;
pub mod datepicker;
pub mod interactive_terminal;
pub mod timepicker;
pub use interactive_terminal::InteractiveTerminal;
pub use timepicker::{format_duration, parse_duration, DurationEdit, TimeOfDay, TimePicker};
pub mod desktop;
pub mod dialog;
pub mod diffview;
pub mod editor;
pub mod filedlg;
pub mod filepanel;
pub mod filepicker;
pub mod frame;
pub mod gauge;
pub mod help;
pub mod hexview;
pub mod history;
pub mod hyperlink;
pub mod inputline;
pub mod inputlong;
pub mod line;
pub mod listbox;
pub(crate) mod listnav;
pub mod markdown;
pub mod menu;
pub mod monosel;
pub mod msgbox;
pub mod outline;
pub mod progress;
pub mod propgrid;
pub mod rating;
pub mod scrollbar;
pub mod scroller;
pub(crate) mod scrolling;
pub mod search;
pub mod segmented;
pub mod slider;
pub mod spinbox;
pub mod spinner;
pub mod splitter;
pub mod statictext;
pub mod statusline;
pub mod switch;
pub mod table;
pub mod tabview;
pub mod timeline;
pub mod toast;
pub mod toolbar;
pub mod treeview;
pub(crate) mod typeahead;
pub mod validate;
pub mod validation;
pub mod window;
pub mod wizard;

pub use accordion::{Accordion, AccordionSection, ACCORDION_PALETTE};
pub use background::Background;
pub use badge::{Badge, BadgeTone, BADGE_PALETTE};
pub use bar_widgets::{BarAlignment, BarWidgets};
pub use breadcrumbs::{Breadcrumbs, BREADCRUMBS_PALETTE};
pub use button::{bf, Button};
pub use chart::{Bar, BarChart, Sparkline, CHART_PALETTE};
pub use cluster::{cf, CheckBoxes, Cluster, ClusterKind, MultiCheckBoxes, RadioButtons};
pub use cmdpalette::{commands_from_menu, commands_from_status, fuzzy_match, CommandPalette, FuzzyMatch, PaletteCommand};
pub use colorsel::{
    standard_color_groups, Color256Dialog, Color256Selector, ColorDialog, ColorDisplay, ColorGroup, ColorItem, ColorSel, ColorSelector,
};
pub use combo::{cbx, Combo, ComboWindow};
pub use datepicker::{
    days_in_month, is_leap_year, month_name, weekday_names, Calendar, CalendarPopup, Date, DateFormat, DatePicker, CALENDAR_PALETTE, CALENDAR_SIZE,
    DATE_PICKER_PALETTE,
};
pub use desktop::Desktop;
pub use dialog::{Dialog, DialogPalette};
pub use diffview::{diff_lines, diff_right_x, DiffColors, DiffKind, DiffRow, DiffView, DEFAULT_DIFF_COLORS, DIFF_MAX_CELLS, DIFF_VIEW_PALETTE};
pub use editor::{
    ef, Diagnostic, DiagnosticSeverity, EditWindow, Editor, FileEditor, HighlightLine, Indicator, LineEnding, Memo, Pos, RustHighlighter,
    SyntaxColors, SyntaxHighlighter, SyntaxKind, SyntaxSpan,
};
pub use filedlg::{cd, current_drive, fd, root_of, ChDirDialog, DirListBox, DriveDialog, FileDialog, FileEntry, FileInfoPane, FileList};
pub use filepanel::{
    available_roots, class_by_name, format_size_full, format_size_short, format_time_full, format_time_short, glob_match, DualPanel, FileClass,
    FileFilter, FileKind, FilePanel, FilePanelColors, PanelEntry, SortMode,
};
pub use filepicker::{FilePickerField, FILE_PICKER_PALETTE};
pub use frame::Frame;
pub use gauge::{Gauge, GAUGE_PALETTE};
pub use help::{HelpFile, HelpTopic, HelpViewer, HelpWindow};
pub use hexview::{HexView, HEX_VIEW_PALETTE};
pub use history::{history_add, history_count, history_str, History, HistoryWindow};
pub use hyperlink::{Hyperlink, HYPERLINK_PALETTE};
pub use inputline::{Completer, InputLine};
pub use inputlong::{il, parse_long, InputLong};
pub use line::{Line, LineStyle};
pub use listbox::ListBox;
pub use markdown::MarkdownViewer;
pub use menu::{Menu, MenuBar, MenuItem};
pub use monosel::{mono_attr_at, mono_index_for, MonoColorDialog, MonoColorSelector, MonoColorText, MONO_ATTRS, MONO_SELECTOR_PALETTE};
pub use msgbox::{build_message_box, input_box, message_box, message_box_rect, mf};
pub use outline::{Node, Outline};
pub use progress::{ProgressBar, ProgressStyle, PROGRESS_PALETTE};
pub use propgrid::{PropKind, Property, PropertyGrid, PROPGRID_PALETTE};
pub use rating::{Rating, RATING_PALETTE};
pub use scrollbar::ScrollBar;
pub use scroller::{Scroller, Terminal};
pub use search::{SearchField, SEARCH_PALETTE};
pub use segmented::{Segment, SegmentedControl, SEGMENTED_PALETTE};
pub use slider::{Slider, SLIDER_PALETTE};
pub use spinbox::{SpinBox, SPINBOX_PALETTE};
pub use spinner::{Spinner, SpinnerState, SpinnerStyle, SPINNER_PALETTE};
pub use splitter::{Splitter, DEFAULT_MIN_PANE};
pub use statictext::{ColoredText, Label, StaticText};
pub use statusline::{StatusDef, StatusItem, StatusLine};
pub use switch::{Switch, SWITCH_PALETTE};
pub use table::{
    column_letters, natural_cmp, Align, CellDisplay, CellEditor, CellEditorFactory, CellValueAdapter, FnTableModel, PopupEditor, SelectionMode,
    SortFilterModel, Table, TableColors, TableColumn, TableModel, VecTableModel, DEFAULT_TABLE_COLORS,
};
pub use table::{LogEntry, LogLevel, LogView};
pub use table::{TreeTable, TreeTableNode};
pub use tabview::{TabView, TAB_VIEW_PALETTE};
pub use timeline::{Timeline, TimelineEntry, TIMELINE_PALETTE};
pub use toast::{layout_toasts, Toast, ToastLevel, Tooltip, DEFAULT_TOAST_DURATION, DEFAULT_TOOLTIP_COLOR, DEFAULT_TOOLTIP_DELAY, TOAST_MAX_WIDTH};
pub use toolbar::{Toolbar, ToolbarItem, TOOLBAR_PALETTE};
pub use treeview::{CheckState, TreeColors, TreeGlyphs, TreeLoader, TreeNode, TreePath, TreeView, DEFAULT_TREE_COLORS};
pub use validate::{FilterValidator, FnValidator, PictureValidator, RangeValidator, StringLookupValidator, Validator};
pub use validation::{ValidationSummary, VALIDATION_SUMMARY_PALETTE};
pub use window::{wf, Window};
pub use wizard::{Wizard, WizardDialog, WizardText, WIZARD_PALETTE};
