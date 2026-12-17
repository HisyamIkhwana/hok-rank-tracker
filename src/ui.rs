use std::time::Duration;

use gpui::{
    actions, div, img, prelude::*, px, rgb, App, Bounds, ClipboardItem, Context, Div, FocusHandle,
    KeyBinding, Render, Rgba, SharedString, Stateful, Task, Window, WindowBounds, WindowOptions,
};

use crate::assets;
use crate::model::{save_state, LadderTier, PublicState, SharedState};
use crate::server;

actions!(hok, [CopyUrl]);

pub struct TrackerView {
    shared: SharedState,
    snapshot: PublicState,
    focus_handle: FocusHandle,
    peak_input_handle: FocusHandle,
    peak_start_handle: FocusHandle,
    /// Raw text the user is typing for a Peak Points delta (digits only).
    peak_input: SharedString,
    /// Raw text for the absolute "poin awal" field (digits only).
    peak_start_input: SharedString,
    /// Whether the manual Peak input adds (+) or subtracts (-) points.
    peak_input_positive: bool,
    custom_delta: i32,
    message: SharedString,
    _refresh: Task<()>,
}

impl TrackerView {
    pub fn new(shared: SharedState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let peak_input_handle = cx.focus_handle();
        let peak_start_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let snapshot = shared.read().unwrap().public();

        let refresh = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                if this.update(cx, |view, cx| view.sync(cx)).is_err() {
                    break;
                }
            }
        });

        Self {
            shared,
            snapshot,
            focus_handle,
            peak_input_handle,
            peak_start_handle,
            peak_input: "".into(),
            peak_start_input: "".into(),
            peak_input_positive: true,
            custom_delta: 1,
            message: "Siap. Klik tombol atau gunakan F1–F6.".into(),
            _refresh: refresh,
        }
    }

    fn sync(&mut self, cx: &mut Context<Self>) {
        let next = self.shared.read().unwrap().public();
        if next != self.snapshot {
            self.snapshot = next;
            cx.notify();
        }
    }

    fn record(&mut self, win: bool, delta: i32, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            state.apply(win, delta);
            save_state(&state);
        }
        let text = if win {
            format!("Menang +{} tercatat", delta)
        } else if delta == 0 {
            "Kalah 0 (proteksi) tercatat".to_string()
        } else {
            format!("Kalah -{} tercatat", -delta)
        };
        self.message = text.into();
        self.sync(cx);
    }

    fn pick_tier(&mut self, tier: LadderTier, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            state.set_ladder(tier, 0, 0);
            save_state(&state);
        }
        self.message = format!("Diset ke {} III", tier.name()).into();
        self.sync(cx);
    }

    fn to_king(&mut self, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            let stars = if state.in_king { state.king_stars } else { 0 };
            state.set_king(stars);
            save_state(&state);
        }
        self.message = "Mode Grandmaster+ aktif".into();
        self.sync(cx);
    }

    fn step_division(&mut self, direction: i32, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            if !state.in_king {
                let tier = state.tier;
                let max = tier.divisions() - 1;
                let next = (state.division_index as i32 + direction).clamp(0, max as i32) as u8;
                state.set_ladder(tier, next, 0);
                save_state(&state);
            }
        }
        self.sync(cx);
    }

    fn step_stars(&mut self, direction: i32, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            let tier = state.tier;
            let division_index = state.division_index;
            let king_stars = state.king_stars;
            let stars_in_division = state.stars_in_division;
            if state.in_king {
                state.set_king((king_stars + direction as i64).max(0));
            } else {
                let cap = tier.stars_per_division();
                let next = (stars_in_division as i32 + direction).clamp(0, cap as i32) as u8;
                state.set_ladder(tier, division_index, next);
            }
            save_state(&state);
        }
        self.sync(cx);
    }

    fn custom_win(&mut self, cx: &mut Context<Self>) {
        let delta = self.custom_delta;
        self.record(true, delta, cx);
    }

    fn custom_loss(&mut self, cx: &mut Context<Self>) {
        let delta = self.custom_delta;
        self.record(false, -delta, cx);
    }

    fn peak_add(&mut self, delta: i32, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            state.apply_peak(delta);
            save_state(&state);
        }
        self.message = if delta >= 0 {
            format!("Peak +{} poin tercatat", delta)
        } else {
            format!("Peak {} poin tercatat", delta)
        }
        .into();
        self.sync(cx);
    }

    /// Switch between the normal ranked ladder and Peak Tournament tracking.
    fn set_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            state.set_mode(mode);
            save_state(&state);
        }
        self.message = if mode == "peak" {
            "Mode Peak Rank aktif".into()
        } else {
            "Mode Ranked biasa aktif".into()
        };
        self.sync(cx);
    }

    /// Move keyboard focus into the manual Peak Points field.
    fn focus_peak_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.peak_input_handle, cx);
        cx.notify();
    }

    /// Common digit/backspace/enter handling for a numeric text field.
    /// Returns true when Enter was pressed.
    fn numeric_key(
        text: &mut SharedString,
        keystroke: &gpui::Keystroke,
        cx: &mut Context<Self>,
    ) -> bool {
        if keystroke.modifiers.control || keystroke.modifiers.alt {
            return false;
        }
        match keystroke.key.as_str() {
            "backspace" => {
                let mut s = text.to_string();
                s.pop();
                *text = s.into();
                cx.notify();
                false
            }
            "enter" | "return" | "num_enter" | "kp_enter" => true,
            _ => {
                // Printable character first; fall back to the key name for
                // layouts where `key_char` is unset for digit keys.
                let fallback = keystroke.key.to_string();
                let ch = keystroke
                    .key_char
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(fallback.as_str());
                if ch.len() == 1 && ch.as_bytes()[0].is_ascii_digit() {
                    let mut s = text.to_string();
                    if s.len() < 5 {
                        s.push_str(ch);
                        *text = s.into();
                        cx.notify();
                    }
                }
                false
            }
        }
    }

    /// Handle a key typed into the manual Peak Points delta field.
    fn peak_input_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        if Self::numeric_key(&mut self.peak_input, &event.keystroke, cx) {
            self.apply_peak_input(cx);
        }
    }

    /// Handle a key typed into the absolute "poin awal" field.
    fn peak_start_key(&mut self, event: &gpui::KeyDownEvent, cx: &mut Context<Self>) {
        if Self::numeric_key(&mut self.peak_start_input, &event.keystroke, cx) {
            self.apply_peak_start(cx);
        }
    }

    fn apply_peak_input(&mut self, cx: &mut Context<Self>) {
        let text = self.peak_input.to_string();
        if text.is_empty() {
            return;
        }
        let amount: i32 = match text.parse() {
            Ok(v) if v > 0 => v,
            _ => return,
        };
        let delta = if self.peak_input_positive { amount } else { -amount };
        self.peak_add(delta, cx);
        self.peak_input = "".into();
        cx.notify();
    }

    fn apply_peak_start(&mut self, cx: &mut Context<Self>) {
        let text = self.peak_start_input.to_string();
        if text.is_empty() {
            return;
        }
        let points: i64 = match text.parse() {
            Ok(v) => v,
            _ => return,
        };
        {
            let mut state = self.shared.write().unwrap();
            state.set_peak_points(points);
            save_state(&state);
        }
        self.message = format!("Poin awal Peak diset ke {}", points.max(0)).into();
        self.peak_start_input = "".into();
        self.sync(cx);
        cx.notify();
    }

    fn focus_peak_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.peak_start_handle, cx);
        cx.notify();
    }

    fn clear_peak_history(&mut self, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            state.reset_peak_history();
            save_state(&state);
        }
        self.message = "Riwayat Peak dihapus (poin tetap)".into();
        self.sync(cx);
    }

    fn toggle_peak_sign(&mut self, cx: &mut Context<Self>) {
        self.peak_input_positive = !self.peak_input_positive;
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        {
            let mut state = self.shared.write().unwrap();
            state.reset_stats();
            save_state(&state);
        }
        self.message = "Statistik rank direset (poin Peak tetap)".into();
        self.sync(cx);
    }

    fn copy_url(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(server::URL.to_string()));
        self.message = "URL OBS disalin".into();
        cx.notify();
    }

    fn on_copy(&mut self, _: &CopyUrl, window: &mut Window, cx: &mut Context<Self>) {
        self.copy_url(window, cx);
    }

    fn ladder_info(&self) -> (String, u8, u8, bool) {
        let state = self.shared.read().unwrap();
        (
            state.division_label(),
            state.division_index,
            state.stars_in_division,
            state.in_king,
        )
    }

    fn progress(&self) -> (f32, String) {
        let state = self.shared.read().unwrap();
        if state.in_king {
            let stars = state.king_stars;
            if stars < 25 {
                (stars as f32 / 25.0, format!("{stars} / 25 menuju Mythic"))
            } else if stars < 50 {
                (
                    (stars - 25) as f32 / 25.0,
                    format!("{stars} / 50 menuju Epic"),
                )
            } else if stars < 100 {
                (
                    (stars - 50) as f32 / 50.0,
                    format!("{stars} / 100 menuju Legend"),
                )
            } else {
                (1.0, format!("★ {stars} · Legend tercapai"))
            }
        } else {
            let cap = state.tier.stars_per_division();
            (
                state.stars_in_division as f32 / cap as f32,
                format!(
                    "{} / {} bintang divisi {}",
                    state.stars_in_division,
                    cap,
                    state.division_label()
                ),
            )
        }
    }

    /// Peak Tournament (Turnamen Puncak) points counter panel.
    /// Points are entered manually (arbitrary delta, e.g. +11, +13, +15).
    fn peak_panel(&self, cx: &mut Context<Self>) -> Div {
        let points = self.snapshot.peak_points;
        let label = self.snapshot.peak_label.clone();
        let emblem = assets::badge_image("peak");
        let sign = if self.peak_input_positive { "+" } else { "\u{2212}" };
        let sign_color = if self.peak_input_positive {
            rgb(0x4ade80)
        } else {
            rgb(0xf87171)
        };
        let input_text = if self.peak_input.is_empty() {
            "0".to_string()
        } else {
            self.peak_input.to_string()
        };
        let input_color = if self.peak_input.is_empty() {
            rgb(0x5b6b85)
        } else {
            rgb(0xffffff)
        };
        let start_text = if self.peak_start_input.is_empty() {
            format!("{points}")
        } else {
            self.peak_start_input.to_string()
        };
        let start_color = if self.peak_start_input.is_empty() {
            rgb(0x5b6b85)
        } else {
            rgb(0xffffff)
        };

        panel("Peak Points")
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(72.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if let Some(image) = emblem {
                                img(image)
                                    .id("peak-emblem")
                                    .size(px(68.0))
                                    .into_any_element()
                            } else {
                                div().size(px(68.0)).into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_3xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(rgb(0xffd166))
                                    .child(format!("{points}")),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Peak Points"),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py_1()
                                    .rounded_md()
                                    .bg(rgb(0x1e2c49))
                                    .text_xs()
                                    .text_color(rgb(0x8ab4ff))
                                    .child(label),
                            ),
                    ),
            )
            .child(
                panel("Atur poin awal")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(120.0))
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Poin awal"),
                            )
                            .child(
                                div()
                                    .id("peak-start-input")
                                    .track_focus(&self.peak_start_handle)
                                    .on_key_down(cx.listener(|view, event, _, cx| {
                                        view.peak_start_key(event, cx)
                                    }))
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.focus_peak_start(window, cx);
                                    }))
                                    .h(px(38.0))
                                    .w(px(96.0))
                                    .px_3()
                                    .flex()
                                    .items_center()
                                    .justify_start()
                                    .rounded_lg()
                                    .bg(rgb(0x1a2742))
                                    .border_1()
                                    .border_color(rgb(0x3b517a))
                                    .cursor_text()
                                    .text_lg()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(start_color)
                                    .child(start_text),
                            )
                            .child(
                                btn("peak-start-apply", "Terapkan", 0x1d4ed8, 0x2563eb)
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        view.apply_peak_start(cx)
                                    })),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Isi angka lalu Enter / Terapkan"),
                            ),
                    )
                    .child(caption(
                        "Mengganti total poin langsung, misalnya awal musim 1200 atau sesuai poin saat ini.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        div()
                            .w(px(120.0))
                            .text_sm()
                            .text_color(rgb(0x8fa3c8))
                            .child("Tambah / kurangi"),
                    )
                    .child(
                        btn("peak-sign", sign, if self.peak_input_positive { 0x16803d } else { 0xb91c1c }, if self.peak_input_positive { 0x1c9a4a } else { 0xdc2626 })
                            .on_click(cx.listener(|view, _, _, cx| view.toggle_peak_sign(cx))),
                    )
                    .child(
                        div()
                            .id("peak-input")
                            .track_focus(&self.peak_input_handle)
                            .on_key_down(cx.listener(|view, event, _, cx| view.peak_input_key(event, cx)))
                            .on_click(cx.listener(|view, _, window, cx| {
                                view.focus_peak_input(window, cx);
                            }))
                            .h(px(38.0))
                            .w(px(96.0))
                            .px_3()
                            .flex()
                            .items_center()
                            .justify_start()
                            .rounded_lg()
                            .bg(rgb(0x1a2742))
                            .border_1()
                            .border_color(rgb(0x3b517a))
                            .cursor_text()
                            .text_lg()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(input_color)
                            .child(input_text),
                    )
                    .child(
                        btn("peak-apply", "Terapkan", 0x1d4ed8, 0x2563eb).on_click(
                            cx.listener(|view, _, _, cx| view.apply_peak_input(cx)),
                        ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(sign_color)
                            .child(format!("{} poin", sign)),
                    ),
            )
            .child(
                panel("Riwayat poin")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(caption("Catatan perubahan poin Peak."))
                            .child(
                                btn("peak-clear-history", "Reset riwayat", 0x4b5563, 0x64748b)
                                    .on_click(cx.listener(|view, _, _, cx| view.clear_peak_history(cx))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(self.snapshot.peak_history.iter().map(|entry| {
                                div()
                                    .px_3()
                                    .py_1()
                                    .rounded_lg()
                                    .bg(if entry.win {
                                        rgb(0x143a2a)
                                    } else {
                                        rgb(0x3a1d22)
                                    })
                                    .border_1()
                                    .border_color(if entry.win {
                                        rgb(0x236b47)
                                    } else {
                                        rgb(0x7f2f38)
                                    })
                                    .text_sm()
                                    .text_color(if entry.win {
                                        rgb(0x86efac)
                                    } else {
                                        rgb(0xfca5a5)
                                    })
                                    .child(format!("{} · {}", entry.label, entry.time))
                            })),
                    ),
            )
            .child(caption(
                "Delta: klik kotak, ketik poin (mis. 11, 13, 15), pilih + atau −, lalu Enter / Terapkan. Poin awal mengganti total langsung.",
            ))
    }
}

