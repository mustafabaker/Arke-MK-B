//! MK-B: the AI chat side panel. A docked panel on the window's right edge: the active folder
//! and selection go to the configured cloud AI as names only, attachments go as image parts or
//! extracted text, and a reply may carry a JSON plan (move/mkdir/rename) that the user applies
//! or rejects entry by entry. Nothing runs automatically.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{
    AnyElement, ClickEvent, Context, Entity, Focusable as _, MouseButton, Window, div, prelude::*,
    svg,
};

use super::settings_panel::text_button;
use super::text_search;
use super::{AiChatPanel, Workspace};
use crate::assets::Icon;
use crate::text_input::{InputEvent, TextInput};
use rust_i18n::t;

use crate::theme;

/// One entry of a reply's action plan, awaiting the user's apply/reject.
#[derive(Clone)]
pub(super) struct PlanEntry {
    desc: String,
    action: arke_mkb::ai_prompts::AiAction,
    state: PlanState,
}

#[derive(Clone, PartialEq)]
enum PlanState {
    Pending,
    Applying,
    Applied(String),
    Rejected,
    Failed(String),
}

/// One transcript message; assistant messages may carry a plan parsed from their reply.
#[derive(Clone)]
pub(super) struct ChatMsg {
    mine: bool,
    text: String,
    plan: Vec<PlanEntry>,
    /// Folder the context was taken from (plan actions are confined to it).
    folder: Option<PathBuf>,
}

impl Workspace {
    /// Command palette / `Ctrl+Alt+A`: toggles the chat panel, focusing its input when opened.
    pub(super) fn toggle_ai_chat_panel(
        &mut self,
        _: &AiChatPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ai_chat_open = !self.ai_chat_open;
        if self.ai_chat_open {
            window.focus(&self.ai_chat_input.focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// Enter sends, Esc closes the panel.
    pub(super) fn on_ai_chat_input(
        &mut self,
        _input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Confirm => {
                self.send_ai_chat_message(None, cx);
                window.focus(&self.ai_chat_input.focus_handle(cx), cx);
            }
            InputEvent::Cancel => {
                self.ai_chat_open = false;
                self.focus_active(window, cx);
                cx.notify();
            }
            InputEvent::Changed => {}
        }
    }

    /// Typing in the chat search box: updates the highlight query. Enter steps forward.
    pub(super) fn on_ai_chat_search_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Changed => {
                self.ai_chat_query = input.read(cx).text().to_owned();
                self.ai_chat_match = None;
                cx.notify();
            }
            InputEvent::Confirm => self.ai_chat_step_match(true, cx),
            _ => {}
        }
    }

