// SPDX-License-Identifier: GPL-2.0-only
//! Themed replacement for native confirmation dialogs, modelled on
//! `app/client/ConfirmWindow.xaml`: a compact borderless card centred over the
//! window that asked, with a title row, wrapped question text and a Cancel plus
//! primary action button. Enter confirms, Escape cancels.
use super::*;
use nekodrop_core::l10n::L;
use nekodrop_win_shell::chrome;

const WIDTH: f32 = 380.;
const HEADER: f32 = 40.;
const FOOTER: f32 = 53.;
const PAD_X: f32 = 20.;
const BODY_TOP: f32 = HEADER + 16.;
const BODY_W: f32 = WIDTH - PAD_X * 2.;
const BODY_GAP: f32 = 17.;
const MIN_H: f32 = 180.;
const MAX_H: f32 = 480.;

type OnOk = Box<dyn FnOnce(&mut Ui, &mut Context<Ui>)>;

struct Confirm {
    parent: WeakEntity<Ui>,
    text: String,
    primary: String,
    on_ok: Option<OnOk>,
    focus: FocusHandle,
    done: bool,
}

fn text_w(w: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut style = w.text_style();
    style.font_family = ui_face().into();
    style.font_weight = weight;
    let line = w
        .text_system()
        .shape_line(text.to_owned().into(), px(size), &[style.to_run(text.len())], None);
    f32::from(line.width)
}

fn height_for(app: &App, text: &str) -> f32 {
    let msg = module_fields::wrapped_height(app, text, BODY_W, 13.).max(18.);
    (BODY_TOP + msg + BODY_GAP + FOOTER)
        .clamp(MIN_H, MAX_H)
        .ceil()
}

/// Open the themed confirm window over the window that `owner` belongs to.
/// `on_ok` runs on the parent `Ui` after the confirm window has been removed;
/// cancelling (Cancel, Escape, close button) simply drops the callback.
pub fn open(
    cx: &mut Context<Ui>,
    owner: &Window,
    text: impl Into<String>,
    primary_label: impl Into<String>,
    on_ok: impl FnOnce(&mut Ui, &mut Context<Ui>) + 'static,
) {
    let text = thai::wrap(cx, text.into(), BODY_W, 13.);
    let primary = primary_label.into();
    let height = height_for(cx, &text) as i32;
    let parent = cx.weak_entity();
    let handle = placement::handle(owner);
    let bounds = owner.bounds();
    let sz = size(px(WIDTH), px(height as f32));
    let pos = Bounds::new(bounds.center() - point(sz.width / 2., sz.height / 2.), sz);
    let result = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(pos)),
            titlebar: None,
            is_resizable: false,
            is_minimizable: false,
            kind: WindowKind::PopUp,
            ..Default::default()
        },
        move |win, cx| {
            if let Some(rect) = chrome::owned_dialog_rect(handle, WIDTH as i32, height) {
                placement::place(win, rect);
            }
            placement::install_caption(win, false, false);
            win.set_window_title("NekoDrop");
            cx.new(move |cx| {
                let focus = cx.focus_handle();
                focus.focus(win);
                cx.on_release(move |_: &mut Confirm, _| {
                    if handle != 0 {
                        chrome::set_owner_enabled(handle, true);
                    }
                })
                .detach();
                Confirm {
                    parent,
                    text,
                    primary,
                    on_ok: Some(Box::new(on_ok)),
                    focus,
                    done: false,
                }
            })
        },
    );
    if result.is_ok() && handle != 0 {
        chrome::set_owner_enabled(handle, false);
    }
}

impl Confirm {
    fn accept(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.done {
            return;
        }
        self.done = true;
        let Some(on_ok) = self.on_ok.take() else {
            w.remove_window();
            return;
        };
        w.remove_window();
        let _ = self.parent.update(cx, |ui, cx| on_ok(ui, cx));
    }

    fn cancel(&mut self, w: &mut Window) {
        if self.done {
            return;
        }
        self.done = true;
        self.on_ok = None;
        w.remove_window();
    }
}

impl Render for Confirm {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let h = f32::from(w.viewport_size().height);
        let pill = L::t("dialog.ask");
        let pill_w = (text_w(w, &pill, 10.5, FontWeight::SEMIBOLD) + 14.).ceil();
        let cancel = L::t("set.cancel");
        let cancel_w = (text_w(w, &cancel, 12., FontWeight::NORMAL) + 30.)
            .ceil()
            .max(80.);
        let ok_w = (text_w(w, &self.primary, 12., FontWeight::SEMIBOLD) + 30.)
            .ceil()
            .max(80.);
        let btn_h = 32.;
        let btn_y = h - FOOTER + 1. + (FOOTER - 1. - btn_h) / 2.;
        let ok_x = WIDTH - 16. - ok_w;
        let cancel_x = ok_x - 8. - cancel_w;
        let body_h = (h - BODY_TOP - BODY_GAP - FOOTER).max(0.);
        let title_x = PAD_X + pill_w + 8.;
        let title_w = (WIDTH - 40. - title_x - 8.).max(0.);
        let primary = self.primary.clone();
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(material::background(w, cx))
            .font_family(ui_face())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(
                |s, e: &KeyDownEvent, w, cx| match e.keystroke.key.as_str() {
                    "enter" => s.accept(w, cx),
                    "escape" => s.cancel(w),
                    _ => {}
                },
            ))
            .child(at(0., 0., WIDTH - 40., HEADER).window_control_area(WindowControlArea::Drag))
            .child(
                at(PAD_X, (HEADER - 19.) / 2., pill_w, 19.)
                    .rounded(px(4.))
                    .bg(rgb(TINT))
                    .border_1()
                    .border_color(rgb(EDGE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(strong(label(pill, 10.5, TEAL))),
            )
            .child(strong(txt(
                title_x,
                HEADER / 2.,
                title_w,
                "NekoDrop",
                13.,
                INK,
            )))
            .child(click(
                at(WIDTH - 40., 0., 40., HEADER).child(icon(18., HEADER / 2., "\u{e8bb}", 10., SUB)),
                1,
                cx,
                |s, w, _| s.cancel(w),
            ))
            .child(at(0., HEADER, WIDTH, 1.).bg(rgb(EDGE)))
            .child(
                at(PAD_X, BODY_TOP, BODY_W, body_h)
                    .id("confirm-body")
                    .overflow_y_scroll()
                    .child(
                        div()
                            .w_full()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(rgb(INK))
                            .child(self.text.clone()),
                    ),
            )
            .child(at(0., h - FOOTER + 1., WIDTH, FOOTER - 1.).bg(rgb(PANEL)))
            .child(at(0., h - FOOTER, WIDTH, 1.).bg(rgb(EDGE)))
            .child(click(
                button(cancel_x, btn_y, cancel_w, btn_h, cancel, false),
                2,
                cx,
                |s, w, _| s.cancel(w),
            ))
            .child(click(
                button(ok_x, btn_y, ok_w, btn_h, primary, true),
                3,
                cx,
                |s, w, cx| s.accept(w, cx),
            ))
    }
}
