//! SlidesWaraq's icons, all from the Waraq family's shared set (`waraq-icons`): one coloured drawing per
//! command, the same in every Waraq app, hand-drawn at 16, 20, 24 and 32 px, with a light and a dark version and
//! right-to-left mirroring for the icons that point somewhere. The app draws none itself: each icon names its
//! drawing in the set, and the drawing is rasterised once per size, theme and direction and kept as a texture.

use std::collections::HashMap;

use waraq::svg::tree::draw::{resvg, tiny_skia};
use waraq::ui::primitives::{Glyph, IconSpec};
use waraq::ui::style::{UiTokens, rgba_color};
use egui::{Color32, ColorImage, Context, Painter, Rect, TextureHandle, TextureOptions};

macro_rules! icons {
    ($($(#[$m:meta])* $v:ident => $n:literal => $id:literal,)*) => {
        /// Every icon SlidesWaraq shows.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($(#[$m])* $v,)*
        }

        /// One glyph per icon, in declaration order.
        static GLYPHS: &[Shared] = &[$(Shared { icon: Icon::$v, id: $id },)*];

        impl Icon {
            /// All icons, in declaration order.
            pub const ALL: &'static [Icon] = &[$(Icon::$v,)*];

            /// Stable kebab-case name, e.g. `"format-painter"` (kept in saved Quick Access Toolbars).
            pub fn name(self) -> &'static str {
                match self {
                    $(Icon::$v => $n,)*
                }
            }

            /// The id of this icon's drawing in the shared set. The match has no catch-all: an icon cannot be added
            /// without naming a drawing from the set.
            pub const fn shared_id(self) -> &'static str {
                match self {
                    $(Icon::$v => $id,)*
                }
            }

            /// Inverse of [`Icon::name`].
            pub fn from_name(s: &str) -> Option<Icon> {
                match s {
                    $($n => Some(Icon::$v),)*
                    _ => None,
                }
            }
        }
    };
}

impl Icon {
    /// The icon as the components take it: the shared set's drawing, as a value glyph.
    pub fn id(self) -> IconSpec<'static> {
        IconSpec::glyph(&GLYPHS[self as usize])
    }
}

