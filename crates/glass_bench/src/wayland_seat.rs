use glass_bench_core::input::Point;
use glass_bench_core::text_focus::{KeyboardHint, KeyboardRequest};
use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::client::protocol::{wl_seat, wl_surface, wl_touch};
use smithay_client_toolkit::reexports::client::{Connection, Proxy, QueueHandle};
use smithay_client_toolkit::reexports::protocols::wp::text_input::zv3::client::{
    zwp_text_input_manager_v3::{self, ZwpTextInputManagerV3},
    zwp_text_input_v3::{self, ChangeCause, ZwpTextInputV3},
};
use smithay_client_toolkit::seat::touch::TouchHandler;

use crate::wayland_input::{Composition, Wanted, content_type, surrounding};
use crate::wayland_run::{Role, State, Unused};
use crate::window::WindowApp;

pub(crate) struct TextInput {
    pub(crate) seat: wl_seat::WlSeat,
    object: ZwpTextInputV3,
    focus: Option<wl_surface::WlSurface>,
    composition: Composition,
    sent: Option<Wanted>,
    from_method: bool,
    commits: u32,
    stale: bool,
}

impl TextInput {
    pub(crate) fn new<R: Role>(
        manager: &ZwpTextInputManagerV3,
        seat: wl_seat::WlSeat,
        qh: &QueueHandle<State<R>>,
    ) -> TextInput {
        TextInput {
            object: manager.get_text_input(&seat, qh, Unused),
            seat,
            focus: None,
            composition: Composition::default(),
            sent: None,
            from_method: false,
            commits: 0,
            stale: false,
        }
    }

    fn sync(&mut self, want: Option<Wanted>, show: bool) {
        let enabled = self.sent.is_some();
        match &want {
            None if !enabled => return,
            None => self.object.disable(),
            Some(_) if !show && self.sent == want => return,
            Some(_) if !show && enabled && self.stale => return,
            Some(Wanted { hint, field, caret }) => {
                if show || !enabled {
                    self.object.enable();
                }
                let (kind, purpose) = content_type(*hint);
                self.object.set_content_type(kind, purpose);
                if let Some((x, y, w, h)) = *caret {
                    self.object.set_cursor_rectangle(x, y, w, h);
                }
                if let Some(field) = field.as_ref().filter(|_| *hint != KeyboardHint::Password) {
                    let (text, cursor, anchor) = surrounding(field);
                    self.object.set_surrounding_text(text, cursor, anchor);
                    self.object.set_text_change_cause(if self.from_method {
                        ChangeCause::InputMethod
                    } else {
                        ChangeCause::Other
                    });
                }
            }
        }
        if enabled != want.is_some() {
            log::info!(
                "text input {}",
                if enabled { "disabled" } else { "enabled" }
            );
        }
        self.object.commit();
        self.commits = self.commits.wrapping_add(1);
        self.from_method = false;
        self.sent = want;
    }
}

impl Drop for TextInput {
    fn drop(&mut self) {
        self.object.destroy();
    }
}

impl<R: Role> State<R> {
    pub(crate) fn sync_text_input(&mut self) {
        for t in 0..self.text_inputs.len() {
            let window = self.text_inputs[t]
                .focus
                .as_ref()
                .and_then(|s| self.index(s));
            let (want, show) = window.map_or((None, false), |i| self.wins[i].wanted_text());
            self.text_inputs[t].sync(want, show);
        }
        for w in &mut self.wins {
            w.show_keyboard = false;
        }
    }

    fn text_focus(&mut self, object: &ZwpTextInputV3, focus: Option<wl_surface::WlSurface>) {
        let Some(t) = self.text_inputs.iter().position(|t| &t.object == object) else {
            return;
        };
        let input = &mut self.text_inputs[t];
        let left = input.focus.take();
        input.focus = focus;
        let cleared = input.composition.clear();
        input.sync(None, false);
        if let Some(i) = left.and_then(|s| self.index(&s))
            && let Some(event) = cleared
        {
            self.input(i, event);
        }
    }

    fn text_done(&mut self, object: &ZwpTextInputV3, serial: u32) {
        let Some(t) = self.text_inputs.iter().position(|t| &t.object == object) else {
            return;
        };
        let window = self.text_inputs[t]
            .focus
            .as_ref()
            .and_then(|s| self.index(s));
        let field = window.and_then(|i| self.wins[i].wanted_text().0?.field);
        let input = &mut self.text_inputs[t];
        input.stale = serial != input.commits;
        let events = input.composition.done(field.as_ref());
        input.from_method |= !events.is_empty();
        if let Some(i) = window {
            for event in events {
                self.input(i, event);
            }
        }
    }

