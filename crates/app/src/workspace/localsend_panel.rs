//! MK-B: the native LocalSend v2 side panel (`arke_localsend` owns the LAN service).
//!
//! Send and receive happen here, inside MK-B: no other app is started. Incoming requests always
//! wait for an explicit Accept or Decline; received files stay in the chosen folder.

use std::path::PathBuf;

use gpui::{AnyElement, ClickEvent, Context, Window, div, prelude::*, svg};
use rust_i18n::t;

use super::settings_panel::text_button;
use super::{LocalsendPanel, Workspace};
use crate::assets::Icon;
use crate::theme;

impl Workspace {
    /// Toolbar button or `Ctrl+Alt+E`: opens the panel and starts the LAN service once.
    pub(super) fn toggle_localsend_panel(
        &mut self,
        _: &LocalsendPanel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.localsend_open = !self.localsend_open;
        if self.localsend_open && self.localsend.is_none() {
            self.start_localsend(cx);
        }
        self.focus_active(window, cx);
        cx.notify();
    }

    pub(super) fn start_localsend(&mut self, cx: &mut Context<Self>) {
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "MK-B".to_owned());
        let alias = format!("MK-B ({host})");
        let destination = self
            .active_view()
            .read(cx)
            .current_path()
            .map(PathBuf::from)
            .unwrap_or_else(|| arke_mkb::data_dir().join("localsend").join("received"));
        let (tx, rx) = flume::unbounded();
        match arke_localsend::start(
            alias,
            destination,
            arke_mkb::localsend_proto::DEFAULT_PORT,
            tx,
        ) {
            Ok(handle) => {
                self.localsend = Some(handle);
                std::thread::spawn(move || {
                    while let Ok(event) = rx.recv() {
                        crate::api_host::post_localsend_event(event);
                    }
                });
            }
            Err(err) => {
                self.localsend_status
                    .push(t!("mkb_ls.start_error", err = err).to_string());
            }
        }
    }

    /// An event from the LocalSend background threads.
    pub(crate) fn handle_localsend_event(
        &mut self,
        event: arke_localsend::Event,
        cx: &mut Context<Self>,
    ) {
        use arke_localsend::Event;
        match event {
            Event::Devices(devices) => self.localsend_devices = devices,
            Event::Incoming { alias, files, pin } => {
                self.localsend_incoming = Some((alias, files, pin));
            }
            Event::Status(line) => {
                if line.starts_with("استُلم") {
                    self.localsend_status.push(line);
                }
            }
            Event::Error(err) => self.localsend_status.push(err),
        }
        cx.notify();
    }

    /// Called by the Accept/Decline buttons for the pending incoming transfer.
    fn decide_localsend(&mut self, accept: bool, cx: &mut Context<Self>) {
        if let Some(handle) = &self.localsend {
            handle.decide(accept);
        }
        self.localsend_incoming = None;
        cx.notify();
    }

    /// Sends the selected files to `index` in the nearby-device list.
    fn send_localsend(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(handle) = self.localsend.clone() else {
            return;
        };
        let Some(device) = self.localsend_devices.get(index).cloned() else {
            return;
        };
        let paths = self.active_view().read(cx).selected_paths();
        if paths.is_empty() {
            self.localsend_status
                .push(t!("mkb_ls.no_selection").to_string());
            cx.notify();
            return;
        }
        let pin = self.localsend_pin.read(cx).text().trim().to_owned();
        let pin = (!pin.is_empty()).then_some(pin);
        let ip = self.localsend_ip.read(cx).text().trim().to_owned();
        let target = if ip.is_empty() {
            device
        } else {
            arke_localsend::NearbyDevice {
                info: device.info.clone(),
                ip: ip.parse().unwrap_or(device.ip),
            }
        };
        std::thread::spawn(
            move || match handle.send_files(&target, &paths, pin.as_deref()) {
                Ok(count) => {
                    crate::api_host::post_localsend_event(arke_localsend::Event::Status(
                        t!("mkb_ls.sent", count = count).to_string(),
                    ));
                }
                Err(err) if err == "NEED_PIN" => {
                    crate::api_host::post_localsend_event(arke_localsend::Event::Status(
                        t!("mkb_ls.need_pin").to_string(),
                    ));
                }
                Err(err) => {
                    crate::api_host::post_localsend_event(arke_localsend::Event::Status(
                        t!("mkb_ls.send_error", err = err).to_string(),
                    ));
                }
            },
        );
    }

    /// The LocalSend panel; nothing while closed.
    pub(super) fn render_localsend_panel(
        &self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.localsend_open {
            return None;
        }
        let mut body = div()
            .id("localsend-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.localsend_scroll)
            .px(theme::s_16())
            .py(theme::s_12())
            .flex()
            .flex_col()
            .gap(theme::s_12());
        if let Some(handle) = &self.localsend {
            body = body.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_ls.pin", pin = handle.pin()).to_string()),
            );
            if let Some((alias, files, pin)) = &self.localsend_incoming {
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme::s_8())
                        .rounded(theme::r_8())
                        .border_1()
                        .border_color(theme::signal())
                        .bg(theme::wash())
                        .px(theme::s_12())
                        .py(theme::s_8())
                        .child(
                            div()
                                .text_size(theme::fs_13())
                                .text_color(theme::text())
                                .child(
                                    t!(
                                        "mkb_ls.incoming",
                                        alias = alias.clone(),
                                        files = files.join("، ")
                                    )
                                    .to_string(),
                                ),
                        )
                        .when(!pin.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(theme::fs_12())
                                    .text_color(theme::signal())
                                    .child(t!("mkb_ls.pin", pin = pin.clone()).to_string()),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .gap(theme::s_8())
                                .child(text_button(
                                    "ls-accept",
                                    t!("mkb_ls.accept"),
                                    cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.decide_localsend(true, cx);
                                    }),
                                ))
                                .child(text_button(
                                    "ls-decline",
                                    t!("mkb_ls.decline"),
                                    cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.decide_localsend(false, cx);
                                    }),
                                )),
                        ),
                );
            }
            body = body.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_ls.devices").to_string()),
            );
            if self.localsend_devices.is_empty() {
                body = body.child(
                    div()
                        .text_size(theme::fs_13())
                        .text_color(theme::text_muted())
                        .child(t!("mkb_ls.no_devices").to_string()),
                );
            }
            for (ix, device) in self.localsend_devices.iter().enumerate() {
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme::s_8())
                        .rounded(theme::r_8())
                        .border_1()
                        .border_color(theme::line())
                        .bg(theme::surface())
                        .px(theme::s_12())
                        .py(theme::s_8())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(theme::fs_13())
                                .text_color(theme::text())
                                .child(format!("{} · {}", device.info.alias, device.ip)),
                        )
                        .child(
                            crate::components::Button::new(
                                format!("ls-send-{ix}"),
                                t!("mkb_ls.send"),
                            )
                            .in_row()
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.send_localsend(ix, cx);
                            }))
                            .into_any_element(),
                        ),
                );
            }
        }
        for line in self.localsend_status.iter().rev().take(8) {
            body = body.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(line.clone()),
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
                                .path(Icon::Send.path())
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
                                        .child(t!("mkb_ls.title").to_string()),
                                )
                                .child(
                                    div()
                                        .text_size(theme::fs_12())
                                        .text_color(theme::text_muted())
                                        .child(t!("mkb_ls.subtitle").to_string()),
                                ),
                        )
                        .child(div().flex_1())
                        .child(text_button(
                            "ls-close",
                            t!("mkb_ls.close"),
                            cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.localsend_open = false;
                                this.focus_active(window, cx);
                                cx.notify();
                            }),
                        )),
                )
                .child(body)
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
                        .child(
                            crate::components::field_frame(false)
                                .flex_1()
                                .min_w_0()
                                .child(self.localsend_pin.clone()),
                        )
                        .child(
                            crate::components::field_frame(false)
                                .w(theme::scaled_px(150.))
                                .flex_none()
                                .child(self.localsend_ip.clone()),
                        )
                        .child(text_button(
                            "ls-send-selected",
                            t!("mkb_ls.send_selected"),
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                if let Some(ix) = (0..this.localsend_devices.len()).next() {
                                    this.send_localsend(ix, cx);
                                }
                            }),
                        )),
                )
                .into_any_element(),
        )
    }
}
