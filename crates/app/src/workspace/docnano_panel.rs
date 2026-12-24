//! MK-B: the DocNano side panel (`mkb_docnano.rs` does the work).
//!
//! A panel of its own, separate from the AI assistant: the explorer's page button (or
//! `Ctrl+Alt+D`) opens it and analyzes the selection with DocNano; each result is a card whose text
//! can be copied. The install button lives here too, so OCR never borrows the AI chat surface.

use gpui::{AnyElement, ClickEvent, Context, Window, div, prelude::*};

use super::settings_panel::text_button;
use super::{DocNanoAnalyze, Workspace};
use crate::assets::Icon;
use rust_i18n::t;

use crate::theme;

/// One card in the panel: a status note (empty `title`), or a file's OCR result.
#[derive(Clone)]
pub(super) struct DocLine {
    /// The file name, or empty for a status line.
    title: String,
    /// The OCR text (Markdown) or the status/failure note.
    text: String,
    /// A failure: drawn in the danger colour.
    failed: bool,
}

/// The red behind a search match: light for the others, stronger for the current one.
fn match_color(alpha: f32) -> gpui::Hsla {
    let mut color: gpui::Hsla = theme::danger().into();
    color.a = alpha;
    color
}

impl Workspace {
    /// Typing in the panel's search box: the query the results are highlighted with.
    pub(super) fn on_docnano_search_input(
        &mut self,
        input: &gpui::Entity<crate::text_input::TextInput>,
        event: &crate::text_input::InputEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            crate::text_input::InputEvent::Changed => {
                self.docnano_query = input.read(cx).text().to_owned();
                self.docnano_match = None;
                cx.notify();
            }
            crate::text_input::InputEvent::Confirm => self.docnano_step_match(true, cx),
            _ => {}
        }
    }

    /// Moves to the next (`forward`) or previous match, scrolling its card into view. Enter in
    /// the search box goes forward; the prev/next buttons both ways.
    fn docnano_step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let counts: Vec<usize> = self
            .docnano_lines
            .iter()
            .map(|line| arke_mkb::docnano_text::match_ranges(&line.text, &self.docnano_query).len())
            .collect();
        let total: usize = counts.iter().sum();
        if total == 0 {
            self.docnano_match = None;
            cx.notify();
            return;
        }
        let next = match self.docnano_match {
            None if forward => 0,
            None => total - 1,
            Some(current) => {
                let current = current.min(total - 1);
                if forward {
                    (current + 1) % total
                } else {
                    (current + total - 1) % total
                }
            }
        };
        self.docnano_match = Some(next);
        // Where the match itself was drawn (the card's top only when that is unknown).
        let mut seen = 0;
        let mut target = None;
        for (index, line) in self.docnano_lines.iter().enumerate() {
            let ranges = arke_mkb::docnano_text::match_ranges(&line.text, &self.docnano_query);
            if next < seen + ranges.len() {
                target = Some((
                    index,
                    ranges[next - seen].start,
                    self.docnano_bounds.borrow().get(index).copied().flatten(),
                ));
                break;
            }
            seen += ranges.len();
        }
        let viewport = self.docnano_scroll.bounds();
        if viewport.size.width > gpui::Pixels::ZERO
            && let Some((piece, offset, card)) = target
        {
            let top = self
                .docnano_select
                .spot_position(piece, offset)
                .map(|position| position.y)
                .or_else(|| card.map(|bounds| bounds.top()));
            if let Some(top) = top {
                let offset = self.docnano_scroll.offset();
                let max = self.docnano_scroll.max_offset();
                let y = (offset.y - (top - viewport.top()) + theme::s_8())
                    .clamp(-max.y, gpui::Pixels::ZERO);
                self.docnano_scroll.set_offset(gpui::point(offset.x, y));
            }
        }
        cx.notify();
    }

    /// Explorer toolbar's page button / `Ctrl+Alt+D`: opens the panel and analyzes the selection.
    pub(super) fn docnano_analyze(
        &mut self,
        _: &DocNanoAnalyze,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.docnano_open = true;
        self.focus_active(window, cx);
        self.analyze_with_docnano(cx);
    }

    /// The close button.
    fn close_docnano(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.docnano_open = false;
        self.docnano_select.clear();
        self.focus_active(window, cx);
        cx.notify();
    }

    /// One line or result from a worker thread (`api_host::post_docnano_reply`); `done` clears
    /// the running indicators.
    pub(crate) fn append_docnano_reply(
        &mut self,
        failed: bool,
        title: String,
        text: String,
        done: bool,
        cx: &mut Context<Self>,
    ) {
        if done {
            self.docnano_running = false;
            self.docnano_installing = false;
        }
        self.docnano_lines.push(DocLine {
            title,
            text,
            failed,
        });
        cx.notify();
    }

    /// Installs DocNano on a worker thread: one press, the label carries the size.
    fn docnano_install(&mut self, cx: &mut Context<Self>) {
        if self.docnano_installing {
            return;
        }
        self.docnano_installing = true;
        self.append_docnano_reply(
            false,
            String::new(),
            t!("mkb_docnano.install_start").to_string(),
            false,
            cx,
        );
        std::thread::spawn(move || {
            let (failed, text) = match crate::mkb_docnano::install() {
                Ok(note) => (false, note),
                Err(err) => (true, err),
            };
            crate::api_host::post_docnano_reply(failed, String::new(), text, true);
        });
    }

    /// Analyzes the selected files (at most five) with DocNano on a worker thread.
    pub(super) fn analyze_with_docnano(&mut self, cx: &mut Context<Self>) {
        if self.docnano_running || self.docnano_installing {
            return;
        }
        let paths: Vec<std::path::PathBuf> = self
            .active_view()
            .read(cx)
            .selected_paths()
            .into_iter()
            .take(5)
            .collect();
        if paths.is_empty() {
            self.append_docnano_reply(
                true,
                String::new(),
                t!("mkb_docnano.no_selection").to_string(),
                true,
                cx,
            );
            return;
        }
        self.docnano_running = true;
        self.append_docnano_reply(
            false,
            String::new(),
            t!("mkb_docnano.analyzing_count", count = paths.len()).to_string(),
            false,
            cx,
        );
        std::thread::spawn(move || {
            for path in paths {
                let name = path.file_name().map_or_else(
                    || path.to_string_lossy().into_owned(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if matches!(ext.as_str(), "doc" | "xls" | "ppt") {
                    crate::api_host::post_docnano_reply(
                        true,
                        name,
                        t!("mkb_docnano.old_format").to_string(),
                        false,
                    );
                    continue;
                }
                // Office and text files: MK-B's own readers (DocNano would need LibreOffice).
                if let Some(text) = crate::mkb_actions::extract_document_text(&path) {
                    let text = if text.trim().is_empty() {
                        t!("mkb_docnano.no_text").to_string()
                    } else if text.chars().count() > 100_000 {
                        let mut cut: String = text.chars().take(100_000).collect();
                        cut.push_str(&t!("mkb_docnano.capped", max = "100k"));
                        cut
                    } else {
                        text
                    };
                    crate::api_host::post_docnano_reply(false, name, text, false);
                    continue;
                }
                match crate::mkb_docnano::analyze(&path) {
                    Ok(analyzed) => {
                        crate::api_host::post_docnano_reply(false, name, analyzed.text, false)
                    }
                    Err(err) => crate::api_host::post_docnano_reply(true, name, err, false),
                };
            }
            crate::api_host::post_docnano_reply(
                false,
                String::new(),
                t!("mkb_docnano.done").to_string(),
                true,
            );
        });
    }

    /// Empties the panel's results (they would otherwise pile up run after run).
    fn clear_docnano_lines(&mut self, cx: &mut Context<Self>) {
        self.docnano_lines.clear();
        self.docnano_match = None;
        self.docnano_select.clear();
        self.docnano_bounds.borrow_mut().clear();
        cx.notify();
    }

    /// Copies the text selected by dragging in the panel (Ctrl+C equivalent lives in the
    /// button: the app's Ctrl+C copies files).
    fn copy_docnano_selection(&mut self, cx: &mut Context<Self>) {
        let Some((from, to)) = self.docnano_select.selected() else {
            self.show_notice(t!("mkb_docnano.copy_empty").to_string(), true, cx);
            return;
        };
        let text = self.docnano_select.recorded_text(from, to);
        if text.trim().is_empty() {
            self.show_notice(t!("mkb_docnano.copy_blank").to_string(), true, cx);
            return;
        }
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.show_notice(t!("mkb_docnano.copied_selection").to_string(), false, cx);
    }

    /// Copies one card's text to the clipboard.
    fn copy_docnano_line(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.show_notice(t!("mkb_docnano.copied_line").to_string(), false, cx);
    }

    /// The DocNano panel over the window's right edge; nothing while closed.
    pub(super) fn render_docnano_panel(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.docnano_open {
            return None;
        }
        self.docnano_select.begin_frame();
        {
            let mut bounds = self.docnano_bounds.borrow_mut();
            bounds.clear();
            bounds.resize(self.docnano_lines.len(), None);
        }
        let (folder, shown, selected) = self.active_view().read(cx).ai_chat_header();
        let installed = crate::mkb_docnano::docnano_exe().is_some();

        let mut list = div()
            .id("docnano-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.docnano_scroll)
            .px(theme::s_16())
            .py(theme::s_12())
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                    if this.docnano_select.press(
                        event.position,
                        event.click_count,
                        event.modifiers.shift,
                    ) {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(gpui::MouseButton::Left)
                    && this.docnano_select.drag(event.position)
                {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _: &gpui::MouseUpEvent, _, _| {
                    this.docnano_select.release();
                }),
            );
        if self.docnano_lines.is_empty() {
            list = list.child(
                div()
                    .text_size(theme::fs_13())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_docnano.empty").to_owned()),
            );
        }
        let mut seen_matches = 0usize;
        for (index, line) in self.docnano_lines.iter().enumerate() {
            let ranges = arke_mkb::docnano_text::match_ranges(&line.text, &self.docnano_query);
            let current = self.docnano_match;
            let marks: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = ranges
                .iter()
                .enumerate()
                .map(|(k, range)| {
                    let hit = current == Some(seen_matches + k);
                    (
                        range.clone(),
                        gpui::HighlightStyle {
                            background_color: Some(if hit {
                                match_color(0.5)
                            } else {
                                match_color(0.16)
                            }),
                            ..gpui::HighlightStyle::default()
                        },
                    )
                })
                .collect();
            seen_matches += ranges.len();
            let card_bounds = self.docnano_bounds.clone();
            let mut card = div()
                .relative()
                .child(
                    gpui::canvas(
                        move |bounds, _, _| {
                            if let Some(slot) = card_bounds.borrow_mut().get_mut(index) {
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
                .flex()
                .flex_col()
                .gap(theme::s_8())
                .rounded(theme::r_8())
                .border_1()
                .border_color(if line.failed {
                    theme::danger()
                } else {
                    theme::line()
                })
                .bg(theme::surface())
                .px(theme::s_12())
                .py(theme::s_8());
            if !line.title.is_empty() {
                let text = line.text.clone();
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(theme::fs_13())
                                .text_color(theme::text())
                                .child(line.title.clone()),
                        )
                        .child(
                            crate::components::Button::new(
                                format!("docnano-copy-{index}"),
                                t!("mkb_docnano.copy"),
                            )
                            .in_row()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.copy_docnano_line(text.clone(), cx);
                            }))
                            .into_any_element(),
                        ),
                );
            }
            card = card.child(
                div()
                    .text_size(theme::fs_12())
                    .font_family(theme::mono_font())
                    .line_height(gpui::relative(1.4))
                    .text_color(if line.failed {
                        theme::danger()
                    } else {
                        theme::text()
                    })
                    .child(crate::explorer::text_piece(
                        &self.docnano_select,
                        line.text.clone().into(),
                        marks,
                    )),
            );
            list = list.child(card);
        }

        let panel = div()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(theme::scaled_px(420.))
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
                        gpui::svg()
                            .path(Icon::PageLine.path())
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
                                    .child(t!("mkb_docnano.title").to_string()),
                            )
                            .child(
                                div()
                                    .text_size(theme::fs_12())
                                    .text_color(theme::text_muted())
                                    .child(t!("mkb_docnano.subtitle").to_string()),
                            ),
                    )
                    .child(div().flex_1())
                    .child(text_button(
                        "docnano-close",
                        t!("mkb_docnano.close"),
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.close_docnano(window, cx);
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
                        "mkb_docnano.context",
                        folder = folder,
                        shown = shown,
                        selected = selected
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .pb(theme::s_8())
                    .child(
                        crate::components::field_frame(false)
                            .flex_1()
                            .min_w_0()
                            .child(self.docnano_search.clone()),
                    )
                    .when(!self.docnano_query.trim().is_empty(), |d| {
                        let hits: usize = self
                            .docnano_lines
                            .iter()
                            .map(|line| {
                                arke_mkb::docnano_text::match_ranges(
                                    &line.text,
                                    &self.docnano_query,
                                )
                                .len()
                            })
                            .sum();
                        let position = self
                            .docnano_match
                            .map(|ix| format!("{}/", (ix + 1).min(hits.max(1))))
                            .unwrap_or_default();
                        d.child(
                            div()
                                .text_size(theme::fs_12())
                                .text_color(theme::text_muted())
                                .child(t!("mkb_docnano.hits", position = position, hits = hits)),
                        )
                        .child(text_button(
                            "docnano-prev-match",
                            t!("mkb_docnano.prev"),
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.docnano_step_match(false, cx);
                            }),
                        ))
                        .child(text_button(
                            "docnano-next-match",
                            t!("mkb_docnano.next"),
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.docnano_step_match(true, cx);
                            }),
                        ))
                    }),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(theme::s_8())
                    .px(theme::s_16())
                    .py(theme::s_12())
                    .border_t_1()
                    .border_color(theme::line())
                    .child(text_button(
                        "docnano-clear",
                        t!("mkb_docnano.clear"),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.clear_docnano_lines(cx);
                        }),
                    ))
                    .child(text_button(
                        "docnano-copy-selection",
                        t!("mkb_docnano.copy_selection"),
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.copy_docnano_selection(cx);
                        }),
                    ))
                    .child(text_button(
                        "docnano-run",
                        if self.docnano_running {
                            t!("mkb_docnano.running")
                        } else {
                            t!("mkb_docnano.run")
                        },
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.analyze_with_docnano(cx);
                        }),
                    ))
                    .when(!installed, |d| {
                        d.child(text_button(
                            "docnano-install",
                            if self.docnano_installing {
                                t!("mkb_docnano.installing")
                            } else {
                                t!("mkb_docnano.install")
                            },
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.docnano_install(cx);
                            }),
                        ))
                    })
                    .when(installed, |d| {
                        d.child(
                            div()
                                .text_size(theme::fs_12())
                                .text_color(theme::signal())
                                .child(t!("mkb_docnano.installed").to_string()),
                        )
                    }),
            );
        Some(panel.into_any_element())
    }
}