    pub(crate) fn keyboard_asked(&mut self, i: usize, requests: Vec<KeyboardRequest>) {
        for request in requests {
            log::info!("keyboard request {request:?}");
            if self.text_inputs.is_empty() {
                log::warn!("no on screen keyboard: the compositor offers no text input");
            }
            let w = &mut self.wins[i];
            match request {
                KeyboardRequest::Show(hint) => {
                    w.keyboard = Some(hint);
                    w.show_keyboard = true;
                }
                KeyboardRequest::Hide => w.keyboard = None,
            }
        }
    }

    pub(crate) fn clipboard(&mut self, i: usize) {
        let w = &mut self.wins[i];
        let Some(app) = &mut w.app else { return };
        let (copied, paste) = (app.copied(), app.paste_requested());
        let Some(clipboard) = &self.clipboard else {
            if copied.is_some() || paste {
                log::warn!("{} surfaces have no clipboard", R::NAME);
            }
            return;
        };
        if let Some(text) = copied {
            log::info!("copied {} bytes", text.len());
            clipboard.store(text);
        }
        if paste {
            match clipboard.load() {
                Ok(text) => {
                    log::info!("pasting {} bytes", text.len());
                    app.paste(&text);
                    w.pacer.dirty = true;
                }
                Err(e) => log::warn!("nothing to paste: {e}"),
            }
        }
    }

    fn point(&self, i: usize, position: (f64, f64)) -> Point {
        let scale = self.wins[i].scale.factor();
        Point {
            x: (position.0 * scale) as f32,
            y: (position.1 * scale) as f32,
        }
    }

    fn touched(&mut self, event: Option<(wl_surface::WlSurface, glass_bench_core::input::Event)>) {
        if let Some((surface, event)) = event
            && let Some(i) = self.index(&surface)
        {
            self.input(i, event);
        }
    }
}

fn touch_id(touch: &wl_touch::WlTouch, id: i32) -> u64 {
    u64::from(touch.id().protocol_id()) << 32 | u64::from(id.cast_unsigned())
}

impl<R: Role> TouchHandler for State<R> {
    fn down(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        touch: &wl_touch::WlTouch,
        _: u32,
        _: u32,
        surface: wl_surface::WlSurface,
        id: i32,
        position: (f64, f64),
    ) {
        let Some(i) = self.index(&surface) else {
            return;
        };
        let at = self.point(i, position);
        let event = self.touches.down(touch_id(touch, id), surface, at);
        self.input(i, event);
    }

    fn up(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        touch: &wl_touch::WlTouch,
        _: u32,
        _: u32,
        id: i32,
    ) {
        let event = self.touches.up(touch_id(touch, id));
        self.touched(event);
    }

    fn motion(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        touch: &wl_touch::WlTouch,
        _: u32,
        id: i32,
        position: (f64, f64),
    ) {
        let id = touch_id(touch, id);
        let Some(i) = self.touches.surface(id).and_then(|s| self.index(&s)) else {
            return;
        };
        let at = self.point(i, position);
        let event = self.touches.moved(id, at);
        self.touched(event);
    }

    fn shape(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
        _: f64,
    ) {
    }

    fn orientation(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_touch::WlTouch,
        _: i32,
        _: f64,
    ) {
    }

    fn cancel(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_touch::WlTouch) {
        for event in self.touches.cancel() {
            self.touched(Some(event));
        }
    }
}

impl<R: Role> Dispatch2<ZwpTextInputManagerV3, State<R>> for Unused {
    fn event(
        &self,
        _: &mut State<R>,
        _: &ZwpTextInputManagerV3,
        _: zwp_text_input_manager_v3::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
    }
}

impl<R: Role> Dispatch2<ZwpTextInputV3, State<R>> for Unused {
    fn event(
        &self,
        state: &mut State<R>,
        object: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &Connection,
        _: &QueueHandle<State<R>>,
    ) {
        use zwp_text_input_v3::Event as Zwp;
        let composition = state
            .text_inputs
            .iter_mut()
            .find(|t| &t.object == object)
            .map(|t| &mut t.composition);
        match event {
            Zwp::Enter { surface } => state.text_focus(object, Some(surface)),
            Zwp::Leave { .. } => state.text_focus(object, None),
            Zwp::Done { serial } => state.text_done(object, serial),
            Zwp::PreeditString {
                text,
                cursor_begin,
                cursor_end,
            } => {
                if let Some(c) = composition {
                    c.preedit(text, cursor_begin, cursor_end);
                }
            }
            Zwp::CommitString { text } => {
                if let Some(c) = composition {
                    c.commit(text);
                }
            }
            Zwp::DeleteSurroundingText {
                before_length,
                after_length,
            } => {
                if let Some(c) = composition {
                    c.delete(before_length, after_length);
                }
            }
            _ => {}
        }
    }
}
