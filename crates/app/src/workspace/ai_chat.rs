//! MK-B: the AI chat side panel. A docked panel on the window's right edge: the active folder
//! and selection go to the configured cloud AI as names only, the transcript stays in memory for
//! this window, and answers come back as messages. The AI only ever reads names here; file
//! changes stay with the palette commands, never automatic.

use gpui::{AnyElement, ClickEvent, Context, Entity, Focusable as _, Window, div, prelude::*};

use super::settings_panel::text_button;
use super::{AiChatPanel, Workspace};
use crate::text_input::{InputEvent, TextInput};
use crate::theme;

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

    /// Appends an answer that arrived on a worker thread (`api_host::post_ai_chat_reply`).
    pub(crate) fn append_ai_chat_reply(
        &mut self,
        text: String,
        failed: bool,
        cx: &mut Context<Self>,
    ) {
        self.ai_chat_busy = false;
        self.ai_chat_messages.push((
            false,
            if failed {
                format!("تعذّر الاتصال بالذكاء: {text}")
            } else {
                text
            },
        ));
        cx.notify();
    }

    /// Sends one message (typed, or a preset chip) with the folder/selection context snapshot
    /// taken now; the answer returns through `append_ai_chat_reply`.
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
        let (folder, names, selected) = self.active_view().read(cx).ai_chat_context();
        let history: Vec<(bool, String)> = self
            .ai_chat_messages
            .iter()
            .rev()
            .take(12)
            .rev()
            .cloned()
            .collect();
        self.ai_chat_messages.push((true, text.clone()));
        self.ai_chat_busy = true;
        cx.notify();
        std::thread::spawn(move || {
            let (system, user) =
                arke_mkb::ai_prompts::chat_messages(&folder, &names, &selected, &history, &text);
            let (failed, reply) = match crate::mkb_actions::ai_chat(&system, &user) {
                Ok(answer) => (false, answer),
                Err(err) => (true, err),
            };
            crate::api_host::post_ai_chat_reply(failed, reply);
        });
    }

    /// The chat panel drawn over the window's right edge, or `None` while closed.
    pub(super) fn render_ai_chat_panel(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.ai_chat_open {
            return None;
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
            .gap(theme::s_12());
        if self.ai_chat_messages.is_empty() {
            messages = messages.child(
                div()
                    .text_size(theme::fs_13())
                    .text_color(theme::text_muted())
                    .child(
                        "اسأل عن هذا المجلد أو الملفات المحددة. تُرسل الأسماء فقط، لا المحتوى."
                            .to_owned(),
                    ),
            );
        }
        for (mine, text) in &self.ai_chat_messages {
            messages = messages.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme::s_2())
                    .child(
                        div()
                            .text_size(theme::fs_12())
                            .text_color(theme::text_muted())
                            .child(if *mine { "أنت" } else { "MK-B" }.to_owned()),
                    )
                    .child(
                        div()
                            .rounded(theme::r_8())
                            .bg(theme::wash())
                            .px(theme::s_12())
                            .py(theme::s_8())
                            .text_size(theme::fs_13())
                            .child(text.clone()),
                    ),
            );
        }
        if self.ai_chat_busy {
            messages = messages.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child("جارٍ انتظار رد الذكاء…".to_owned()),
            );
        }

        let preset = |label: &'static str, ask: &'static str| {
            text_button(
                label,
                label,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.send_ai_chat_message(Some(ask.to_owned()), cx);
                }),
            )
        };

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
                        div()
                            .text_size(theme::fs_14())
                            .child("محادثة الذكاء".to_owned()),
                    )
                    .child(div().flex_1())
                    .child(text_button(
                        "ai-chat-close",
                        "إغلاق",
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
                    .child(format!(
                        "المجلد: {folder} · المعروض: {shown} · المحدد: {selected}"
                    )),
            )
            .child(messages)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .pb(theme::s_8())
                    .child(preset("لخص هذا المجلد", "لخص هذا المجلد"))
                    .child(preset("اقترح وسومًا للمحدد", "اقترح وسومًا للملفات المحددة"))
                    .child(preset(
                        "اقترح أسماء منظمة",
                        "اقترح أسماء منظمة للملفات المحددة",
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
                        if self.ai_chat_busy { "جارٍ الإرسال…" } else { "إرسال" },
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.send_ai_chat_message(None, cx);
                        }),
                    )),
            );
        Some(panel.into_any_element())
    }
}
