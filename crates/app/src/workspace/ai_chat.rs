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
use super::{AiChatPanel, DocNanoAnalyze, Workspace};
use crate::assets::Icon;
use crate::text_input::{InputEvent, TextInput};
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
            (format!("تعذّر الاتصال بالذكاء: {text}"), Vec::new())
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
                e.state = PlanState::Failed("لا مجلد سياق لهذه الرسالة".to_owned());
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
            let (system, user) =
                arke_mkb::ai_prompts::chat_messages(&folder_name, &names, &selected, &history, &text);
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
            crate::api_host::post_notice(
                true,
                "يمكن إرفاق 5 ملفات كحد أقصى قبل الإرسال".to_owned(),
            );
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
            title: "إرفاق ملف للذكاء".to_owned(),
            filter_name: "Files".to_owned(),
            patterns: "*.png;*.jpg;*.jpeg;*.gif;*.webp;*.pdf;*.txt;*.md;*.docx;*.xlsx;*.pptx;*.csv;*.json"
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
            crate::api_host::post_notice(
                true,
                "لا توجد ملفات محددة لإرفاقها — حدد ملفات في المجلد أولًا".to_owned(),
            );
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
                        "اسأل عن هذا المجلد أو الملفات المحددة. تُرفق الصور والملفات وتُرسل أسماء الملفات فقط كنص. أو اضغط «تحليل مستند» لتحليل المحدد محليًا بـ DocNano."
                            .to_owned(),
                    ),
            );
        }
        for (mix, msg) in self.ai_chat_messages.iter().enumerate() {
            let mut column = div()
                .flex()
                .flex_col()
                .gap(theme::s_2())
                .when(msg.mine, |d| d.items_end())
                .child(
                    div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(if msg.mine { "أنت" } else { "MK-B" }.to_owned()),
                )
                .child(
                    div()
                        .rounded(theme::r_8())
                        .max_w(gpui::relative(0.88))
                        .px(theme::s_12())
                        .py(theme::s_8())
                        .text_size(theme::fs_13())
                        .when(msg.mine, |d| d.bg(theme::surface()).border_1().border_color(theme::line()))
                        .when(!msg.mine, |d| d.bg(theme::wash()))
                        .child(msg.text.clone()),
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
                                "تطبيق",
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
                                "رفض",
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
                        .child("جارٍ التطبيق…".to_owned())
                        .into_any_element(),
                    PlanState::Applied(note) => div()
                        .text_size(theme::fs_12())
                        .text_color(theme::signal())
                        .child(note.clone())
                        .into_any_element(),
                    PlanState::Rejected => div()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child("رُفض".to_owned())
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

        let mut attach_chips = div()
            .flex()
            .flex_wrap()
            .gap(theme::s_8())
            .px(theme::s_16())
            .pb(theme::s_8());
        for (ix, path) in self.ai_chat_attachments.iter().enumerate() {
            let name = path
                .file_name()
                .map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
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
                    .child(div().text_size(theme::fs_14()).child("محادثة الذكاء".to_owned()))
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
            .when(!self.ai_chat_attachments.is_empty(), |d| d.child(attach_chips))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .pb(theme::s_8())
                    .child(text_button(
                        "ai-chat-docnano-analyze",
                        if self.ai_docnano_running {
                            "جارٍ التحليل…"
                        } else {
                            "تحليل مستند"
                        },
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.analyze_with_docnano(cx);
                        }),
                    ))
                    .when(crate::mkb_docnano::docnano_exe().is_none(), |d| {
                        d.child(text_button(
                            "ai-chat-docnano-install",
                            if self.ai_docnano_installing {
                                "جارٍ التثبيت…"
                            } else {
                                "تثبيت DocNano (~240MB)"
                            },
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.docnano_install(cx);
                            }),
                        ))
                    })
                    .when(self.ai_docnano_running || self.ai_docnano_installing, |d| {
                        d.child(
                            div()
                                .text_size(theme::fs_12())
                                .text_color(theme::text_muted())
                                .child("DocNano يعمل…"),
                        )
                    }),
            )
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
                        "إرفاق ملف",
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.attach_file_from_picker(window, cx);
                        }),
                    ))
                    .child(text_button(
                        "ai-chat-attach-selected",
                        "إرفاق المحدد",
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

/// MK-B: DocNano actions (`mkb_docnano.rs`): analyze the selection, and install on request.
impl Workspace {
    /// A DocNano message or status line from a worker thread; `done` clears the indicators.
    pub(crate) fn append_docnano_reply(
        &mut self,
        failed: bool,
        text: String,
        done: bool,
        cx: &mut Context<Self>,
    ) {
        if done {
            self.ai_docnano_running = false;
            self.ai_docnano_installing = false;
        }
        let text = if failed {
            format!("تعذّر DocNano: {text}")
        } else {
            text
        };
        self.ai_chat_messages.push(ChatMsg {
            mine: false,
            text,
            plan: Vec::new(),
            folder: None,
        });
        cx.notify();
    }

    /// The install button: one press installs on a worker thread (the label carries the size).
    fn docnano_install(&mut self, cx: &mut Context<Self>) {
        if self.ai_docnano_installing {
            return;
        }
        self.ai_docnano_installing = true;
        self.append_docnano_reply(
            false,
            "بدأ تثبيت DocNano: uv إن لزم، ثم بيئة Python 3.12، ثم الحزم من commit مثبت، ثم ينزل نموذج OCR عند أول تحليل. قد يستغرق دقائق حسب الشبكة.".to_owned(),
            false,
            cx,
        );
        std::thread::spawn(move || {
            let (failed, text) = match crate::mkb_docnano::install() {
                Ok(note) => (false, note),
                Err(err) => (true, err),
            };
            crate::api_host::post_docnano_reply(failed, text, true);
        });
    }

    /// `Ctrl+Alt+D` / the explorer toolbar's page button: opens the chat panel (the results go
    /// there) and analyzes the selection with DocNano.
    pub(super) fn docnano_analyze(
        &mut self,
        _: &DocNanoAnalyze,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ai_chat_open = true;
        window.focus(&self.ai_chat_input.focus_handle(cx), cx);
        self.analyze_with_docnano(cx);
    }

    /// Analyzes the selected files (at most five) with DocNano on a worker thread.
    pub(super) fn analyze_with_docnano(&mut self, cx: &mut Context<Self>) {
        if self.ai_docnano_running || self.ai_docnano_installing {
            return;
        }
        if crate::mkb_docnano::docnano_exe().is_none() {
            self.append_docnano_reply(
                true,
                "DocNano غير مثبت بعد: اضغط «تثبيت DocNano» ثم أعد المحاولة.".to_owned(),
                true,
                cx,
            );
            return;
        }
        let paths: Vec<PathBuf> = self
            .active_view()
            .read(cx)
            .selected_paths()
            .into_iter()
            .take(5)
            .collect();
        if paths.is_empty() {
            crate::api_host::post_notice(
                true,
                "حدد ملفًا أو مجلدًا في المجلد أولًا ليُحلَّل".to_owned(),
            );
            return;
        }
        self.ai_docnano_running = true;
        self.append_docnano_reply(
            false,
            format!(
                "جارٍ تحليل {} عنصرًا بـ DocNano… (أول تحليل ينزّل نموذج OCR مرة واحدة)",
                paths.len()
            ),
            false,
            cx,
        );
        std::thread::spawn(move || {
            for path in paths {
                let name = path
                    .file_name()
                    .map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned());
                match crate::mkb_docnano::analyze(&path) {
                    Ok(analyzed) => crate::api_host::post_docnano_reply(
                        false,
                        format!("**{name}**\n\n{}\n\n`{}`", analyzed.text, analyzed.command),
                        false,
                    ),
                    Err(err) => crate::api_host::post_docnano_reply(
                        true,
                        format!("{name}: {err}"),
                        false,
                    ),
                };
            }
            crate::api_host::post_docnano_reply(false, "انتهى تحليل DocNano.".to_owned(), true);
        });
    }
}
