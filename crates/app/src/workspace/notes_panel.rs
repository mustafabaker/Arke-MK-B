//! MK-B: the notes side panel (`arke_mkb::notes` holds the data).
//!
//! A note belongs to one file or folder path and may carry tags. Clicking a recent note opens
//! its folder and selects the item. Everything stays in `notes.json` under the MK-B data folder.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable as _, MouseButton, Window, div, prelude::*,
    svg,
};
use rust_i18n::t;

use super::settings_panel::text_button;
use super::{NotesPanel, Workspace};
use crate::assets::Icon;
use crate::text_input::{InputEvent, TextInput};
use crate::theme;
use arke_core::NavKind;

impl Workspace {
    /// Toolbar button or `Ctrl+Alt+K`: opens the panel for the current selection.
    pub(super) fn toggle_notes_panel(
        &mut self,
        _: &NotesPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notes_open = !self.notes_open;
        if self.notes_open {
            self.notes_store = arke_mkb::notes::NoteStore::load();
            self.refresh_notes_target(cx);
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    fn close_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notes_open = false;
        self.focus_active(window, cx);
        cx.notify();
    }

    /// Points the panel at the first selected path, or the active folder when nothing is selected.
    pub(super) fn refresh_notes_target(&mut self, cx: &mut Context<Self>) {
        let view = self.active_view().clone();
        let path = view
            .read(cx)
            .selected_paths()
            .into_iter()
            .next()
            .or_else(|| view.read(cx).current_path().map(PathBuf::from));
        self.notes_target = path;
        let text = self
            .notes_target
            .as_deref()
            .and_then(|path| self.notes_store.get(&path.to_string_lossy()))
            .map(|note| note.text.clone())
            .unwrap_or_default();
        self.notes_text
            .update(cx, |input, cx| input.set_text(text, cx));
    }

    /// Typing in the notes panel: Enter in the tag box adds a colour tag to the target.
    pub(super) fn on_notes_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::Confirm) {
            return;
        }
        if input.focus_handle(cx) != self.notes_tag.focus_handle(cx) {
            return;
        }
        let tag = self.notes_tag.read(cx).text().trim().to_owned();
        let Some(path) = self.notes_target.clone() else {
            return;
        };
        let key = path.to_string_lossy().into_owned();
        if tag.is_empty() || !self.notes_store.tag(&key, &tag) {
            return;
        }
        // Also assign the shared colour tag so it shows in the file list.
        let mut tags = arke_mkb::tags::TagStore::load();
        tags.assign(&arke_mkb::tags::path_key(&key), &tag);
        let _ = tags.save();
        self.notes_tag
            .update(cx, |input, cx| input.set_text("", cx));
        let _ = self.notes_store.save();
        cx.notify();
    }

    fn save_note(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.notes_target.clone() else {
            return;
        };
        let text = self.notes_text.read(cx).text().to_owned();
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let key = path.to_string_lossy().into_owned();
        if self.notes_store.set(&key, &text, now) {
            if let Err(err) = self.notes_store.save() {
                self.show_notice(err.to_string(), true, cx);
                return;
            }
        }
        self.show_notice(t!("mkb_notes.saved").to_string(), false, cx);
    }

    fn delete_note(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.notes_target.clone() else {
            return;
        };
        let key = path.to_string_lossy().into_owned();
        if self.notes_store.remove(&key) {
            let _ = self.notes_store.save();
            self.notes_text
                .update(cx, |input, cx| input.set_text("", cx));
        }
        self.show_notice(t!("mkb_notes.deleted").to_string(), false, cx);
    }

    /// Opens the folder of a recent note and selects its file.
    fn jump_to_note(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.notes_target = Some(path.clone());
        if let Some(parent) = path.parent() {
            let name = path
                .file_name()
                .map(|n| Arc::from(n.to_string_lossy().into_owned()));
            self.active_view().update(cx, |view, cx| {
                view.navigate_selecting(parent.to_path_buf(), NavKind::New, name, cx);
            });
        }
        let text = self
            .notes_store
            .get(&path.to_string_lossy())
            .map(|note| note.text.clone())
            .unwrap_or_default();
        self.notes_text
            .update(cx, |input, cx| input.set_text(text, cx));
        self.focus_active(window, cx);
        cx.notify();
    }

    /// The notes panel over the window's right edge; nothing while closed.
    pub(super) fn render_notes_panel(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.notes_open {
            return None;
        }
        let query = self.notes_query.read(cx).text().to_owned();
        let recent = self.notes_store.recent(&query);
        let target = self
            .notes_target
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_default();

        let mut list = div()
            .id("notes-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.notes_scroll)
            .px(theme::s_16())
            .py(theme::s_12())
            .flex()
            .flex_col()
            .gap(theme::s_8());
        if recent.is_empty() {
            list = list.child(
                div()
                    .text_size(theme::fs_13())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_notes.empty").to_string()),
            );
        }
        for note in recent {
            let path = PathBuf::from(note.path.clone());
            let label = path
                .file_name()
                .map_or_else(|| note.path.clone(), |n| n.to_string_lossy().into_owned());
            let preview = note.text.lines().next().unwrap_or("").to_owned();
            let tags = note.tags.join(" · ");
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme::s_4())
                    .rounded(theme::r_8())
                    .border_1()
                    .border_color(theme::line())
                    .bg(theme::surface())
                    .px(theme::s_12())
                    .py(theme::s_8())
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &gpui::MouseDownEvent, window, cx| {
                            this.jump_to_note(path.clone(), window, cx);
                        }),
                    )
                    .child(
                        div()
                            .text_size(theme::fs_13())
                            .text_color(theme::text())
                            .child(label),
                    )
                    .when(!preview.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(theme::fs_12())
                                .text_color(theme::text_muted())
                                .child(preview),
                        )
                    })
                    .when(!tags.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(theme::fs_12())
                                .text_color(theme::signal())
                                .child(tags),
                        )
                    }),
            );
        }

        let mut footer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme::s_8())
            .px(theme::s_16())
            .py(theme::s_12())
            .border_t_1()
            .border_color(theme::line())
            .child(text_button(
                "notes-save",
                t!("mkb_notes.save"),
                cx.listener(|this, _: &ClickEvent, _, cx| this.save_note(cx)),
            ))
            .child(text_button(
                "notes-delete",
                t!("mkb_notes.delete"),
                cx.listener(|this, _: &ClickEvent, _, cx| this.delete_note(cx)),
            ));
        if !target.is_empty() {
            footer = footer.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::signal())
                    .child(t!("mkb_notes.has_note")),
            );
        }

        Some(
            div()
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .w(theme::scaled_px(400.))
                .flex()
                .flex_col()
                .occlude()
                .bg(theme::overlay())
                .border_l_1()
                .border_color(theme::line())
                .shadow(theme::elev_float())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .px(theme::s_16())
                        .py(theme::s_12())
                        .border_b_1()
                        .border_color(theme::line())
                        .child(
                            svg()
                                .path(Icon::Note.path())
                                .size(theme::icon())
                                .flex_none()
                                .text_color(theme::signal()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(theme::fs_14())
                                        .child(t!("mkb_notes.title").to_string()),
                                )
                                .child(
                                    div()
                                        .text_size(theme::fs_12())
                                        .text_color(theme::text_muted())
                                        .child(t!("mkb_notes.subtitle").to_string()),
                                ),
                        )
                        .child(div().flex_1())
                        .child(text_button(
                            "notes-close",
                            t!("mkb_notes.close"),
                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.close_notes(window, cx);
                            }),
                        )),
                )
                .child(
                    div()
                        .px(theme::s_16())
                        .pt(theme::s_8())
                        .pb(theme::s_8())
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(if target.is_empty() {
                            t!("mkb_notes.no_target").to_string()
                        } else {
                            t!("mkb_notes.target", path = target).to_string()
                        }),
                )
                .child(
                    div()
                        .px(theme::s_16())
                        .pb(theme::s_8())
                        .flex()
                        .flex_col()
                        .gap(theme::s_8())
                        .child(
                            crate::components::field_frame(false)
                                .h(theme::scaled_px(140.))
                                .child(self.notes_text.clone()),
                        )
                        .child(crate::components::field_frame(false).child(self.notes_tag.clone())),
                )
                .child(
                    div().px(theme::s_16()).pb(theme::s_12()).child(
                        crate::components::field_frame(false).child(self.notes_query.clone()),
                    ),
                )
                .child(
                    div()
                        .px(theme::s_16())
                        .pb(theme::s_8())
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(t!("mkb_notes.recent").to_string()),
                )
                .child(list)
                .child(footer)
                .into_any_element(),
        )
    }
}
