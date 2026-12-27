//! Settings › About and updates: the version, the settings file, updates, What's New, the setup
//! guide, reporting a problem, and removing Arke. The page's own state is the update route's box,
//! the report's scrolling and the removal's confirmation.

use std::borrow::Cow;

use gpui::{AnyElement, ClickEvent, Context, Entity, Focusable as _, Window, div, prelude::*};
use rust_i18n::t;

use super::rows::{
    card, choice_with, expander_spoken, icon_col, row_control, row_icon, row_text, set,
    sub_row_with, switch, text_button,
};
use super::{Page, SettingsEvent, SettingsPanel};
use crate::assets::Icon;
use crate::text_input::{InputEvent, TextInput};
use crate::theme;

/// What Arke is, under its name: a file explorer for Windows, or for Linux.
const TAGLINE: &str = if cfg!(windows) {
    "settings.about_tagline"
} else {
    "settings.about_tagline_linux"
};

pub(super) fn header(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    about_header()
}

pub(super) fn settings_file(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::FileExt,
        t!("settings.settings_file"),
        crate::settings::default_path().map(|p| Cow::Owned(p.display().to_string())),
        text_button(
            "reveal-settings",
            t!("settings.open_folder"),
            cx.listener(|_, _: &ClickEvent, _, cx| {
                if let Some(path) = crate::settings::default_path() {
                    cx.emit(SettingsEvent::Reveal(path));
                }
            }),
        ),
    )
}

pub(super) fn update(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    super::super::update_page::update_card(
        p.s,
        p.panel.expanded.contains("update"),
        p.panel.shell.as_ref(),
        p.ui,
        cx,
    )
}