icons! {
    // Clipboard & slides
    Paste => "paste" => "paste",
    Cut => "cut" => "cut",
    Copy => "copy" => "copy",
    FormatPainter => "format-painter" => "painter",
    NewSlide => "new-slide" => "new_slide",
    Layout => "layout" => "layout",
    ResetSlide => "reset-slide" => "reset_slide",
    Section => "section" => "section",
    DuplicateSlide => "duplicate-slide" => "duplicate_slide",
    DeleteSlide => "delete-slide" => "delete_slide",
    HideSlide => "hide-slide" => "hide_slide",
    Slide => "slide" => "slide",
    // Font
    FontGrow => "font-grow" => "grow",
    FontShrink => "font-shrink" => "shrink",
    ClearFormatting => "clear-formatting" => "clear_format",
    Bold => "bold" => "bold",
    Italic => "italic" => "italic",
    Underline => "underline" => "underline",
    Strikethrough => "strikethrough" => "strike",
    Superscript => "superscript" => "superscript",
    Subscript => "subscript" => "subscript",
    CharSpacing => "char-spacing" => "char_spacing",
    ChangeCase => "change-case" => "case",
    Highlight => "highlight" => "highlight",
    FontColor => "font-color" => "font_color",
    TextShadow => "text-shadow" => "text_shadow",
    // Paragraph
    Bullets => "bullets" => "bullets",
    Numbering => "numbering" => "numbering",
    DecreaseIndent => "decrease-indent" => "outdent",
    IncreaseIndent => "increase-indent" => "indent",
    LineSpacing => "line-spacing" => "line_spacing",
    Columns => "columns" => "columns",
    AlignLeft => "align-left" => "align_left",
    AlignCenter => "align-center" => "align_center",
    AlignRight => "align-right" => "align_right",
    Justify => "justify" => "justify",
    TextDirection => "text-direction" => "text_direction",
    AlignText => "align-text" => "align_text",
    ConvertSmartArt => "convert-smart-art" => "convert_smart_art",
    // Drawing
    Shapes => "shapes" => "shape",
    Arrange => "arrange" => "arrange",
    QuickStyles => "quick-styles" => "quick_styles",
    ShapeFill => "shape-fill" => "shape_fill",
    ShapeOutline => "shape-outline" => "shape_outline",
    ShapeEffects => "shape-effects" => "shape_effects",
    TextFill => "text-fill" => "text_fill",
    TextOutline => "text-outline" => "text_outline",
    TextEffects => "text-effects" => "text_effects",
    EditShape => "edit-shape" => "edit_shape",
    MergeShapes => "merge-shapes" => "merge_shapes",
    // Insert
    Table => "table" => "table",
    Picture => "picture" => "picture",
    Screenshot => "screenshot" => "screenshot",
    Icons => "icons" => "icons",
    Models3d => "models-3d" => "models_3d",
    SmartArt => "smart-art" => "smart_art",
    Chart => "chart" => "chart",
    Zoom => "zoom" => "zoom",
    Link => "link" => "link",
    Action => "action" => "action",
    Comment => "comment" => "comment",
    TextBox => "text-box" => "textbox",
    HeaderFooter => "header-footer" => "header_footer",
    WordArt => "word-art" => "word_art",
    DateTime => "date-time" => "date_time",
    SlideNumber => "slide-number" => "slide_number",
    Object => "object" => "object",
    Equation => "equation" => "equation",
    Symbol => "symbol" => "symbol",
    Video => "video" => "video",
    Audio => "audio" => "audio",
    ScreenRecording => "screen-recording" => "screen_recording",
    Cameo => "cameo" => "cameo",
    // Draw
    Pen => "pen" => "pen",
    Pencil => "pencil" => "pencil",
    HighlighterPen => "highlighter-pen" => "highlighter_pen",
    PenNib => "pen-nib" => "pen_nib",
    HighlighterPenNib => "highlighter-pen-nib" => "highlighter_pen_nib",
    Eraser => "eraser" => "eraser",
    LassoSelect => "lasso-select" => "lasso",
    InkToShape => "ink-to-shape" => "ink_to_shape",
    InkToText => "ink-to-text" => "ink_to_text",
    InkToMath => "ink-to-math" => "ink_to_math",
    Ruler => "ruler" => "ruler",
    // Design
    Themes => "themes" => "themes",
    Variants => "variants" => "variants",
    Colors => "colors" => "colors",
    Fonts => "fonts" => "fonts",
    BackgroundStyles => "background-styles" => "background_styles",
    SlideSize => "slide-size" => "slide_size",
    FormatBackground => "format-background" => "format_background",
    DesignIdeas => "design-ideas" => "design_ideas",
    // Transitions / animations
    Preview => "preview" => "preview",
    EffectOptions => "effect-options" => "effect_options",
    Sound => "sound" => "sound",
    Duration => "duration" => "duration",
    ApplyToAll => "apply-to-all" => "apply_to_all",
    AnimEntrance => "anim-entrance" => "anim_entrance",
    AnimEmphasis => "anim-emphasis" => "anim_emphasis",
    AnimExit => "anim-exit" => "anim_exit",
    AnimPath => "anim-path" => "anim_path",
    AnimationPane => "animation-pane" => "animation_pane",
    Trigger => "trigger" => "trigger",
    AnimationPainter => "animation-painter" => "animation_painter",
    AddAnimation => "add-animation" => "add_animation",
    // Slide show
    PlayFromStart => "play-from-start" => "play_from_start",
    PlayFromCurrent => "play-from-current" => "play_from_current",
    PresenterView => "presenter-view" => "presenter_view",
    CustomShow => "custom-show" => "custom_show",
    SetUpShow => "set-up-show" => "set_up_show",
    RehearseTimings => "rehearse-timings" => "rehearse_timings",
    Record => "record" => "record",
    Subtitles => "subtitles" => "subtitles",
    Coach => "coach" => "coach",
    // Review
    Spelling => "spelling" => "spelling",
    Thesaurus => "thesaurus" => "thesaurus",
    Accessibility => "accessibility" => "accessibility",
    Translate => "translate" => "translate",
    Language => "language" => "language",
    NewComment => "new-comment" => "comment",
    DeleteComment => "delete-comment" => "delete_comment",
    PrevComment => "prev-comment" => "prev_comment",
    NextComment => "next-comment" => "next_comment",
    ShowComments => "show-comments" => "show_comments",
    Compare => "compare" => "compare",
    ReadOnly => "read-only" => "read_only",
    // View
    ViewNormal => "view-normal" => "view_normal",
    ViewOutline => "view-outline" => "view_outline",
    ViewSorter => "view-sorter" => "view_sorter",
    ViewNotesPage => "view-notes-page" => "view_notes_page",
    ViewReading => "view-reading" => "view_reading",
    SlideMaster => "slide-master" => "slide_master",
    HandoutMaster => "handout-master" => "handout_master",
    NotesMaster => "notes-master" => "notes_master",
    Gridlines => "gridlines" => "gridlines",
    Guides => "guides" => "guides",
    Notes => "notes" => "notes",
    ZoomGlass => "zoom-glass" => "zoom",
    FitToWindow => "fit-to-window" => "fit_to_window",
    Grayscale => "grayscale" => "grayscale",
    NewWindow => "new-window" => "new_window",
    Macros => "macros" => "macros",
    // Arrange
    BringForward => "bring-forward" => "bring_forward",
    SendBackward => "send-backward" => "send_backward",
    BringToFront => "bring-to-front" => "bring_to_front",
    SendToBack => "send-to-back" => "send_to_back",
    Group => "group" => "group",
    Ungroup => "ungroup" => "ungroup",
    AlignObjects => "align-objects" => "align_objects",
    AlignObjLeft => "align-obj-left" => "align_obj_left",
    AlignObjCenter => "align-obj-center" => "align_obj_center",
    AlignObjRight => "align-obj-right" => "align_obj_right",
    AlignObjTop => "align-obj-top" => "align_obj_top",
    AlignObjMiddle => "align-obj-middle" => "align_obj_middle",
    AlignObjBottom => "align-obj-bottom" => "align_obj_bottom",
    DistributeH => "distribute-h" => "distribute_h",
    DistributeV => "distribute-v" => "distribute_v",
    RotateLeft => "rotate-left" => "rotate_left",
    RotateRight => "rotate-right" => "rotate_right",
    FlipH => "flip-h" => "flip_h",
    FlipV => "flip-v" => "flip_v",
    SelectionPane => "selection-pane" => "selection_pane",
    Rotate => "rotate" => "rotate",
    // Picture
    Crop => "crop" => "crop",
    Corrections => "corrections" => "corrections",
    ColorAdjust => "color-adjust" => "color_adjust",
    ArtisticEffects => "artistic-effects" => "artistic_effects",
    Transparency => "transparency" => "transparency",
    CompressPictures => "compress-pictures" => "compress_pictures",
    ChangePicture => "change-picture" => "change_picture",
    ResetPicture => "reset-picture" => "reset_picture",
    RemoveBackground => "remove-background" => "remove_background",
    AltText => "alt-text" => "alt_text",
    // Table
    InsertAbove => "insert-above" => "insert_above",
    InsertBelow => "insert-below" => "insert_below",
    InsertLeft => "insert-left" => "insert_left",
    InsertRight => "insert-right" => "insert_right",
    DeleteTable => "delete-table" => "delete_table",
    MergeCells => "merge-cells" => "merge",
    SplitCells => "split-cells" => "split_cells",
    Borders => "borders" => "borders",
    BorderNone => "border-none" => "border_none",
    BorderAll => "border-all" => "border_all",
    BorderOutside => "border-outside" => "border_outside",
    BorderInside => "border-inside" => "border_inside",
    BorderTop => "border-top" => "border_top",
    BorderBottom => "border-bottom" => "border_bottom",
    BorderLeft => "border-left" => "border_left",
    BorderRight => "border-right" => "border_right",
    BorderInsideH => "border-inside-h" => "border_inside_h",
    BorderInsideV => "border-inside-v" => "border_inside_v",
    BorderDiagDown => "border-diag-down" => "border_diag_down",
    BorderDiagUp => "border-diag-up" => "border_diag_up",
    Shading => "shading" => "shading",
    // Chart
    ChartElements => "chart-elements" => "chart_elements",
    ChartStyles => "chart-styles" => "chart_styles",
    SwitchRowCol => "switch-row-col" => "switch_row_col",
    EditData => "edit-data" => "chart_data",
    ChangeChartType => "change-chart-type" => "change_chart_type",
    // Media
    Play => "play" => "replay_play",
    Pause => "pause" => "replay_pause",
    Stop => "stop" => "square",
    TrimMedia => "trim-media" => "trim_media",
    Volume => "volume" => "volume",
    Loop => "loop" => "loop",
    Bookmark => "bookmark" => "bookmark",
    // Window chrome
    Home => "home" => "home",
    Save => "save" => "save",
    Undo => "undo" => "undo",
    Redo => "redo" => "redo",
    More => "more" => "more",
    Search => "search" => "find",
    Share => "share" => "share",
    CommentsBubble => "comments-bubble" => "comments_bubble",
    File => "file" => "file",
    Folder => "folder" => "folder",
    Export => "export" => "export",
    Print => "print" => "print",
    Settings => "settings" => "settings",
    Help => "help" => "help",
    Info => "info" => "info",
    Warning => "warning" => "warning",
    Lock => "lock" => "lock",
    /// Open padlock (Selection pane: an object that isn't locked).
    Unlock => "unlock" => "unlock",
    Eye => "eye" => "eye",
    EyeOff => "eye-off" => "eye_off",
    Close => "close" => "close",
    Check => "check" => "check",
    Plus => "plus" => "add",
    Minus => "minus" => "minus",
    ChevronDown => "chevron-down" => "chevron_down",
    ChevronUp => "chevron-up" => "chevron_up",
    ChevronLeft => "chevron-left" => "chevron_left",
    ChevronRight => "chevron-right" => "chevron_right",
    DragHandle => "drag-handle" => "drag_handle",
    Star => "star" => "star",
    Image => "image" => "picture",
    Sparkle => "sparkle" => "sparkle",
    Palette => "palette" => "palette",
    Grid => "grid" => "grid",
    List => "list" => "list",
    Collapse => "collapse" => "collapse",
    Expand => "expand" => "expand",
    Pin => "pin" => "pin",
    // File tab (Backstage)
    BackCircle => "back-circle" => "back_circle",
    SaveAs => "save-as" => "save_as",
    Account => "account" => "user",
    Recent => "recent" => "recent",
    NewFile => "new-file" => "new",
    OpenFolder => "open-folder" => "open",
    // Status bar (small, monochrome)
    NotesSmall => "notes-small" => "notes_small",
    CommentsSmall => "comments-small" => "comments_small",
    ViewNormalSmall => "view-normal-small" => "view_normal_small",
    ViewSorterSmall => "view-sorter-small" => "view_sorter_small",
    ViewReadingSmall => "view-reading-small" => "view_reading_small",
    ViewShowSmall => "view-show-small" => "view_show_small",
    FitSmall => "fit-small" => "fit_small",
    ZoomIn => "zoom-in" => "zoom_in",
    ZoomOut => "zoom-out" => "zoom_out",
    // waraq-icons v1.6.0: sections, zoom links and effects menus
    RenameSection => "rename-section" => "rename_section",
    RemoveSection => "remove-section" => "remove_section",
    CollapseAll => "collapse-all" => "collapse_all",
    ExpandAll => "expand-all" => "expand_all",
    SummaryZoom => "summary-zoom" => "summary_zoom",
    SectionZoom => "section-zoom" => "section_zoom",
    SlideZoom => "slide-zoom" => "slide_zoom",
    Shadow => "shadow" => "shadow",
    Reflection => "reflection" => "reflection",
    Glow => "glow" => "glow",
    SoftEdges => "soft-edges" => "soft_edges",
    Bevel => "bevel" => "bevel",
    Rotation3d => "rotation-3d" => "rotation_3d",
    TextTransform => "text-transform" => "text_transform",
    Regroup => "regroup" => "regroup",
    PhotoAlbum => "photo-album" => "photo_album",
    // Chart-type pictures for chart galleries, shown at 48 px or larger (16 px buttons keep the chart_* icons)
    ChartTypeArea => "chart-type-area" => "chart_type_area",
    ChartTypeAreaStacked => "chart-type-area-stacked" => "chart_type_area_stacked",
    ChartTypeAreaStacked100 => "chart-type-area-stacked-100" => "chart_type_area_stacked_100",
    ChartTypeBarClustered => "chart-type-bar-clustered" => "chart_type_bar_clustered",
    ChartTypeBarStacked => "chart-type-bar-stacked" => "chart_type_bar_stacked",
    ChartTypeBarStacked100 => "chart-type-bar-stacked-100" => "chart_type_bar_stacked_100",
    ChartTypeBoxWhisker => "chart-type-box-whisker" => "chart_type_box_whisker",
    ChartTypeBubble => "chart-type-bubble" => "chart_type_bubble",
    ChartTypeColumnClustered => "chart-type-column-clustered" => "chart_type_column_clustered",
    ChartTypeColumnStacked => "chart-type-column-stacked" => "chart_type_column_stacked",
    ChartTypeColumnStacked100 => "chart-type-column-stacked-100" => "chart_type_column_stacked_100",
    ChartTypeCombo => "chart-type-combo" => "chart_type_combo",
    ChartTypeDoughnut => "chart-type-doughnut" => "chart_type_doughnut",
    ChartTypeFunnel => "chart-type-funnel" => "chart_type_funnel",
    ChartTypeHistogram => "chart-type-histogram" => "chart_type_histogram",
    ChartTypeLine => "chart-type-line" => "chart_type_line",
    ChartTypeLineMarkers => "chart-type-line-markers" => "chart_type_line_markers",
    ChartTypeLineStacked => "chart-type-line-stacked" => "chart_type_line_stacked",
    ChartTypeLineStacked100 => "chart-type-line-stacked-100" => "chart_type_line_stacked_100",
    ChartTypeLineStacked100Markers => "chart-type-line-stacked-100-markers" => "chart_type_line_stacked_100_markers",
    ChartTypePareto => "chart-type-pareto" => "chart_type_pareto",
    ChartTypePie => "chart-type-pie" => "chart_type_pie",
    ChartTypeRadar => "chart-type-radar" => "chart_type_radar",
    ChartTypeScatter => "chart-type-scatter" => "chart_type_scatter",
    ChartTypeScatterLines => "chart-type-scatter-lines" => "chart_type_scatter_lines",
    ChartTypeStock => "chart-type-stock" => "chart_type_stock",
    ChartTypeSunburst => "chart-type-sunburst" => "chart_type_sunburst",
    ChartTypeTreemap => "chart-type-treemap" => "chart_type_treemap",
    ChartTypeWaterfall => "chart-type-waterfall" => "chart_type_waterfall",
}

