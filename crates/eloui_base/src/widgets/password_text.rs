//! A single-line password text widget.
//!
//! [`PasswordText`] is a drop-in alternative to Masonry's
//! [`TextInput`](masonry::widgets::TextInput) for fields whose contents
//! must be obscured. It keeps the real text in a [`PlainEditor`] for editing,
//! selection and IME, and mirrors it into a second editor holding one bullet
//! per character. All geometry — text, selection and caret — is taken from
//! the masked layout, so the real text is never painted nor exposed to
//! accessibility APIs.
//!
//! Copy and cut are intentionally not handled, matching browser password
//! fields; selection still works for deletion and retyping.

use std::any::TypeId;
use std::mem::Discriminant;

use masonry::{
    TextAlign,
    accesskit::{self, Node, Role},
    core::{
        AccessCtx, AccessEvent, ArcStr, BrushIndex, ChildrenIds, CursorIcon, EventCtx, Ime,
        LayoutCtx, MeasureCtx, PaintCtx, PlainEditorAccessibility, PointerButton,
        PointerButtonEvent, PointerEvent, PointerUpdate, PropertiesMut, PropertiesRef, QueryCtx,
        RegisterCtx, StyleProperty, TextEvent, TimerKey, Update, UpdateCtx, Widget, WidgetMut,
        WidgetPod,
        keyboard::{Key, KeyState, NamedKey},
        render_text, set_accesskit_brush_properties,
    },
    imaging::Painter,
    kurbo::{Affine, Axis, Point, Rect, Size},
    layout::{AsUnit, LenReq, Length},
    parley::{self, PlainEditor, editing::Generation},
    properties::{CaretColor, ContentColor, LineBreaking, PlaceholderColor, SelectionColor},
    theme::{TEXT_SIZE_NORMAL, default_text_styles},
    util::{Duration, Instant, bounding_box_to_rect},
    widgets::Label,
};

/// The glyph drawn for each character of the password.
const MASK_CHAR: char = '\u{2022}';

/// The time for half of a cursor blink cycle.
const CURSOR_BLINK_INTERVAL: Duration = Duration::from_millis(500);
const CURSOR_BLINK_TIMER: TimerKey = TimerKey::new(0);
/// The timeout after which the cursor will stop blinking and stay solid.
const CURSOR_BLINK_TIMEOUT: Duration = Duration::from_secs(10);