/// MK-B AI: provider, model, base URL and the API key (saved encrypted on Windows), with a
/// connection test. The key is never shown back; the row only says whether one is saved.
pub(super) fn ai_card(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let panel = p.panel;
    let cfg = &panel.ai;
    let open = panel.expanded.contains("mkb-ai");
    let key_set = crate::mkb_actions::ai_key_is_set();
    let summary_text = if !cfg.enabled {
        t!("mkb_ai.off").into_owned()
    } else if cfg.is_ready() && key_set {
        t!("mkb_ai.ready").into_owned()
    } else {
        t!("mkb_ai.not_ready").into_owned()
    };
    let summary = div()
        .text_size(theme::fs_12())
        .text_color(theme::text_muted())
        .child(summary_text.clone())
        .into_any_element();

    let weak = cx.weak_entity();
    let enabled_switch = crate::components::Switch::new("mkb-ai-enabled", cfg.enabled)
        .key_stop()
        .on_toggle(move |_, _, cx| {
            let _ = weak.update(cx, |panel, cx| {
                panel.ai.enabled = !panel.ai.enabled;
                panel.save_ai_config(cx);
            });
        })
        .into_any_element();

    let weak = cx.weak_entity();
    let provider = choice_with(
        "mkb-ai-provider",
        &[
            (
                arke_mkb::ai::ProviderKind::OpenCodeGo,
                Cow::Borrowed(arke_mkb::ai::ProviderKind::OpenCodeGo.label()),
            ),
            (
                arke_mkb::ai::ProviderKind::OpenRouter,
                Cow::Borrowed(arke_mkb::ai::ProviderKind::OpenRouter.label()),
            ),
            (
                arke_mkb::ai::ProviderKind::OpenAi,
                Cow::Borrowed(arke_mkb::ai::ProviderKind::OpenAi.label()),
            ),
            (
                arke_mkb::ai::ProviderKind::Custom,
                Cow::Borrowed(arke_mkb::ai::ProviderKind::Custom.label()),
            ),
        ],
        cfg.provider,
        move |value, cx| {
            let _ = weak.update(cx, |panel, cx| {
                panel.ai.provider = value;
                panel.save_ai_config(cx);
            });
        },
        None,
        p.ui,
    );

    let model_focused = panel.ai_model_input.focus_handle(cx).is_focused(p.window);
    let model_control = div()
        .flex()
        .items_center()
        .gap(theme::s_8())
        .flex_1()
        .min_w_0()
        .child(
            crate::components::field_frame(model_focused)
                .flex_1()
                .min_w_0()
                .child(panel.ai_model_input.clone()),
        )
        .child(text_button(
            "mkb-ai-fetch-models",
            t!("mkb_ai.fetch_models"),
            cx.listener(|panel, _: &ClickEvent, _, cx| panel.fetch_ai_models(cx)),
        ))
        .into_any_element();
    let base_focused = panel.ai_base_input.focus_handle(cx).is_focused(p.window);
    let base_field = crate::components::field_frame(base_focused)
        .w_full()
        .child(panel.ai_base_input.clone())
        .into_any_element();
    let base_typed = panel.ai_base_input.read(cx).text();
    let probe = arke_mkb::ai::AiConfig {
        enabled: true,
        provider: cfg.provider,
        base_url: base_typed.to_owned(),
        model: String::new(),
    };
    let effective = probe.effective_base_url().to_owned();
    let (base_desc, base_color) = if effective.is_empty() {
        (
            t!("mkb_ai.base_custom_needed").into_owned(),
            theme::danger(),
        )
    } else if arke_mkb::ai::AiConfig::url_is_allowed(&probe.chat_endpoint()) {
        (
            t!("mkb_ai.base_default", url = effective).into_owned(),
            theme::text_subtle(),
        )
    } else {
        (t!("mkb_ai.base_invalid").into_owned(), theme::danger())
    };

    let key_focused = panel.ai_key_input.focus_handle(cx).is_focused(p.window);
    let key_field = crate::components::field_frame(key_focused)
        .flex_1()
        .min_w_0()
        .child(panel.ai_key_input.clone());
    let key_control = div()
        .flex()
        .items_center()
        .gap(theme::s_8())
        .flex_1()
        .min_w_0()
        .child(key_field)
        .child(text_button(
            "mkb-ai-save-key",
            t!("mkb_ai.save_key"),
            cx.listener(|panel, _: &ClickEvent, _, cx| panel.save_ai_key(cx)),
        ))
        .child(text_button(
            "mkb-ai-clear-key",
            t!("mkb_ai.clear_key"),
            cx.listener(|panel, _: &ClickEvent, _, cx| panel.clear_ai_key(cx)),
        ))
        .into_any_element();

    let test_button = text_button(
        "mkb-ai-test",
        t!("mkb_ai.test"),
        cx.listener(|panel, _: &ClickEvent, _, cx| panel.test_ai_connection(cx)),
    );

    let mut body = div()
        .flex()
        .flex_col()
        .gap(theme::s_12())
        .child(ai_row(
            t!("mkb_ai.enabled").into_owned(),
            Some(t!("mkb_ai.enabled_desc").into_owned()),
            false,
            row_control(enabled_switch),
        ))
        .child(ai_row(
            t!("mkb_ai.provider").into_owned(),
            None,
            false,
            row_control(provider),
        ))
        .child(ai_row(
            t!("mkb_ai.model").into_owned(),
            Some(t!("mkb_ai.model_desc").into_owned()),
            false,
            model_control,
        ))
        .child(ai_row(
            t!("mkb_ai.base_url").into_owned(),
            Some(base_desc),
            base_color == theme::danger(),
            row_control(base_field)
                .flex_1()
                .min_w_0()
                .max_w(theme::scaled_px(420.)),
        ))
        .child(ai_row(
            t!("mkb_ai.api_key").into_owned(),
            Some(if key_set {
                t!("mkb_ai.key_set").into_owned()
            } else {
                t!("mkb_ai.key_not_set").into_owned()
            }),
            false,
            key_control,
        ))
        .child(ai_row(
            t!("mkb_ai.test").into_owned(),
            Some(t!("mkb_ai.test_desc").into_owned()),
            false,
            row_control(test_button),
        ))
        .child(ai_row(
            t!("mkb_ai.files").into_owned(),
            Some(t!("mkb_ai.files_desc").into_owned()),
            false,
            div()
                .flex()
                .items_center()
                .gap(theme::s_8())
                .child(text_button(
                    "mkb-ai-open-folder",
                    t!("mkb_ai.open_folder"),
                    cx.listener(|_, _: &ClickEvent, _, cx| {
                        cx.emit(SettingsEvent::Reveal(arke_mkb::data_dir()));
                    }),
                ))
                .child(text_button(
                    "mkb-ai-reload",
                    t!("mkb_ai.reload"),
                    cx.listener(|panel, _: &ClickEvent, _, cx| {
                        panel.reload_ai_from_disk(cx);
                    }),
                )),
        ));
    if !panel.ai_models.is_empty() {
        let options: Vec<(usize, Cow<'static, str>)> = panel
            .ai_models
            .iter()
            .enumerate()
            .map(|(ix, model)| (ix, Cow::Owned(model.clone())))
            .collect();
        let at = panel
            .ai_models
            .iter()
            .position(|model| model == &panel.ai.model)
            .unwrap_or(0);
        let models: std::sync::Arc<[String]> = std::sync::Arc::from(panel.ai_models.as_slice());
        let weak = cx.weak_entity();
        let picker = choice_with(
            "mkb-ai-model-pick",
            &options,
            at,
            move |value, cx| {
                let _ = weak.update(cx, |panel, cx| {
                    if let Some(model) = models.get(value) {
                        panel.ai.model = model.clone();
                        let model = model.clone();
                        panel
                            .ai_model_input
                            .update(cx, |input, cx| input.set_text(model, cx));
                        panel.save_ai_config(cx);
                    }
                });
            },
            None,
            p.ui,
        );
        body = body.child(ai_row(
            t!("mkb_ai.model_pick").into_owned(),
            None,
            false,
            row_control(picker),
        ));
    }
    if let Some((note, is_error)) = &panel.ai_note {
        body = body.child(
            div()
                .text_size(theme::fs_12())
                .text_color(if *is_error {
                    theme::danger()
                } else {
                    theme::text_muted()
                })
                .child(note.clone()),
        );
    }

    expander_spoken(
        "mkb-ai",
        Icon::Bolt,
        t!("mkb_ai.title"),
        (t!("mkb_ai.desc"), Some(summary_text)),
        summary,
        open,
        body.into_any_element(),
        cx,
    )
}

/// One row of the AI card: label and optional second line on the left, control on the right.
fn ai_row(
    title: String,
    desc: Option<String>,
    danger: bool,
    control: impl IntoElement,
) -> AnyElement {
    let desc = desc.map(|text| {
        div()
            .text_size(theme::fs_12())
            .text_color(if danger {
                theme::danger()
            } else {
                theme::text_subtle()
            })
            .child(text)
            .into_any_element()
    });
    div()
        .min_h(super::rows::card_min_h())
        .px(theme::s_16())
        .py(theme::s_12())
        .flex()
        .items_center()
        .gap(theme::s_16())
        .child(row_icon(Icon::Bolt, theme::text_muted()))
        .child(row_text(title.into(), desc).text_size(theme::fs_14()))
        .child(control)
        .into_any_element()
}

/// The download route, a row of the "Network and file locations" group (it was inside the update
/// card). Hidden while a package manager owns the exe, as the rest of the update card is.
pub(super) fn update_route(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let page = p.panel;
    let focused = page.route_input.focus_handle(cx).is_focused(p.window);
    // With an icon like the other rows of the group (the update card's own copy has none).
    div()
        .min_h(super::rows::card_min_h())
        .px(theme::s_16())
        .py(theme::s_12())
        .flex()
        .items_center()
        .gap(theme::s_16())
        .child(super::rows::row_icon(Icon::Globe, theme::text_muted()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(super::super::update_page::route_row(
                    &p.s.update_route,
                    (&page.route_input, focused),
                )),
        )
        .into_any_element()
}

/// "What's new in this version": a link under the update card, in its box.
pub(super) fn whats_new(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let title = t!("whats_new.link");
    let lit = super::search::note(&title, None);
    let line = div()
        .pl(theme::s_16() + icon_col() + theme::s_16())
        .pr(theme::s_16())
        .pb(theme::s_12())
        .flex()
        .child(
            crate::components::Link::new("whats-new-show", title.into_owned())
                .key_stop()
                .text_size(theme::fs_13())
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                    cx.emit(SettingsEvent::WhatsNew(
                        super::super::whats_new_page::Mode::Browse,
                    ));
                })),
        );
    super::search::light(line, lit)
}