fn btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    bg: u32,
    hover: u32,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .h(px(38.0))
        .min_w(px(64.0))
        .px_4()
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .bg(rgb(bg))
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(hover)))
        .child(label.into())
}

fn caption(text: impl Into<SharedString>) -> Div {
    div()
        .text_sm()
        .text_color(rgb(0x8fa3c8))
        .child(text.into())
}

/// A tab in the Ranked / Peak mode switch. `active` highlights the selected one.
fn mode_tab(id: &'static str, label: &'static str, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(36.0))
        .px_4()
        .flex()
        .items_center()
        .justify_center()
        .rounded_lg()
        .bg(if active { rgb(0x1d4ed8) } else { rgb(0x1a2742) })
        .border_1()
        .border_color(if active { rgb(0x3b82f6) } else { rgb(0x2b3c5d) })
        .text_color(if active { rgb(0xffffff) } else { rgb(0x8fa3c8) })
        .cursor_pointer()
        .hover(move |style| style.bg(if active { rgb(0x2563eb) } else { rgb(0x24365a) }))
        .child(label)
}

fn panel(title: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded_lg()
        .bg(rgb(0x0f1a30))
        .border_1()
        .border_color(rgb(0x223252))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(rgb(0xdce7ff))
                .child(title.to_string()),
        )
}