/// Icons that keep their drawing in right-to-left even where the set marks them directional: text alignment names a
/// side of the box, not the reading start; playback controls point the way time runs; letters are never mirrored.
fn keeps_direction(icon: Icon, id: &str) -> bool {
    matches!(icon, Icon::AlignLeft | Icon::AlignRight)
        || id.starts_with("play")
        || id.starts_with("replay")
        || matches!(id, "square" | "record" | "screen_recording" | "rehearse_timings" | "presenter_view")
        || LETTERS.contains(&id)
}

/// The set's icons that show letters.
const LETTERS: &[&str] = &[
    "bold", "italic", "underline", "strike", "grow", "shrink", "case", "char_spacing", "text_shadow", "text_effects",
    "superscript", "subscript", "font_color", "clear_format", "add_text", "word_art", "translate", "spelling",
];

/// One shared icon.
#[derive(waraq::ui::contract::MemoProps)]
pub(crate) struct Shared {
    #[memo_props(hash = "a plain Copy enum")]
    icon: Icon,
    id: &'static str,
}

/// The pictures made so far: (id, pixels, dark, mirrored) -> texture.
type Made = HashMap<(&'static str, u32, bool, bool), TextureHandle>;

/// The set's SVG for `id` at `size` points, rasterised to `px` pixels square.
fn raster(id: &str, size: u16, px: u32, dark: bool, mirrored: bool) -> Option<ColorImage> {
    let theme = if dark { waraq_icons::Theme::Dark } else { waraq_icons::Theme::Light };
    let text = waraq_icons::svg(id, size, theme, mirrored)?;
    let tree = resvg::usvg::Tree::from_str(&text, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(px, px)?;
    let scale = px as f32 / tree.size().width().max(1.0);
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(ColorImage::from_rgba_premultiplied([px as usize, px as usize], pixmap.data()))
}

impl Icon {
    /// Paints the icon in `rect` outside a framework control (the canvas menu, drawn as SheetsWaraq draws its menus):
    /// `dark` picks the set's dark drawing, `rtl` mirrors a directional one, `faded` shows a disabled row's icon.
    pub(crate) fn paint_plain(self, painter: &Painter, rect: Rect, dark: bool, rtl: bool, faded: bool) {
        let glyph = &GLYPHS[self as usize];
        let ctx = painter.ctx();
        let square = drawn_square(rect, ctx.pixels_per_point());
        let tint = if faded { Color32::from_white_alpha(102) } else { Color32::WHITE };
        if let Some(texture) = glyph.texture(ctx, square, dark, rtl && glyph.directional()) {
            painter.image(texture.id(), square, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
        }
    }
}

impl Shared {
    /// The texture for this icon at the square's size, made once and kept in the context.
    fn texture(&self, ctx: &Context, square: Rect, dark: bool, mirrored: bool) -> Option<TextureHandle> {
        let size = square.width().round().clamp(1.0, 256.0) as u16;
        let px = (f32::from(size) * ctx.pixels_per_point()).round().max(1.0) as u32;
        let key = (self.id, px, dark, mirrored);
        let store = egui::Id::new("waraq-shared-icons");
        if let Some(t) = ctx.data_mut(|d| d.get_temp_mut_or_default::<Made>(store).get(&key).cloned()) {
            return Some(t);
        }
        let image = raster(self.id, size, px, dark, mirrored)?;
        let handle = ctx.load_texture(format!("shared-icon-{}-{px}-{dark}-{mirrored}", self.id), image, TextureOptions::LINEAR);
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Made>(store).insert(key, handle.clone()));
        Some(handle)
    }
}

/// The sides the set is drawn at; a slot a little larger shows the drawing at its own side, not stretched.
const DRAWN: [f32; 4] = [32.0, 24.0, 20.0, 16.0];

/// The square an icon is painted in: the largest drawn side that fits `rect` and is at most 4 points smaller (a
/// 36-point ribbon slot shows the 32-point drawing, a 17-point one the 16), else `rect`'s own side; centred in
/// `rect` and placed on whole pixels.
fn drawn_square(rect: Rect, ppp: f32) -> Rect {
    let side = rect.width().min(rect.height());
    let side = DRAWN.into_iter().find(|d| *d <= side && side - d <= 4.0).unwrap_or(side);
    let min = (rect.center() - egui::vec2(side, side) / 2.0) * ppp;
    Rect::from_min_size(egui::pos2(min.x.round(), min.y.round()) / ppp, egui::vec2(side, side))
}

impl Glyph for Shared {
    fn directional(&self) -> bool {
        !keeps_direction(self.icon, self.id) && waraq_icons::info(self.id).is_some_and(|i| i.directional)
    }

    /// `mirrored` is the framework's "this directional glyph is painted under right-to-left"; the set mirrors itself
    /// from it, so the icon is not flipped a second time.
    fn paint(&self, painter: &Painter, tokens: &UiTokens, rect: Rect, color: Color32, mirrored: bool) {
        let ctx = painter.ctx();
        // The interface's own mode, from its background: the dark drawings are made for a dark window.
        let bg = rgba_color(tokens.color.surface.background);
        let dark = u32::from(bg.r()) + u32::from(bg.g()) + u32::from(bg.b()) < 3 * 128;
        let square = drawn_square(rect, ctx.pixels_per_point());
        // A disabled control passes `text.disabled` as `color`; a coloured picture shows it by fading.
        let tint = if color == rgba_color(tokens.color.text.disabled) { Color32::from_white_alpha(102) } else { Color32::WHITE };
        if let Some(texture) = self.texture(ctx, square, dark, mirrored && self.directional()) {
            painter.image(texture.id(), square, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), tint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Every icon names a drawing of the set, which draws in both themes at every size; the app draws none: the
    /// count of icons without a shared drawing is zero, and no icon code is left in the crate.
    #[test]
    fn every_icon_is_drawn_by_the_shared_set() {
        let mut legacy = Vec::new();
        for &icon in Icon::ALL {
            let id = icon.shared_id();
            if waraq_icons::info(id).is_none() {
                legacy.push(format!("{icon:?} -> {id}"));
                continue;
            }
            for size in [16u16, 20, 24, 32] {
                for dark in [false, true] {
                    let image = raster(id, size, u32::from(size), dark, false).unwrap_or_else(|| panic!("{id} {size} dark={dark}"));
                    assert!(image.pixels.iter().any(|p| p.a() > 0), "{id} is empty at {size}, dark={dark}");
                }
            }
            assert_eq!(GLYPHS[icon as usize].id, id, "{icon:?}'s glyph is out of order");
        }
        assert!(legacy.is_empty(), "{} icons without a shared drawing: {legacy:?}", legacy.len());
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("icons");
        assert!(!dir.join("draw.rs").exists() && !dir.join("geometry.rs").exists(), "the app's own icon drawings are back");
    }

    /// Names round-trip and are unique (saved Quick Access Toolbars keep them).
    #[test]
    fn names_round_trip_and_are_unique() {
        let mut names = HashSet::new();
        for &icon in Icon::ALL {
            assert!(names.insert(icon.name()), "duplicate name {}", icon.name());
            assert_eq!(Icon::from_name(icon.name()), Some(icon));
        }
        assert_eq!(Icon::from_name("no-such-icon"), None);
    }

    /// Alignment, playback and letters keep their drawing in right-to-left; arrows such as Undo turn.
    #[test]
    fn mirroring_follows_the_rules() {
        let glyph = |icon: Icon| &GLYPHS[icon as usize];
        for icon in [Icon::AlignLeft, Icon::AlignRight, Icon::Play, Icon::Bold] {
            assert!(!glyph(icon).directional(), "{icon:?} must not mirror");
        }
        assert!(glyph(Icon::Undo).directional(), "Undo turns with the reading direction");
    }

    /// No button bypasses the set with an app-drawn icon id.
    #[test]
    fn no_app_drawn_icon_id_is_left() {
        fn scan(dir: &std::path::Path, bad: &mut Vec<String>) {
            for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
                if path.is_dir() {
                    scan(&path, bad);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap_or_default();
                    if text.contains(concat!("\"slideswaraq", "-")) && text.contains("IconId") {
                        bad.push(path.display().to_string());
                    }
                }
            }
        }
        let mut bad = Vec::new();
        scan(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut bad);
        assert!(bad.is_empty(), "app-drawn icon ids: {bad:?}");
    }
}
