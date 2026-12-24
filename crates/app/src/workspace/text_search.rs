//! MK-B: shared text search and copy-selection widgets for the AI chat and DocNano panels.
//! One implementation, two panels: the pure matching lives in `arke_mkb::docnano_text`.

use gpui::{AnyElement, ClickEvent, Context, div, prelude::*};
use rust_i18n::t;

use super::Workspace;
use super::settings_panel::text_button;
use crate::text_input::TextInput;
use crate::theme;

/// Moves `current` to the next (`forward`) or previous match across `lines` and returns the
/// line index and byte offset of that match. `None` when there are no matches.
pub(super) fn step_match(
    current: &mut Option<usize>,
    lines: &[&str],
    query: &str,
    forward: bool,
) -> Option<(usize, usize)> {
    let counts: Vec<usize> = lines
        .iter()
        .map(|text| arke_mkb::docnano_text::match_ranges(text, query).len())
        .collect();
    let total: usize = counts.iter().sum();
    if total == 0 {
        *current = None;
        return None;
    }
    let next = match *current {
        None if forward => 0,
        None => total - 1,
        Some(ix) => {
            let ix = ix.min(total - 1);
            if forward {
                (ix + 1) % total
            } else {
                (ix + total - 1) % total
            }
        }
    };
    *current = Some(next);
    let mut seen = 0;
    for (line, count) in counts.iter().enumerate() {
        if next < seen + count {
            let ranges = arke_mkb::docnano_text::match_ranges(lines[line], query);
            return ranges.get(next - seen).map(|range| (line, range.start));
        }
        seen += count;
    }
    None
}

/// The search box, result count, and prev/next buttons, shared by both panels.
pub(super) fn search_row(
    input: &gpui::Entity<TextInput>,
    query: &str,
    lines: &[&str],
    current: Option<usize>,
    ids: (&'static str, &'static str, &'static str),
    step: fn(&mut Workspace, bool, &mut Context<Workspace>),
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let hits: usize = lines
        .iter()
        .map(|text| arke_mkb::docnano_text::match_ranges(text, query).len())
        .sum();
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
                .child(input.clone()),
        )
        .when(!query.trim().is_empty(), |d| {
            let position = current
                .map(|ix| format!("{}/", (ix + 1).min(hits.max(1))))
                .unwrap_or_default();
            d.child(
                div()
                    .text_size(theme::fs_12())
                    .text_color(theme::text_muted())
                    .child(t!("mkb_docnano.hits", position = position, hits = hits)),
            )
            .child(text_button(
                ids.1,
                t!("mkb_docnano.prev"),
                cx.listener(move |this, _: &ClickEvent, _, cx| step(this, false, cx)),
            ))
            .child(text_button(
                ids.2,
                t!("mkb_docnano.next"),
                cx.listener(move |this, _: &ClickEvent, _, cx| step(this, true, cx)),
            ))
        })
        .into_any_element()
}

/// Scrolls `scroll` so `top` is just below the viewport top.
pub(super) fn scroll_to(scroll: &gpui::ScrollHandle, top: gpui::Pixels) {
    let viewport = scroll.bounds();
    if viewport.size.width <= gpui::Pixels::ZERO {
        return;
    }
    let offset = scroll.offset();
    let max = scroll.max_offset();
    let y = (offset.y - (top - viewport.top()) + theme::s_8()).clamp(-max.y, gpui::Pixels::ZERO);
    scroll.set_offset(gpui::point(offset.x, y));
}

/// Highlight styles for every match in `text`: strong for `current`, light for the rest.
pub(super) fn highlights(
    text: &str,
    query: &str,
    current: Option<usize>,
    seen: &mut usize,
) -> Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> {
    let ranges = arke_mkb::docnano_text::match_ranges(text, query);
    let marks = ranges
        .iter()
        .enumerate()
        .map(|(k, range)| {
            let hit = current == Some(*seen + k);
            let mut color: gpui::Hsla = theme::danger().into();
            color.a = if hit { 0.5 } else { 0.16 };
            (
                range.clone(),
                gpui::HighlightStyle {
                    background_color: Some(color),
                    ..gpui::HighlightStyle::default()
                },
            )
        })
        .collect();
    *seen += ranges.len();
    marks
}