/// Returns `text` without line breaks, for single-line input.
fn strip_line_breaks(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains(['\n', '\r']) {
        std::borrow::Cow::Owned(text.replace(['\n', '\r'], ""))
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// The byte offset of the `char_idx`-th char in `text`.
fn byte_of_char(text: &str, char_idx: usize) -> usize {
    if char_idx == 0 {
        return 0;
    }
    text.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

/// A single-line text input that obscures its contents with bullets.
///
/// This widget emits [`TextAction`](masonry::widgets::TextAction)s like Masonry's
/// [`TextArea<true>`](masonry::widgets::TextArea): `Changed` carries
/// the real text, `Entered` the real text on Enter, and `Cancelled` on
/// Escape. It has no child text widget; pointer events are handled
/// directly. The only child is an optional placeholder [`Label`].
///
/// When `editable` is false the field keeps its masked, selectable text but
/// rejects all edits, and reports itself read-only to accessibility.
pub struct PasswordText {
    /// The editor holding the real text; all editing operations run here.
    editor: PlainEditor<BrushIndex>,
    /// The editor holding one [`MASK_CHAR`] per character; all painting,
    /// selection and caret geometry come from its layout.
    display: PlainEditor<BrushIndex>,
    /// Maps the display editor's layout onto AccessKit nodes, so assistive
    /// technologies only ever see the masked text.
    accessibility: PlainEditorAccessibility,
    /// Placeholder text exposed to accessibility APIs.
    placeholder: ArcStr,
    /// The visible placeholder label child.
    placeholder_label: WidgetPod<Label>,
    placeholder_text: ArcStr,
    /// The generation of `editor` which we have rendered.
    rendered_generation: Generation,
    /// The text alignment for both the text and the placeholder.
    text_alignment: TextAlign,
    /// Whether the field accepts edits.
    editable: bool,
    /// Whether to clip the contained text.
    clip: bool,
    /// Whether to show the cursor when focused.
    cursor_visible: bool,
    /// When an active blink should stop.
    cursor_blink_deadline: Option<Instant>,
}

// --- MARK: BUILDERS
impl PasswordText {
    /// Creates a new editable [`PasswordText`] with the given text.
    pub fn new(text: &str) -> Self {
        let mut editor = PlainEditor::new(TEXT_SIZE_NORMAL);
        default_text_styles(editor.edit_styles());
        editor.set_text(text);
        editor.set_width(None);
        editor.set_alignment(TextAlign::Start);

        let mut display = PlainEditor::new(TEXT_SIZE_NORMAL);
        default_text_styles(display.edit_styles());
        display.set_text(&mask_text(text));
        display.set_width(None);
        display.set_alignment(TextAlign::Start);

        Self {
            editor,
            display,
            accessibility: PlainEditorAccessibility::default(),
            placeholder: "".into(),
            placeholder_label: Label::new("")
                .accessibility_hidden(true)
                .prepare()
                .with_props(LineBreaking::Clip)
                .to_pod(),
            placeholder_text: "".into(),
            rendered_generation: Generation::default(),
            text_alignment: TextAlign::Start,
            editable: true,
            clip: false,
            cursor_visible: true,
            cursor_blink_deadline: None,
        }
    }

    /// Sets whether the field accepts edits.
    ///
    /// A non-editable field still shows the masked text and supports
    /// selection, but rejects all editing keys and reports itself as
    /// read-only to accessibility.
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Sets the text alignment for both the text and the placeholder.
    pub fn with_text_alignment(mut self, text_alignment: TextAlign) -> Self {
        self.text_alignment = text_alignment;
        self.editor.set_alignment(text_alignment);
        self.display.set_alignment(text_alignment);
        self
    }

    /// The text that will be displayed when this input is empty.
    ///
    /// To modify this on an active input, use [`set_placeholder`](Self::set_placeholder).
    pub fn with_placeholder(mut self, placeholder_text: impl Into<ArcStr>) -> Self {
        let placeholder_text = placeholder_text.into();
        self.placeholder_text = placeholder_text.clone();
        self.placeholder = placeholder_text.clone();
        self.placeholder_label = Label::new(placeholder_text)
            .with_text_alignment(self.text_alignment)
            .accessibility_hidden(true)
            .prepare()
            .with_props(LineBreaking::Clip)
            .to_pod();
        self
    }

    /// Whether to clip the text to the drawn boundaries.
    ///
    /// To modify this on an active input, use [`set_clip`](Self::set_clip).
    pub fn with_clip(mut self, clip: bool) -> Self {
        self.clip = clip;
        self
    }

    /// Sets a style property for the text, returning the old value.
    ///
    /// The property is applied to both the real and the masked editor so
    /// their layouts stay consistent.
    ///
    /// Most users should prefer [`with_style`](Self::with_style) instead.
    pub fn try_with_style(
        mut self,
        property: impl Into<StyleProperty>,
    ) -> (Self, Option<StyleProperty>) {
        let old = self.insert_style_inner(property.into());
        (self, old)
    }

    /// Sets a style property for the text.
    ///
    /// The property is applied to both the real and the masked editor so
    /// their layouts stay consistent.
    pub fn with_style(mut self, property: impl Into<StyleProperty>) -> Self {
        self.insert_style_inner(property.into());
        self
    }

    /// Control word wrapping for the text.
    ///
    /// Password fields are always single-line; this is accepted for API
    /// compatibility and has no effect.
    pub fn with_word_wrap(self, _wrap_words: bool) -> Self {
        self
    }

    /// Whether to hint whilst drawing the text.
    pub fn with_hint(self, _hint: bool) -> Self {
        self
    }
}

/// The masked form of `text`: one bullet per character.
fn mask_text(text: &str) -> String {
    text.chars().map(|_| MASK_CHAR).collect()
}

impl PasswordText {
    /// Inserts a style property into both editors, returning the old value
    /// from the real editor.
    fn insert_style_inner(&mut self, property: StyleProperty) -> Option<StyleProperty> {
        if matches!(
            &property,
            StyleProperty::Brush(BrushIndex(1..))
                | StyleProperty::UnderlineBrush(Some(BrushIndex(1..)))
                | StyleProperty::StrikethroughBrush(Some(BrushIndex(1..)))
        ) {
            debug_assert!(
                false,
                "Can't set a non-zero brush index ({property:?}) on a `PasswordText`, as it only supports global styling."
            );
            return None;
        }
        let old = self.editor.edit_styles().insert(property.clone());
        self.display.edit_styles().insert(property);
        old
    }

    /// Replaces the masked text of the display editor when the real text
    /// changed, keeping their char counts in sync.
    fn sync_display_text(&mut self) {
        let masked = mask_text(self.editor.raw_text());
        if self.display.raw_text() != masked {
            self.display.set_text(&masked);
        }
    }

    /// Mirrors the real editor's selection into the display editor, mapping
    /// byte offsets through char indices since the masked text has different
    /// byte lengths.
    fn sync_display_selection(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<BrushIndex>,
    ) {
        let raw = self.editor.raw_text();
        let range = self.editor.raw_selection().text_range();
        let masked_len = MASK_CHAR.len_utf8();
        let start = raw[..range.start].chars().count() * masked_len;
        let end = raw[..range.end].chars().count() * masked_len;
        self.display
            .driver(font_cx, layout_cx)
            .select_byte_range(start, end);
    }

    /// Applies a selection made on the display editor (from pointer or
    /// accessibility input, whose coordinates refer to the masked text) back
    /// onto the real editor.
    fn sync_editor_selection_from_display(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<BrushIndex>,
    ) {
        let range = self.display.raw_selection().text_range();
        let masked_len = MASK_CHAR.len_utf8();
        let real = self.editor.raw_text();
        let start = byte_of_char(real, range.start / masked_len);
        let end = byte_of_char(real, range.end / masked_len);
        self.editor
            .driver(font_cx, layout_cx)
            .select_byte_range(start, end);
    }

    /// Runs the full display sync after any editor mutation: text, then
    /// selection.
    fn sync_display(
        &mut self,
        font_cx: &mut parley::FontContext,
        layout_cx: &mut parley::LayoutContext<BrushIndex>,
    ) {
        self.sync_display_text();
        self.sync_display_selection(font_cx, layout_cx);
    }

    /// The current text, excluding any IME preedit.
    fn current_text(&self) -> String {
        self.editor.text().into_iter().collect()
    }

    fn ime_area(&self) -> Rect {
        debug_assert!(
            self.display.try_layout().is_some(),
            "PasswordText::ime_area should only be called when the display layout is available"
        );
        bounding_box_to_rect(self.display.ime_cursor_area())
    }
}

// --- MARK: WIDGETMUT
impl PasswordText {
    /// Returns the text currently shown in the field.
    pub fn text(this: &mut WidgetMut<'_, Self>) -> String {
        this.widget.current_text()
    }

    /// Replaces the text of the field.
    ///
    /// This is likely to be disruptive if the user is focused on this widget,
    /// as it does not retain selections, and may cause undesirable interactions with IME.
    pub fn reset_text(this: &mut WidgetMut<'_, Self>, new_text: &str) {
        // If the IME is currently composing, we need to clear the compose first.
        if this.widget.editor.is_composing() {
            let (fctx, lctx) = this.ctx.text_contexts();
            this.widget.editor.driver(fctx, lctx).clear_compose();
        }
        this.widget.editor.set_text(new_text);
        let (fctx, lctx) = this.ctx.text_contexts();
        this.widget.editor.driver(fctx, lctx).move_to_text_end();
        this.widget.sync_display(fctx, lctx);
        this.ctx.request_layout();
    }

    /// Sets font styling for an active password field.
    ///
    /// [`StyleProperty::Brush`]: masonry::parley::StyleProperty::Brush
    #[track_caller]
    pub fn insert_style(
        this: &mut WidgetMut<'_, Self>,
        property: impl Into<StyleProperty>,
    ) -> Option<StyleProperty> {
        let old = this.widget.insert_style_inner(property.into());
        this.ctx.request_layout();
        old
    }

    /// [Retains](std::vec::Vec::retain) only the styles for which `f` returns true.
    ///
    /// Styles which are removed return to Parley's default values.
    /// In most cases, these are the defaults for this widget.
    ///
    /// Of note, behaviour is unspecified for unsetting the [`FontSize`](masonry::parley::StyleProperty::FontSize).
    pub fn retain_styles(
        this: &mut WidgetMut<'_, Self>,
        mut f: impl FnMut(&StyleProperty) -> bool,
    ) {
        this.widget.editor.edit_styles().retain(&mut f);
        this.widget.display.edit_styles().retain(&mut f);
        this.ctx.request_layout();
    }

    /// Removes the style with the discriminant `property`.
    ///
    /// Styles which are removed return to Parley's default values.
    /// In most cases, these are the defaults for this widget.
    ///
    /// To get the discriminant requires constructing a valid `StyleProperty` for the
    /// the desired property and passing it to [`core::mem::discriminant`].
    /// Getting this discriminant is usually possible in a `const` context.
    ///
    /// Of note, behaviour is unspecified for unsetting the [`FontSize`](masonry::parley::StyleProperty::FontSize).
    pub fn remove_style(
        this: &mut WidgetMut<'_, Self>,
        property: Discriminant<StyleProperty>,
    ) -> Option<StyleProperty> {
        let old = this.widget.editor.edit_styles().remove(property);
        this.widget.display.edit_styles().remove(property);
        this.ctx.request_layout();
        old
    }

    /// Sets whether the field accepts edits at runtime.
    pub fn set_editable(this: &mut WidgetMut<'_, Self>, editable: bool) {
        if this.widget.editable != editable {
            this.widget.editable = editable;
            this.ctx.request_accessibility_update();
        }
    }

    /// Sets the text that will be displayed when this input is empty.
    pub fn set_placeholder(this: &mut WidgetMut<'_, Self>, placeholder: impl Into<ArcStr>) {
        let placeholder = placeholder.into();
        this.widget.placeholder_text = placeholder.clone();
        this.widget.placeholder = placeholder.clone();
        Label::set_text(
            &mut this.ctx.get_mut(&mut this.widget.placeholder_label),
            placeholder,
        );
        this.ctx.request_accessibility_update();
    }

    /// Sets the text alignment for both the input text and placeholder.
    pub fn set_text_alignment(this: &mut WidgetMut<'_, Self>, text_alignment: TextAlign) {
        this.widget.text_alignment = text_alignment;
        this.widget.editor.set_alignment(text_alignment);
        this.widget.display.set_alignment(text_alignment);
        Label::set_text_alignment(
            &mut this.ctx.get_mut(&mut this.widget.placeholder_label),
            text_alignment,
        );
        this.ctx.request_layout();
    }

    /// Whether to clip the text to the drawn boundaries.
    ///
    /// The runtime equivalent of [`with_clip`](Self::with_clip).
    pub fn set_clip(this: &mut WidgetMut<'_, Self>, clip: bool) {
        this.widget.clip = clip;
        this.ctx.request_layout();
    }

    /// Sets the selection to the given byte range of the real text.
    ///
    /// No-op if either index is not a char boundary.
    pub fn select_byte_range(this: &mut WidgetMut<'_, Self>, start: usize, end: usize) {
        let (fctx, lctx) = this.ctx.text_contexts();
        this.widget
            .editor
            .driver(fctx, lctx)
            .select_byte_range(start, end);
        this.widget.sync_display(fctx, lctx);
        this.ctx.request_render();
    }
}

impl masonry::core::UsesProperty<CaretColor> for PasswordText {}
impl masonry::core::UsesProperty<ContentColor> for PasswordText {}
impl masonry::core::UsesProperty<SelectionColor> for PasswordText {}
impl masonry::core::UsesProperty<PlaceholderColor> for PasswordText {}

// --- MARK: IMPL WIDGET
impl Widget for PasswordText {
    type Action = masonry::widgets::TextAction;

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if self.editor.is_composing() {
            return;
        }

        match event {
            PointerEvent::Down(PointerButtonEvent {
                button: None | Some(PointerButton::Primary),
                state,
                ..
            }) => {
                if !self.editable {
                    return;
                }
                let cursor_pos = ctx.local_position(state.position);
                let (fctx, lctx) = ctx.text_contexts();
                // Pointer coordinates refer to the masked layout, so selection
                // ops run on the display editor and are mapped back.
                {
                    let mut drv = self.display.driver(fctx, lctx);
                    match state.count {
                        2 => drv.select_word_at_point(cursor_pos.x as f32, cursor_pos.y as f32),
                        3 => {
                            drv.select_hard_line_at_point(cursor_pos.x as f32, cursor_pos.y as f32);
                        }
                        _ => {
                            if state.modifiers.shift() {
                                drv.shift_click_extension(cursor_pos.x as f32, cursor_pos.y as f32);
                            } else {
                                drv.move_to_point(cursor_pos.x as f32, cursor_pos.y as f32);
                            }
                        }
                    }
                }
                self.sync_editor_selection_from_display(fctx, lctx);
                let new_generation = self.editor.generation();
                if new_generation != self.rendered_generation {
                    ctx.request_render();
                    ctx.set_ime_area(self.ime_area());
                    self.rendered_generation = new_generation;
                }
                ctx.request_focus();
                ctx.capture_pointer();
            }
            PointerEvent::Move(PointerUpdate { current, .. }) if ctx.is_active() => {
                if !self.editable {
                    return;
                }
                let cursor_pos = ctx.local_position(current.position);
                let (fctx, lctx) = ctx.text_contexts();
                self.display
                    .driver(fctx, lctx)
                    .extend_selection_to_point(cursor_pos.x as f32, cursor_pos.y as f32);
                self.sync_editor_selection_from_display(fctx, lctx);
                let new_generation = self.editor.generation();
                if new_generation != self.rendered_generation {
                    ctx.request_render();
                    ctx.set_ime_area(self.ime_area());
                    self.rendered_generation = new_generation;
                }
            }
            _ => {}
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if ctx.is_window_focused()
            && ctx.is_focus_target()
            && !matches!(event, TextEvent::WindowFocusChange(false))
        {
            if !self.cursor_visible {
                self.cursor_visible = true;
                ctx.request_paint_only();
            }
            self.cursor_blink_deadline = Some(ctx.now() + CURSOR_BLINK_TIMEOUT);
            ctx.set_timer(CURSOR_BLINK_TIMER, CURSOR_BLINK_INTERVAL);
        } else {
            self.cursor_blink_deadline = None;
            ctx.cancel_timer(CURSOR_BLINK_TIMER);
        }

        match event {
            TextEvent::Keyboard(key_event) => {
                if key_event.state != KeyState::Down || self.editor.is_composing() {
                    return;
                }
                let (shift, action_mod) = (
                    key_event.modifiers.shift(),
                    if cfg!(target_os = "macos") {
                        key_event.modifiers.meta()
                    } else {
                        key_event.modifiers.ctrl()
                    },
                );
                let (fctx, lctx) = ctx.text_contexts();
                // Whether the text was changed.
                let mut edited = false;
                match &key_event.key {
                    Key::Character(a) if action_mod && a.as_str().eq_ignore_ascii_case("a") => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if shift {
                            drv.collapse_selection();
                        } else {
                            drv.select_all();
                        }
                    }
                    Key::Named(NamedKey::ArrowLeft) => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if action_mod {
                            if shift {
                                drv.select_word_left();
                            } else {
                                drv.move_word_left();
                            }
                        } else if shift {
                            drv.select_left();
                        } else {
                            drv.move_left();
                        }
                    }
                    Key::Named(NamedKey::ArrowRight) => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if action_mod {
                            if shift {
                                drv.select_word_right();
                            } else {
                                drv.move_word_right();
                            }
                        } else if shift {
                            drv.select_right();
                        } else {
                            drv.move_right();
                        }
                    }
                    Key::Named(NamedKey::ArrowUp) => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if shift {
                            drv.select_up();
                        } else {
                            drv.move_up();
                        }
                    }
                    Key::Named(NamedKey::ArrowDown) => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if shift {
                            drv.select_down();
                        } else {
                            drv.move_down();
                        }
                    }
                    Key::Named(NamedKey::Home) => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if action_mod {
                            if shift {
                                drv.select_to_text_start();
                            } else {
                                drv.move_to_text_start();
                            }
                        } else if shift {
                            drv.select_to_line_start();
                        } else {
                            drv.move_to_line_start();
                        }
                    }
                    Key::Named(NamedKey::End) => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if action_mod {
                            if shift {
                                drv.select_to_text_end();
                            } else {
                                drv.move_to_text_end();
                            }
                        } else if shift {
                            drv.select_to_line_end();
                        } else {
                            drv.move_to_line_end();
                        }
                    }
                    Key::Named(NamedKey::Delete) if self.editable => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if action_mod {
                            drv.delete_word();
                        } else {
                            drv.delete();
                        }
                        edited = true;
                    }
                    Key::Named(NamedKey::Backspace) if self.editable => {
                        let mut drv = self.editor.driver(fctx, lctx);
                        if action_mod {
                            drv.backdelete_word();
                        } else {
                            drv.backdelete();
                        }
                        edited = true;
                    }
                    Key::Character(sp) if self.editable && sp.as_str() == " " => {
                        self.editor
                            .driver(fctx, lctx)
                            .insert_or_replace_selection(" ");
                        edited = true;
                    }
                    Key::Named(NamedKey::Enter) => {
                        ctx.submit_action::<Self::Action>(masonry::widgets::TextAction::Entered(
                            self.current_text(),
                        ));
                    }
                    Key::Named(NamedKey::Tab) => {
                        // Intentionally do nothing so that tabbing works.
                        return;
                    }
                    Key::Named(NamedKey::Escape) => {
                        ctx.submit_action::<Self::Action>(masonry::widgets::TextAction::Cancelled);
                    }
                    Key::Character(text) if self.editable => {
                        let text = strip_line_breaks(text);
                        self.editor
                            .driver(fctx, lctx)
                            .insert_or_replace_selection(&text);
                        edited = true;
                    }
                    _ => {
                        // Do nothing, don't set as handled.
                        return;
                    }
                }
                ctx.set_handled();
                {
                    let (fctx, lctx) = ctx.text_contexts();
                    self.sync_display(fctx, lctx);
                }
                let new_generation = self.editor.generation();
                if new_generation != self.rendered_generation {
                    if edited {
                        ctx.submit_action::<Self::Action>(masonry::widgets::TextAction::Changed(
                            self.current_text(),
                        ));
                        ctx.request_layout();
                    } else {
                        ctx.request_render();
                        ctx.set_ime_area(self.ime_area());
                    }
                    self.rendered_generation = new_generation;
                }
            }

            TextEvent::WindowFocusChange(_) => {
                // To use a different selection color when unfocused.
                ctx.request_paint_only();
            }

            TextEvent::Ime(e) => {
                let (fctx, lctx) = ctx.text_contexts();

                // Whether the returned text has changed.
                // We don't send a TextChanged when the preedit changes
                let mut edited = false;
                match e {
                    Ime::Disabled => {
                        self.editor.driver(fctx, lctx).clear_compose();
                    }
                    Ime::Preedit(text, cursor) => {
                        if text.is_empty() {
                            self.editor.driver(fctx, lctx).clear_compose();
                        } else {
                            self.editor.driver(fctx, lctx).set_compose(text, *cursor);
                        }
                        edited = true;
                    }
                    Ime::Commit(text) => {
                        let text = strip_line_breaks(text);
                        self.editor
                            .driver(fctx, lctx)
                            .insert_or_replace_selection(&text);
                        edited = true;
                    }
                    Ime::Enabled => {}
                }

                ctx.set_handled();
                {
                    let (fctx, lctx) = ctx.text_contexts();
                    self.sync_display(fctx, lctx);
                }
                if edited {
                    ctx.submit_action::<Self::Action>(masonry::widgets::TextAction::Changed(
                        self.current_text(),
                    ));
                }

                let new_generation = self.editor.generation();
                if new_generation != self.rendered_generation {
                    ctx.request_layout();
                    self.rendered_generation = new_generation;
                }
            }

            TextEvent::ClipboardPaste(text) => {
                if self.editable {
                    let (fctx, lctx) = ctx.text_contexts();
                    let text = strip_line_breaks(text);
                    self.editor
                        .driver(fctx, lctx)
                        .insert_or_replace_selection(&text);
                    self.sync_display(fctx, lctx);

                    let new_generation = self.editor.generation();
                    if new_generation != self.rendered_generation {
                        ctx.submit_action::<Self::Action>(masonry::widgets::TextAction::Changed(
                            self.current_text(),
                        ));
                        ctx.request_layout();
                        self.rendered_generation = new_generation;
                    }
                }
            }
        }
    }

    fn accepts_focus(&self) -> bool {
        self.editable
    }

    fn accepts_text_input(&self) -> bool {
        self.editable
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if event.action == accesskit::Action::SetTextSelection {
            if self.editor.is_composing() || !self.editable {
                return;
            }

            if let Some(accesskit::ActionData::SetTextSelection(selection)) = &event.data {
                let (fctx, lctx) = ctx.text_contexts();
                // Access selection offsets refer to the masked text the
                // accessibility tree exposes, so apply them on the display
                // editor and map back to the real text.
                {
                    let mut drv = self.display.driver(fctx, lctx);
                    self.accessibility
                        .select_from_access_selection(&mut drv, selection);
                }
                self.sync_editor_selection_from_display(fctx, lctx);
                let new_generation = self.editor.generation();
                if new_generation != self.rendered_generation {
                    ctx.request_render();
                    ctx.set_ime_area(self.ime_area());
                    self.rendered_generation = new_generation;
                }
            }
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.placeholder_label);
    }

    fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId) {
        CaretColor::prop_changed(ctx, property_type);
        ContentColor::prop_changed(ctx, property_type);
        SelectionColor::prop_changed(ctx, property_type);
        if property_type == TypeId::of::<PlaceholderColor>() {
            ctx.mutate_self_later(|mut input| {
                let mut input = input.downcast::<Self>();
                let color = input.get_prop::<PlaceholderColor>().color;
                let mut label = input.ctx.get_mut(&mut input.widget.placeholder_label);
                label.insert_prop(ContentColor::new(color));
            });
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::FontsChanged => {
                // HACK: We force the editors to relayout by pretending to edit the styles.
                let _ = self.editor.edit_styles();
                let _ = self.display.edit_styles();
                ctx.request_layout();
            }
            Update::WidgetAdded => {
                // FIXME - Find more elegant way to propagate property to child.
                ctx.mutate_self_later(|mut input| {
                    let mut input = input.downcast::<Self>();
                    let color = input.get_prop::<PlaceholderColor>().color;
                    let mut label = input.ctx.get_mut(&mut input.widget.placeholder_label);
                    label.insert_prop(ContentColor::new(color));
                });
            }
            Update::FocusChanged(true) => {
                self.cursor_visible = true;
                if ctx.is_window_focused() {
                    self.cursor_blink_deadline = Some(ctx.now() + CURSOR_BLINK_TIMEOUT);
                    ctx.set_timer(CURSOR_BLINK_TIMER, CURSOR_BLINK_INTERVAL);
                }
                ctx.request_render();
            }
            Update::FocusChanged(false) | Update::DisabledChanged(_) => {
                self.cursor_blink_deadline = None;
                ctx.cancel_timer(CURSOR_BLINK_TIMER);
                ctx.request_render();
            }
            Update::TimerFired(CURSOR_BLINK_TIMER) => {
                let Some(deadline) = self.cursor_blink_deadline.take() else {
                    return;
                };
                if !ctx.is_window_focused() || !ctx.is_focus_target() {
                    return;
                }

                let remaining = deadline.saturating_duration_since(ctx.now());
                let visible = remaining.is_zero() || !self.cursor_visible;
                if self.cursor_visible != visible {
                    self.cursor_visible = visible;
                    ctx.request_paint_only();
                }
                if !remaining.is_zero() {
                    ctx.set_timer(CURSOR_BLINK_TIMER, CURSOR_BLINK_INTERVAL.min(remaining));
                    self.cursor_blink_deadline = Some(deadline);
                }
            }
            _ => {}
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let (fctx, lctx) = ctx.text_contexts();
        self.sync_display(fctx, lctx);
        let layout = self.display.layout(fctx, lctx);
        let text_size = Size::new(layout.full_width() as f64, layout.height() as f64);
        text_size.get_coord(axis).px()
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let (fctx, lctx) = ctx.text_contexts();
        self.sync_display(fctx, lctx);
        let layout = self.display.layout(fctx, lctx);

        let line_count = layout.len();
        if line_count > 0 {
            let line_first = layout.get(0).unwrap();
            let line_last = layout.get(line_count - 1).unwrap();
            let first_baseline = line_first.metrics().baseline as f64;
            let last_baseline = line_last.metrics().baseline as f64;
            ctx.set_baselines(first_baseline, last_baseline);
        } else {
            ctx.clear_baselines();
        }

        ctx.set_ime_area(self.ime_area());

        let text_is_empty = self.editor.raw_text().is_empty();
        ctx.set_stashed(&mut self.placeholder_label, !text_is_empty);
        if text_is_empty {
            ctx.run_layout(&mut self.placeholder_label, size);
            ctx.place_child(&mut self.placeholder_label, Point::ORIGIN);
        }

        if self.clip {
            ctx.set_clip_path(size.to_rect());
        } else {
            ctx.clear_clip_path();
        }
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let layout = if let Some(layout) = self.display.try_layout() {
            layout
        } else {
            debug_assert!(false, "Widget `layout` should have happened before paint");
            let (fctx, lctx) = ctx.text_contexts();
            self.display.refresh_layout(fctx, lctx);
            self.display.try_layout().unwrap()
        };
        if ctx.is_focus_target() {
            let (caret_color, selection_color) = {
                let cache = ctx.property_cache();
                (
                    props.get::<CaretColor>(cache).color,
                    props.get::<SelectionColor>(cache).color,
                )
            };
            for (rect, _) in self.display.selection_geometry().iter() {
                let rect = bounding_box_to_rect(*rect);
                painter.fill(rect, selection_color).draw();
            }
            if let Some(cursor) = self.display.cursor_geometry(1.5)
                && self.cursor_visible
                && ctx.is_window_focused()
            {
                let rect = bounding_box_to_rect(cursor);
                painter.fill(rect, caret_color).draw();
            };
        }

        let cache = ctx.property_cache();
        let text_color = props.get::<ContentColor>(cache);

        render_text(
            painter,
            Affine::IDENTITY,
            layout,
            &[text_color.color.into()],
            false,
        );
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Text
    }

    fn accessibility_role(&self) -> Role {
        Role::TextInput
    }

    fn accessibility(
        &mut self,
        ctx: &mut AccessCtx<'_>,
        props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if !self.editable {
            node.set_read_only();
        }
        if !self.placeholder.is_empty() {
            node.set_placeholder(self.placeholder.to_string());
        }

        let cache = ctx.property_cache();
        let text_color = props.get::<ContentColor>(cache);
        let text_origin_in_border_box_space = Point::ORIGIN + ctx.border_box_translation();

        let updated = self.accessibility.build_nodes(
            &self.display,
            ctx.tree_update(),
            node,
            AccessCtx::next_node_id,
            text_origin_in_border_box_space.x,
            text_origin_in_border_box_space.y,
            |node, style| set_accesskit_brush_properties(node, style, &[text_color.color.into()]),
        );

        let Some(()) = updated else {
            // We always perform layout before accessibility, so this panic should be unreachable.
            debug_assert!(
                false,
                "Could not generate accessibility nodes for password text"
            );
            return;
        };
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.placeholder_label.id()])
    }

    fn get_debug_text(&self) -> Option<String> {
        Some("(password)".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::widgets::test_support;
    use masonry::core::{
        PointerButton, TextEvent,
        keyboard::{Key, NamedKey},
    };
    use masonry::widgets::TextAction;

    #[test]
    fn accessibility_masks_password_value() {
        let mut harness = test_support::harness(PasswordText::new("s3cret"));
        harness.redraw();
        let node = harness
            .access_node(harness.root_tag())
            .expect("password text should have an access node");
        assert_eq!(node.role(), Role::TextInput);
        assert_eq!(node.value().as_deref(), Some("••••••"));
    }

    #[test]
    fn display_editor_masks_real_text() {
        let input = PasswordText::new("s3cret");
        assert_eq!(input.editor.raw_text(), "s3cret");
        assert_eq!(input.display.raw_text(), "••••••");

        // Multi-byte characters still mask to one bullet each.
        let input = PasswordText::new("héllo");
        assert_eq!(input.display.raw_text(), "•••••");
    }

    #[test]
    fn typing_edits_real_text_and_masks_display() {
        let mut harness = test_support::harness(PasswordText::new("ab"));
        let tag = harness.root_tag();

        harness.mouse_move_to_unchecked(tag);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));

        let (action, _) = harness.pop_action::<TextAction>().expect("changed action");
        assert_eq!(action, TextAction::Changed("abx".into()));

        let widget = harness.root_widget();
        assert_eq!(widget.editor.raw_text(), "abx");
        assert_eq!(widget.display.raw_text(), "•••");
    }

    #[test]
    fn backspace_removes_real_character_and_its_mask() {
        let mut harness = test_support::harness(PasswordText::new("abc"));
        let tag = harness.root_tag();

        harness.mouse_move_to_unchecked(tag);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));

        let (action, _) = harness.pop_action::<TextAction>().expect("changed action");
        assert_eq!(action, TextAction::Changed("ab".into()));
        let widget = harness.root_widget();
        assert_eq!(widget.display.raw_text(), "••");
    }

    #[test]
    fn non_editable_field_rejects_typing_but_keeps_masked_text() {
        let mut harness = test_support::harness(PasswordText::new("secret").editable(false));
        let tag = harness.root_tag();

        harness.mouse_move_to_unchecked(tag);
        harness.mouse_button_press(Some(PointerButton::Primary));
        harness.mouse_button_release(Some(PointerButton::Primary));
        harness.process_text_event(TextEvent::key_down(Key::Character("x".into())));
        harness.process_text_event(TextEvent::key_down(Key::Named(NamedKey::Backspace)));

        assert!(harness.pop_action_erased().is_none());
        let widget = harness.root_widget();
        assert_eq!(widget.editor.raw_text(), "secret");
        assert_eq!(widget.display.raw_text(), "••••••");
    }

    #[test]
    fn reset_text_resyncs_masked_display() {
        let mut harness = test_support::harness(PasswordText::new("old"));
        harness.edit_root_widget(|mut input| {
            PasswordText::reset_text(&mut input, "newer");
        });
        let widget = harness.root_widget();
        assert_eq!(widget.editor.raw_text(), "newer");
        assert_eq!(widget.display.raw_text(), "•••••");
    }
}