pub(super) fn setup_guide(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    card(
        Icon::Explorer,
        t!("onboarding.settings_title"),
        Some(t!("onboarding.settings_desc")),
        text_button(
            "setup-guide-open",
            t!("onboarding.settings_open"),
            cx.listener(|_, _: &ClickEvent, window, cx| {
                // Closing it puts the focus back on this button (#322).
                super::super::welcome::open_guide(window.focused(cx), window, cx);
            }),
        ),
    )
}

pub(super) fn whats_new_auto(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_with(
        t!("whats_new.auto"),
        Some(t!("whats_new.auto_desc")),
        switch("whats-new-auto", p.s.whats_new_auto, |st| {
            st.whats_new_auto = !st.whats_new_auto;
        }),
    )
}

pub(super) fn report(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let page = p.panel;
    super::super::report_page::report_card(
        page.expanded.contains("report"),
        &page.report_scroll,
        &page.report_scrollbar,
        cx,
    )
}

/// "Remove Arke from this PC", only drawn on Windows and in a copy that isn't portable
/// (`registry.rs`).
pub(super) fn uninstall(_: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    #[cfg(windows)]
    {
        super::super::uninstall_page::uninstall_card(cx)
    }
    #[cfg(not(windows))]
    {
        let _ = cx;
        div().into_any_element()
    }
}