    /// Moves to the next (`forward`) or previous match and scrolls it into view.
    fn ai_chat_step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let lines: Vec<&str> = self
            .ai_chat_messages
            .iter()
            .map(|m| m.text.as_str())
            .collect();
        let Some((piece, offset)) = text_search::step_match(
            &mut self.ai_chat_match,
            &lines,
            &self.ai_chat_query,
            forward,
        ) else {
            cx.notify();
            return;
        };
        let card = self.ai_chat_bounds.borrow().get(piece).copied().flatten();
        let top = self
            .ai_chat_select
            .spot_position(piece, offset)
            .map(|position| position.y)
            .or_else(|| card.map(|bounds| bounds.top()));
        if let Some(top) = top {
            text_search::scroll_to(&self.ai_chat_scroll, top);
        }
        cx.notify();
    }

    /// Copies the text selected by dragging in the transcript.
    fn copy_ai_chat_selection(&mut self, cx: &mut Context<Self>) {
        let Some((from, to)) = self.ai_chat_select.selected() else {
            self.show_notice(t!("mkb_chat.copy_empty").to_string(), true, cx);
            return;
        };
        let text = self.ai_chat_select.recorded_text(from, to);
        if text.trim().is_empty() {
            self.show_notice(t!("mkb_chat.copy_blank").to_string(), true, cx);
            return;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.show_notice(t!("mkb_chat.copied_selection").to_string(), false, cx);
    }

    /// Appends an answer that arrived on a worker thread (`api_host::post_ai_chat_reply`),
    /// parsing any action plan it carries into pending entries.
    pub(crate) fn append_ai_chat_reply(
        &mut self,
        text: String,
        failed: bool,
        cx: &mut Context<Self>,
    ) {
        self.ai_chat_busy = false;
        let (shown, plan) = if failed {
            (t!("mkb_chat.failed", text = text).to_string(), Vec::new())
        } else {
            let plan = arke_mkb::ai_prompts::parse_action_plan(&text)
                .into_iter()
                .map(|action| PlanEntry {
                    desc: action.describe(),
                    action,
                    state: PlanState::Pending,
                })
                .collect();
            (arke_mkb::ai_prompts::strip_action_block(&text), plan)
        };
        let folder = self
            .ai_chat_messages
            .iter()
            .rev()
            .find(|m| m.mine)
            .and_then(|m| m.folder.clone());
        self.ai_chat_messages.push(ChatMsg {
            mine: false,
            text: shown,
            plan,
            folder,
        });
        cx.notify();
    }

    /// Marks one plan entry from its worker-thread result (`api_host::post_ai_plan_result`).
    pub(crate) fn mark_ai_plan_result(
        &mut self,
        message: usize,
        entry: usize,
        ok: bool,
        note: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(plan_entry) = self
            .ai_chat_messages
            .get_mut(message)
            .and_then(|m| m.plan.get_mut(entry))
        {
            plan_entry.state = if ok {
                PlanState::Applied(note.clone())
            } else {
                PlanState::Failed(note.clone())
            };
        }
        if !ok {
            self.show_notice(note, true, cx);
        }
        cx.notify();
    }

    /// Applies one pending plan entry on a worker thread (the user approved it).
    fn apply_ai_plan_entry(&mut self, message: usize, entry: usize, cx: &mut Context<Self>) {
        let Some(msg) = self.ai_chat_messages.get(message) else {
            return;
        };
        let Some(plan_entry) = msg.plan.get(entry) else {
            return;
        };
        if !matches!(plan_entry.state, PlanState::Pending) {
            return;
        }
        let Some(folder) = msg.folder.clone() else {
            if let Some(e) = self.ai_chat_messages[message].plan.get_mut(entry) {
                e.state = PlanState::Failed(t!("mkb_chat.no_folder").to_string());
            }
            cx.notify();
            return;
        };
        let action = plan_entry.action.clone();
        self.ai_chat_messages[message].plan[entry].state = PlanState::Applying;
        cx.notify();
        std::thread::spawn(move || {
            let (ok, note) = match crate::mkb_actions::execute_ai_action(&folder, &action) {
                Ok(note) => (true, note),
                Err(err) => (false, err),
            };
            crate::api_host::post_ai_plan_result(message, entry, ok, note);
        });
    }

    /// Sends one message (typed, or a preset chip) with the folder/selection context snapshot
    /// taken now, plus any pending attachments; the answer returns via `append_ai_chat_reply`.
    fn send_ai_chat_message(&mut self, preset: Option<String>, cx: &mut Context<Self>) {
        if self.ai_chat_busy {
            return;
        }
        let text = match preset {
            Some(text) => text,
            None => {
                let text = self.ai_chat_input.read(cx).text().trim().to_owned();
                if text.is_empty() {
                    return;
                }
                self.ai_chat_input
                    .update(cx, |input, cx| input.set_text("", cx));
                text
            }
        };
        let view = self.active_view().clone();
        let (folder_name, names, selected) = view.read(cx).ai_chat_context();
        let folder_path = view.read(cx).current_path().map(PathBuf::from);
        let history: Vec<(bool, String)> = self
            .ai_chat_messages
            .iter()
            .rev()
            .take(12)
            .rev()
            .map(|m| (m.mine, m.text.clone()))
            .collect();
        let attachments = std::mem::take(&mut self.ai_chat_attachments);
        self.ai_chat_messages.push(ChatMsg {
            mine: true,
            text: text.clone(),
            plan: Vec::new(),
            folder: folder_path,
        });
        self.ai_chat_busy = true;
        cx.notify();
        std::thread::spawn(move || {
            let (system, user) = arke_mkb::ai_prompts::chat_messages(
                &folder_name,
                &names,
                &selected,
                &history,
                &text,
            );
            let parts = crate::mkb_actions::prepare_chat_parts(&user, &attachments);
            let (failed, reply) =
                match crate::mkb_actions::ai_chat_parts(&system, serde_json::json!(parts)) {
                    Ok(answer) => (false, answer),
                    Err(err) => (true, err),
                };
            crate::api_host::post_ai_chat_reply(failed, reply);
        });
    }

    /// Adds one attachment (deduplicated, at most five pending).
    fn add_ai_attachment(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.ai_chat_attachments.contains(&path) {
            return;
        }
        if self.ai_chat_attachments.len() >= 5 {
            crate::api_host::post_notice(true, t!("mkb_chat.too_many").to_string());
            return;
        }
        self.ai_chat_attachments.push(path);
        cx.notify();
    }

    /// The attach button: the Windows file dialog on a background thread (as in Settings).
    fn attach_file_from_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self
            .active_view()
            .read(cx)
            .current_path()
            .map(PathBuf::from);
        let request = crate::shell::PickRequest {
            title: t!("mkb_chat.pick_title").to_string(),
            filter_name: "Files".to_owned(),
            patterns:
                "*.png;*.jpg;*.jpeg;*.gif;*.webp;*.pdf;*.txt;*.md;*.docx;*.xlsx;*.pptx;*.csv;*.json"
                    .to_owned(),
            folder,
        };
        let shell = Arc::clone(&self.services.shell);
        let owner = crate::explorer::Explorer::owner_from(window);
        let (tx, rx) = flume::bounded(1);
        crate::explorer::spawn_thread("pick-attach", move || {
            let _ = tx.send(shell.pick_file(&request, owner));
        });
        cx.spawn(async move |this, cx| match rx.recv_async().await {
            Ok(Ok(Some(path))) => {
                let _ = this.update(cx, |this, cx| this.add_ai_attachment(path, cx));
            }
            Ok(Err(err)) => log::warn!("MK-B: attach dialog failed: {err}"),
            _ => {}
        })
        .detach();
    }

    /// Attaches the files selected in the active pane.
    fn attach_selected(&mut self, cx: &mut Context<Self>) {
        let paths = self.active_view().read(cx).selected_paths();
        if paths.is_empty() {
            crate::api_host::post_notice(true, t!("mkb_chat.no_selected").to_string());
            return;
        }
        for path in paths {
            self.add_ai_attachment(path, cx);
        }
    }

    /// The chat panel over the window's right edge; while closed, a star tab at the edge that
    /// opens it (`Ctrl+Alt+A` toggles it too).
    pub(super) fn render_ai_chat_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.ai_chat_open {
            return Some(
                div()
                    .absolute()
                    .right_0()
                    .top(theme::scaled_px(168.))
                    .w(theme::s_32())
                    .h(theme::scaled_px(56.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_l(theme::r_8())
                    .occlude()
                    .bg(theme::overlay())
                    .border_l_1()
                    .border_t_1()
                    .border_b_1()
                    .border_color(theme::line())
                    .shadow(theme::elev_float())
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &gpui::MouseDownEvent, window, cx| {
                            this.toggle_ai_chat_panel(&AiChatPanel, window, cx);
                        }),
                    )
                    .child(
                        svg()
                            .path(Icon::Star.path())
                            .size(theme::icon())
                            .flex_none()
                            .text_color(theme::signal()),
                    )
                    .into_any_element(),
            );
        }
        self.ai_chat_select.begin_frame();
        {
            let mut bounds = self.ai_chat_bounds.borrow_mut();
            bounds.clear();
            bounds.resize(self.ai_chat_messages.len(), None);
        }
        let (folder, shown, selected) = self.active_view().read(cx).ai_chat_header();
        let focused = self.ai_chat_input.focus_handle(cx).is_focused(window);

        let mut messages = div()
            .id("ai-chat-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.ai_chat_scroll)
            .px(theme::s_16())
            .py(theme::s_12())
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    if this.ai_chat_select.press(
                        event.position,
                        event.click_count,
                        event.modifiers.shift,
                    ) {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left)
                    && this.ai_chat_select.drag(event.position)
                {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &gpui::MouseUpEvent, _, _| {
                    this.ai_chat_select.release();
                }),
            );
        if self.ai_chat_messages.is_empty() {
            messages = messages.child(
                div()
                    .text_size(theme::fs_13())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_chat.empty").to_owned()),
            );
        }
        let mut seen_matches = 0usize;
        for (mix, msg) in self.ai_chat_messages.iter().enumerate() {
            let text = msg.text.clone();
            let current = self.ai_chat_match;
            let marks =
                text_search::highlights(&msg.text, &self.ai_chat_query, current, &mut seen_matches);
            let msg_bounds = self.ai_chat_bounds.clone();
            let mut column = div()
                .flex()
                .flex_col()
                .gap(theme::s_4())
                .when(msg.mine, |d| d.items_end())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .when(msg.mine, |d| d.flex_row_reverse())
                        .child(
                            div()
                                .text_size(theme::fs_12())
                                .text_color(theme::text_muted())
                                .child(if msg.mine {
                                    t!("mkb_chat.you").to_string()
                                } else {
                                    "MK-B".to_owned()
                                }),
                        )
                        .child(
                            crate::components::Button::new(
                                format!("ai-copy-{mix}"),
                                t!("mkb_chat.copy"),
                            )
                            .in_row()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    text.clone(),
                                ));
                                this.show_notice(t!("mkb_chat.copied").to_string(), false, cx);
                            }))
                            .into_any_element(),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            gpui::canvas(
                                move |bounds, _, _| {
                                    if let Some(slot) = msg_bounds.borrow_mut().get_mut(mix) {
                                        *slot = Some(bounds);
                                    }
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full(),
                        )
                        .rounded(theme::r_8())
                        .max_w(gpui::relative(0.88))
                        .px(theme::s_12())
                        .py(theme::s_8())
                        .text_size(theme::fs_13())
                        .line_height(gpui::relative(1.5))
                        .when(msg.mine, |d| {
                            d.bg(theme::surface())
                                .border_1()
                                .border_color(theme::line())
                        })
                        .when(!msg.mine, |d| d.bg(theme::wash()))
                        .child(crate::explorer::text_piece(
                            &self.ai_chat_select,
                            msg.text.clone().into(),
                            marks,
                        )),
                );
            for (eix, entry) in msg.plan.iter().enumerate() {
                let tail: AnyElement = match &entry.state {
                    PlanState::Pending => div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .child(
                            crate::components::Button::new(
                                format!("ai-plan-apply-{mix}-{eix}"),
                                t!("mkb_chat.apply"),
                            )
                            .in_row()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.apply_ai_plan_entry(mix, eix, cx);
                            }))
                            .into_any_element(),
                        )
                        .child(
                            crate::components::Button::new(
                                format!("ai-plan-reject-{mix}-{eix}"),
                                t!("mkb_chat.reject"),
                            )
                            .in_row()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(e) = this.ai_chat_messages[mix].plan.get_mut(eix) {
                                    e.state = PlanState::Rejected;
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                        )
                        .into_any_element(),
                    PlanState::Applying => div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(t!("mkb_chat.applying").to_string())
                        .into_any_element(),
                    PlanState::Applied(note) => div()
                        .text_size(theme::fs_12())
                        .text_color(theme::signal())
                        .child(note.clone())
                        .into_any_element(),
                    PlanState::Rejected => div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(t!("mkb_chat.rejected").to_string())
                        .into_any_element(),
                    PlanState::Failed(note) => div()
                        .text_size(theme::fs_12())
                        .text_color(theme::danger())
                        .child(note.clone())
                        .into_any_element(),
                };
                column = column.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .rounded(theme::r_8())
                        .bg(theme::wash())
                        .px(theme::s_12())
                        .py(theme::s_8())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(theme::fs_12())
                                .child(entry.desc.clone()),
                        )
                        .child(tail),
                );
            }
            messages = messages.child(column);
        }
        if self.ai_chat_busy {
            messages = messages.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_chat.waiting").to_string()),
            );
        }

        let preset = |cx: &mut Context<Workspace>, id: &'static str, label: String, ask: String| {
            text_button(
                id,
                label,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.send_ai_chat_message(Some(ask.clone()), cx);
                }),
            )
        };

        let mut attach_chips = div()
            .flex()
            .flex_wrap()
            .gap(theme::s_8())
            .px(theme::s_16())
            .pb(theme::s_8());
        for (ix, path) in self.ai_chat_attachments.iter().enumerate() {
            let name = path.file_name().map_or_else(
                || path.to_string_lossy().into_owned(),
                |n| n.to_string_lossy().into_owned(),
            );
            attach_chips = attach_chips.child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_4())
                    .rounded(theme::r_8())
                    .bg(theme::wash())
                    .px(theme::s_8())
                    .py(theme::s_4())
                    .child(div().text_size(theme::fs_12()).child(name))
                    .child(
                        crate::components::Button::new(format!("ai-attach-remove-{ix}"), "✕")
                            .in_row()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if ix < this.ai_chat_attachments.len() {
                                    this.ai_chat_attachments.remove(ix);
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                    ),
            );
        }

        let panel = div()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(theme::scaled_px(380.))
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
                            .path(Icon::Star.path())
                            .size(theme::icon())
                            .flex_none()
                            .text_color(theme::signal()),
                    )
                    .child(
                        div()
                            .text_size(theme::fs_14())
                            .child(t!("mkb_chat.title").to_string()),
                    )
                    .child(div().flex_1())
                    .child(text_button(
                        "ai-chat-close",
                        t!("mkb_chat.close"),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.ai_chat_open = false;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .px(theme::s_16())
                    .pt(theme::s_8())
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(t!(
                        "mkb_chat.context",
                        folder = folder,
                        shown = shown,
                        selected = selected
                    )),
            )
            .child(text_search::search_row(
                &self.ai_chat_search,
                &self.ai_chat_query,
                &self
                    .ai_chat_messages
                    .iter()
                    .map(|m| m.text.as_str())
                    .collect::<Vec<_>>(),
                self.ai_chat_match,
                ("ai-chat-search", "ai-chat-prev-match", "ai-chat-next-match"),
                |this, forward, cx| this.ai_chat_step_match(forward, cx),
                cx,
            ))
            .child(messages)
            .when(!self.ai_chat_attachments.is_empty(), |d| {
                d.child(attach_chips)
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .pb(theme::s_8())
                    .child(text_button(
                        "ai-chat-attach-file",
                        t!("mkb_chat.attach_file"),
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.attach_file_from_picker(window, cx);
                        }),
                    ))
                    .child(text_button(
                        "ai-chat-copy-selection",
                        t!("mkb_chat.copy_selection"),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.copy_ai_chat_selection(cx);
                        }),
                    ))
                    .child(text_button(
                        "ai-chat-attach-selected",
                        t!("mkb_chat.attach_selected"),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.attach_selected(cx);
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .pb(theme::s_8())
                    .child(preset(
                        cx,
                        "ai-chat-summary",
                        t!("mkb_chat.preset_summary").to_string(),
                        t!("mkb_chat.preset_summary").to_string(),
                    ))
                    .child(preset(
                        cx,
                        "ai-chat-tags",
                        t!("mkb_chat.preset_tags").to_string(),
                        t!("mkb_chat.preset_tags_ask").to_string(),
                    ))
                    .child(preset(
                        cx,
                        "ai-chat-names",
                        t!("mkb_chat.preset_names").to_string(),
                        t!("mkb_chat.preset_names_ask").to_string(),
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .pb(theme::s_16())
                    .child(
                        crate::components::field_frame(focused)
                            .flex_1()
                            .min_w_0()
                            .child(self.ai_chat_input.clone()),
                    )
                    .child(text_button(
                        "ai-chat-send",
                        if self.ai_chat_busy {
                            t!("mkb_chat.sending")
                        } else {
                            t!("mkb_chat.send")
                        },
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.send_ai_chat_message(None, cx);
                        }),
                    )),
            );
        Some(panel.into_any_element())
    }
}