fn stat_card(label: &str, value: String, color: Rgba) -> Div {    div()
        .flex_1()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .rounded_lg()
        .bg(rgb(0x121d35))
        .border_1()
        .border_color(rgb(0x25365a))
        .child(
            div()
                .text_sm()
                .text_color(rgb(0x8fa3c8))
                .child(label.to_string()),
        )
        .child(
            div()
                .text_xl()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(color)
                .child(value),
        )
}

impl Render for TrackerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (division_label, _, _stars_in_division, in_king) = self.ladder_info();
        let (progress, progress_label) = self.progress();
        let badge = assets::badge_image(&self.snapshot.rank_slug);
        let snapshot = self.snapshot.clone();
        let bar_width = 820.0;
        let is_peak = snapshot.mode == "peak";

        div()
            .id("tracker")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_copy))
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_6()
            .bg(rgb(0x0a1020))
            .text_color(rgb(0xe8eefc))
            .overflow_y_scroll()
            .child(
                // Mode switch: Ranked biasa vs Peak Rank.
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(0x8fa3c8))
                            .child("Tampilkan:"),
                    )
                    .child(
                        mode_tab("mode-ranked", "Ranked Biasa", !is_peak)
                            .on_click(cx.listener(|view, _, _, cx| view.set_mode("ranked", cx))),
                    )
                    .child(
                        mode_tab("mode-peak", "Peak Rank", is_peak)
                            .on_click(cx.listener(|view, _, _, cx| view.set_mode("peak", cx))),
                    ),
            )
            .child({
        let ranked_view: Div = div().flex().flex_col().gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_5()
                    .p_5()
                    .rounded_xl()
                    .bg(rgb(0x121d35))
                    .border_1()
                    .border_color(rgb(0x25365a))
                    .child(
                        div()
                            .size(px(112.0))
                            .rounded_lg()
                            .bg(rgb(0x17191f))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if let Some(image) = badge {
                                img(image)
                                    .id("rank-badge")
                                    .size(px(104.0))
                                    .into_any_element()
                            } else {
                                div()
                                    .size(px(104.0))
                                    .bg(rgb(0x1e293b))
                                    .rounded_lg()
                                    .child("?")
                                    .into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Rank saat ini"),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(snapshot.rank.clone()),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .text_color(rgb(0xffd166))
                                    .child(format!("★ {} bintang", snapshot.stars)),
                            )
                            .child(
                                div()
                                    .h(px(9.0))
                                    .w(px(bar_width))
                                    .rounded_lg()
                                    .bg(rgb(0x1e2c49))
                                    .child(
                                        div()
                                            .h(px(9.0))
                                            .w(px(bar_width * progress.clamp(0.0, 1.0)))
                                            .rounded_lg()
                                            .bg(rgb(0xffd166)),
                                    ),
                            )
                            .child(caption(progress_label)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_3()
                    .child(stat_card(
                        "Menang",
                        snapshot.wins.to_string(),
                        rgb(0x4ade80),
                    ))
                    .child(stat_card(
                        "Kalah",
                        snapshot.losses.to_string(),
                        rgb(0xf87171),
                    ))
                    .child(stat_card(
                        "Win rate",
                        format!("{:.1}%", snapshot.win_rate),
                        rgb(0xffd166),
                    )),
            )
            .child(
                panel("Atur rank awal")
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(LadderTier::ALL.iter().map(|tier| {
                                let tier = *tier;
                                btn(
                                    format!("tier-{}", tier.name()),
                                    tier.name(),
                                    0x2b3c5d,
                                    0x3b517a,
                                )
                                .on_click(cx.listener(move |view, _, _, cx| {
                                    view.pick_tier(tier, cx)
                                }))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                btn("king-btn", "Grandmaster+", 0x8a6a1c, 0xa88428).on_click(
                                    cx.listener(|view, _, _, cx| view.to_king(cx)),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(58.0))
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Divisi"),
                            )
                            .child(
                                btn("div-down", "−", 0x2b3c5d, 0x3b517a).on_click(cx.listener(
                                    |view, _, _, cx| view.step_division(-1, cx),
                                )),
                            )
                            .child(
                                div()
                                    .w(px(34.0))
                                    .text_center()
                                    .child(if in_king {
                                        "—".to_string()
                                    } else {
                                        division_label
                                    }),
                            )
                            .child(
                                btn("div-up", "+", 0x2b3c5d, 0x3b517a).on_click(cx.listener(
                                    |view, _, _, cx| view.step_division(1, cx),
                                )),
                            )
                            .child(
                                div()
                                    .w(px(58.0))
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Bintang"),
                            )
                            .child(
                                btn("star-down", "−", 0x2b3c5d, 0x3b517a).on_click(cx.listener(
                                    |view, _, _, cx| view.step_stars(-1, cx),
                                )),
                            )
                            .child(
                                div()
                                    .w(px(54.0))
                                    .text_center()
                                    .text_color(rgb(0xffd166))
                                    .child(format!("{}", snapshot.stars_text)),
                            )
                            .child(
                                btn("star-up", "+", 0x2b3c5d, 0x3b517a).on_click(cx.listener(
                                    |view, _, _, cx| view.step_stars(1, cx),
                                )),
                            ),
                    ),
            )
            .child(
                panel("Catat pertandingan")
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(58.0))
                                    .text_sm()
                                    .text_color(rgb(0x4ade80))
                                    .child("Menang"),
                            )
                            .child(
                                btn("win-1", "+1", 0x16803d, 0x1c9a4a).on_click(cx.listener(
                                    |view, _, _, cx| view.record(true, 1, cx),
                                )),
                            )
                            .child(
                                btn("win-2", "+2", 0x16803d, 0x1c9a4a).on_click(cx.listener(
                                    |view, _, _, cx| view.record(true, 2, cx),
                                )),
                            )
                            .child(
                                btn("win-3", "+3", 0x16803d, 0x1c9a4a).on_click(cx.listener(
                                    |view, _, _, cx| view.record(true, 3, cx),
                                )),
                            )
                            .child(
                                div()
                                    .w(px(58.0))
                                    .text_sm()
                                    .text_color(rgb(0xf87171))
                                    .child("Kalah"),
                            )
                            .child(
                                btn("lose-1", "−1", 0xb91c1c, 0xdc2626).on_click(cx.listener(
                                    |view, _, _, cx| view.record(false, -1, cx),
                                )),
                            )
                            .child(
                                btn("lose-0", "0 proteksi", 0x7f1d1d, 0x991b1b).on_click(
                                    cx.listener(|view, _, _, cx| view.record(false, 0, cx)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(92.0))
                                    .text_sm()
                                    .text_color(rgb(0x8fa3c8))
                                    .child("Delta custom"),
                            )
                            .child(
                                btn("custom-down", "−", 0x2b3c5d, 0x3b517a).on_click(
                                    cx.listener(|view, _, _, cx| {
                                        view.custom_delta = (view.custom_delta - 1).max(1);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                div()
                                    .w(px(34.0))
                                    .text_center()
                                    .text_color(rgb(0xffd166))
                                    .child(self.custom_delta.to_string()),
                            )
                            .child(
                                btn("custom-up", "+", 0x2b3c5d, 0x3b517a).on_click(
                                    cx.listener(|view, _, _, cx| {
                                        view.custom_delta = (view.custom_delta + 1).min(20);
                                        cx.notify();
                                    }),
                                ),
                            )
                            .child(
                                btn("custom-win", "Menang", 0x16803d, 0x1c9a4a).on_click(
                                    cx.listener(|view, _, _, cx| view.custom_win(cx)),
                                ),
                            )
                            .child(
                                btn("custom-lose", "Kalah", 0xb91c1c, 0xdc2626).on_click(
                                    cx.listener(|view, _, _, cx| view.custom_loss(cx)),
                                ),
                            ),
                    )
                    .child(caption(
                        "Global: F1 +1 · F2 +2 · F3 +3 · F4 kalah −1 · F5 proteksi · F6 reset statistik · F7 salin URL (saat fokus)",
                    )),
            )
            .child(
                panel("5 pertandingan terakhir").child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .children(snapshot.history.iter().map(|entry| {
                            div()
                                .px_3()
                                .py_1()
                                .rounded_lg()
                                .bg(if entry.win {
                                    rgb(0x143a2a)
                                } else {
                                    rgb(0x3a1d22)
                                })
                                .border_1()
                                .border_color(if entry.win {
                                    rgb(0x236b47)
                                } else {
                                    rgb(0x7f2f38)
                                })
                                .text_sm()
                                .text_color(if entry.win {
                                    rgb(0x86efac)
                                } else {
                                    rgb(0xfca5a5)
                                })
                                .child(format!("{} · {}", entry.label, entry.time))
                        })),
                ),
            );
        if is_peak {
            self.peak_panel(cx).into_any_element()
        } else {
            ranked_view.into_any_element()
        }
            })
            .child(
                div()
                    .mt_auto()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded_lg()
                            .bg(rgb(0x121d35))
                            .border_1()
                            .border_color(rgb(0x25365a))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_sm()
                                    .text_color(rgb(0x8ab4ff))
                                    .child(server::URL),
                            )
                            .child(
                                btn("copy-url", "Salin URL", 0x1d4ed8, 0x2563eb).on_click(
                                    cx.listener(|view, _, window, cx| view.copy_url(window, cx)),
                                ),
                            )
                            .child(
                                btn("reset", "Reset", 0x4b5563, 0x64748b).on_click(
                                    cx.listener(|view, _, _, cx| view.reset(cx)),
                                ),
                            ),
                    )
                    .child(div().text_sm().text_color(rgb(0x94a3b8)).child(self.message.clone())),
            )
    }
}

pub fn open_window(cx: &mut App, shared: SharedState) {
    cx.bind_keys([KeyBinding::new("f7", CopyUrl, None)]);

    let bounds = Bounds::centered(None, gpui::size(px(1180.0), px(1000.0)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        |window, cx| cx.new(|cx| TrackerView::new(shared, window, cx)),
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}