/// About header: the app mark, the name and the version. The only place the version is shown.
fn about_header() -> AnyElement {
    div()
        .pt(theme::s_8())
        .pb(theme::s_16())
        .px(theme::s_4())
        .flex()
        .items_center()
        .gap(theme::s_16())
        .child(crate::brand::about_mark())
        .child(
            // As wide as the window leaves: the license line goes onto more lines past that.
            div()
                .debug_selector(|| "about-text".to_owned())
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(theme::s_2())
                .child(
                    div()
                        .text_size(theme::fs_20())
                        .font_weight(theme::FW_STRONG)
                        .child("Arke"),
                )
                .child(
                    div()
                        .text_size(theme::fs_13())
                        .child(t!(TAGLINE).into_owned()),
                )
                .child(
                    div()
                        .text_size(theme::fs_13())
                        .text_color(theme::text_muted())
                        .child(
                            t!(
                                "settings.version_line",
                                version = crate::build_info::describe()
                            )
                            .into_owned(),
                        ),
                )
                .child(about_legal())
                .child(about_star()),
        )
        .into_any_element()
}

/// "Star Arke on GitHub": only opens the repository in the browser. Nothing is recorded and
/// nothing depends on it.
fn about_star() -> AnyElement {
    // A row of its own so the button keeps its width instead of filling the column.
    div()
        .pt(theme::s_8())
        .flex()
        .child(text_button(
            "about-star",
            t!("settings.star_on_github"),
            |_, _, cx| super::super::update_page::open_url(crate::build_info::SOURCE_URL, cx),
        ))
        .into_any_element()
}

/// The license line under the version, with links to the source code and the license texts.
fn about_legal() -> AnyElement {
    div()
        .pt(theme::s_4())
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(theme::s_12())
        .text_size(theme::fs_12())
        .text_color(theme::text_muted())
        .child(
            div()
                .debug_selector(|| "about-legal".to_owned())
                .max_w_full()
                .child(t!("settings.about_legal").into_owned()),
        )
        .child(
            crate::components::Link::new("about-source", t!("settings.source_code").into_owned())
                .key_stop()
                .on_click(|_, _, cx| {
                    super::super::update_page::open_url(crate::build_info::SOURCE_URL, cx);
                }),
        )
        .child(
            crate::components::Link::new("about-licenses", t!("settings.licenses").into_owned())
                .key_stop()
                .on_click(|_, _, _| open_licenses()),
        )
        .into_any_element()
}

/// "Licenses": writes the embedded third-party notices and license texts to `%LOCALAPPDATA%\Arke`
/// as a `.txt`, which every PC can open (Notepad by default), and opens it. On a background thread.
fn open_licenses() {
    crate::explorer::spawn_thread("open-licenses", || {
        let Some(dir) = crate::paths::local_dir() else {
            return;
        };
        let path = dir.join("THIRD_PARTY_LICENSES.txt");
        let written = std::fs::create_dir_all(&dir)
            .and_then(|()| std::fs::write(&path, crate::build_info::licenses_text()));
        match written {
            Ok(()) => {
                let _ = std::process::Command::new("rundll32.exe")
                    .arg("url.dll,FileProtocolHandler")
                    .arg(&path)
                    .spawn();
            }
            Err(err) => log::warn!("writing {}: {err}", path.display()),
        }
    });
}

impl SettingsPanel {
    /// Background image path input: Enter applies (empty means no image), Esc cancels.
    /// The download route is saved as typed; Settings says under it when it can't be used.
    pub(super) fn on_route_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = input.read(cx).committed_text().trim().to_owned();
        set(cx, |s| {
            if s.update_route != text {
                s.update_route = text;
            }
        });
        if matches!(event, InputEvent::Confirm | InputEvent::Cancel) {
            window.focus(&self.focus, cx);
        }
    }

    /// Saves the entered model id (Enter) into `ai.json`.
    pub(super) fn on_ai_model_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Confirm => {
                self.ai.model = input.read(cx).text().trim().to_owned();
                self.save_ai_config(cx);
                window.focus(&self.focus, cx);
            }
            InputEvent::Cancel => {
                let model = self.ai.model.clone();
                input.update(cx, |input, cx| input.set_text(model, cx));
                window.focus(&self.focus, cx);
            }
            InputEvent::Changed => {}
        }
    }

    /// Saves the entered base URL (Enter) into `ai.json`.
    pub(super) fn on_ai_base_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Confirm => {
                self.ai.base_url = input.read(cx).text().trim().to_owned();
                self.save_ai_config(cx);
                window.focus(&self.focus, cx);
            }
            InputEvent::Cancel => {
                let base = self.ai.base_url.clone();
                input.update(cx, |input, cx| input.set_text(base, cx));
                window.focus(&self.focus, cx);
            }
            InputEvent::Changed => {}
        }
    }

    /// Saves the entered API key (Enter), then clears the box either way.
    pub(super) fn on_ai_key_input(
        &mut self,
        _input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Confirm => {
                self.save_ai_key(cx);
                window.focus(&self.focus, cx);
            }
            InputEvent::Cancel => {
                self.ai_key_input
                    .update(cx, |input, cx| input.set_text("", cx));
                window.focus(&self.focus, cx);
            }
            InputEvent::Changed => {}
        }
    }

    /// Writes the AI config to `ai.json` and says so under the card.
    fn save_ai_config(&mut self, cx: &mut Context<Self>) {
        match self.ai.save() {
            Ok(()) => {
                self.ai_note = Some((t!("mkb_ai.saved").into_owned(), false));
            }
            Err(err) => {
                self.ai_note = Some((format!("{}: {err}", t!("mkb_ai.save_failed")), true));
            }
        }
        cx.notify();
    }

    /// Encrypts and saves the typed API key, then clears the box.
    fn save_ai_key(&mut self, cx: &mut Context<Self>) {
        let key = self.ai_key_input.read(cx).text();
        match crate::mkb_actions::set_ai_key(&key) {
            Ok(()) => {
                self.ai_key_input
                    .update(cx, |input, cx| input.set_text("", cx));
                self.ai_note = Some((t!("mkb_ai.key_saved").into_owned(), false));
            }
            Err(err) => {
                self.ai_note = Some((err, true));
            }
        }
        cx.notify();
    }

    /// Removes the saved API key.
    fn clear_ai_key(&mut self, cx: &mut Context<Self>) {
        match crate::mkb_actions::clear_ai_key() {
            Ok(()) => {
                self.ai_note = Some((t!("mkb_ai.key_cleared").into_owned(), false));
            }
            Err(err) => {
                self.ai_note = Some((err, true));
            }
        }
        cx.notify();
    }

    /// Writes the card's current inputs (model, base URL, a typed key) to disk first, so the
    /// test and the model fetch always run on what is on screen. False (with a note) when the
    /// key or the config could not be saved.
    fn persist_ai_inputs(&mut self, cx: &mut Context<Self>) -> bool {
        self.ai.model = self.ai_model_input.read(cx).text().trim().to_owned();
        self.ai.base_url = self.ai_base_input.read(cx).text().trim().to_owned();
        let typed = self.ai_key_input.read(cx).text();
        if !typed.trim().is_empty() {
            if let Err(err) = crate::mkb_actions::set_ai_key(&typed) {
                self.ai_note = Some((err, true));
                cx.notify();
                return false;
            }
            self.ai_key_input
                .update(cx, |input, cx| input.set_text("", cx));
        }
        match self.ai.save() {
            Ok(()) => true,
            Err(err) => {
                self.ai_note = Some((format!("{}: {err}", t!("mkb_ai.save_failed")), true));
                cx.notify();
                false
            }
        }
    }

    /// Fetches the provider's model list in the background; the answer lands in the card's
    /// model picker (see `Workspace::set_ai_models`).
    fn fetch_ai_models(&mut self, cx: &mut Context<Self>) {
        if !self.persist_ai_inputs(cx) {
            return;
        }
        self.ai_note = Some((t!("mkb_ai.fetching").into_owned(), false));
        cx.notify();
        std::thread::spawn(move || match crate::mkb_actions::fetch_ai_models() {
            Ok(ids) => {
                crate::api_host::post_ai_models(ids);
            }
            Err(err) => {
                crate::api_host::post_notice(
                    true,
                    rust_i18n::t!("mkb_act.fetch_models_failed", err = err).to_string(),
                );
            }
        });
    }

    /// Reloads the card from `ai.json` on disk (after editing the files by hand).
    fn reload_ai_from_disk(&mut self, cx: &mut Context<Self>) {
        self.ai = arke_mkb::ai::AiConfig::load();
        let model = self.ai.model.clone();
        let base = self.ai.base_url.clone();
        self.ai_model_input
            .update(cx, |input, cx| input.set_text(model, cx));
        self.ai_base_input
            .update(cx, |input, cx| input.set_text(base, cx));
        self.ai_key_input
            .update(cx, |input, cx| input.set_text("", cx));
        self.ai_note = Some((t!("mkb_ai.reloaded").into_owned(), false));
        cx.notify();
    }

    /// Saves the card, then sends the stepped connection test; the answer comes back as a
    /// notice naming the step that stopped it.
    fn test_ai_connection(&mut self, cx: &mut Context<Self>) {
        if !self.persist_ai_inputs(cx) {
            return;
        }
        self.ai_note = Some((t!("mkb_ai.testing").into_owned(), false));
        cx.notify();
        std::thread::spawn(move || {
            let (error, text) = match crate::mkb_actions::ai_test_detailed() {
                Ok(text) => (false, text),
                Err(err) => (true, err),
            };
            crate::api_host::post_notice(error, text);
        });
    }
}
