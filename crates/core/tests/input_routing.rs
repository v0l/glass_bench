use glass_bench_core::input::{
    Button, Command, Context, Device, Event, Ime, Input, KeyName, Mods, Point,
};
use glass_bench_core::text_field::TextField;

#[derive(Default)]
struct FakeClipboard {
    held: Option<String>,
    reads: usize,
}

impl FakeClipboard {
    fn set(&mut self, text: String) {
        self.held = Some(text);
    }

    fn get(&mut self) -> Option<String> {
        self.reads += 1;
        self.held.clone()
    }
}

struct Rig {
    input: Input,
    field: TextField,
    clipboard: FakeClipboard,
    focused: bool,
    submitted: usize,
}

impl Rig {
    fn new(field: TextField) -> Rig {
        Rig {
            input: Input::new(false),
            field,
            clipboard: FakeClipboard::default(),
            focused: true,
            submitted: 0,
        }
    }

    fn send(&mut self, ev: Event) -> Vec<Command> {
        let ctx = Context {
            text_field: self.focused,
            ..Context::default()
        };
        let cmds = self.input.handle(ev, ctx);
        for c in &cmds {
            match c {
                Command::Edit(e) => self.field.apply(e.clone()),
                Command::Copy => {
                    if let Some(t) = self.field.copy_text() {
                        self.clipboard.set(t);
                    }
                }
                Command::Cut => {
                    if let Some(t) = self.field.cut_text() {
                        self.clipboard.set(t);
                    }
                }
                Command::Paste => {
                    if let Some(t) = self.clipboard.get() {
                        self.field
                            .apply(glass_bench_core::text_field::Edit::Paste(t));
                    }
                }
                Command::Submit => self.submitted += 1,
                _ => {}
            }
        }
        cmds
    }

    fn key(&mut self, key: KeyName, mods: Mods) -> Vec<Command> {
        self.send(Event::Key {
            key,
            down: true,
            mods,
            repeat: false,
        })
    }

    fn ctrl(&mut self, c: char) -> Vec<Command> {
        self.key(
            KeyName::Char(c),
            Mods {
                ctrl: true,
                ..Mods::default()
            },
        )
    }
}

fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[test]
fn kiosk_reports_the_constructor_flag() {
    assert!(Input::new(true).kiosk());
    assert!(!Input::new(false).kiosk());
}

#[test]
fn idle_secs_resets_on_pointer_activity_and_grows_with_ticks() {
    let mut input = Input::new(false);
    input.tick(2.0);
    assert!((input.idle_secs() - 2.0).abs() < 1e-4);
    input.handle(
        Event::PointerMoved(at(5.0, 5.0)),
        Context {
            text_field: false,
            ..Context::default()
        },
    );
    assert_eq!(input.idle_secs(), 0.0);
    input.tick(0.5);
    assert!((input.idle_secs() - 0.5).abs() < 1e-4);
}

#[test]
fn moving_the_pointer_enters_pointer_mode_and_a_key_returns_to_focus_mode() {
    let mut rig = Rig::new(TextField::new(32));
    rig.focused = false;
    assert_eq!(rig.input.device(), Device::Remote);
    assert!(!rig.input.pointer_visible());
    rig.send(Event::PointerMoved(at(10.0, 10.0)));
    assert_eq!(rig.input.device(), Device::Pointer);
    assert!(rig.input.pointer_visible());
    rig.key(KeyName::Right, Mods::default());
    assert_eq!(rig.input.device(), Device::Keyboard);
    assert!(!rig.input.pointer_visible());
    rig.send(Event::PointerMoved(at(40.0, 10.0)));
    assert_eq!(rig.input.device(), Device::Pointer);
}

#[test]
fn a_click_in_pointer_mode_and_enter_in_focus_mode_both_select() {
    let mut rig = Rig::new(TextField::new(32));
    rig.focused = false;
    rig.send(Event::PointerMoved(at(5.0, 5.0)));
    rig.send(Event::PointerButton {
        button: Button::Left,
        down: true,
    });
    let up = rig.send(Event::PointerButton {
        button: Button::Left,
        down: false,
    });
    assert!(
        up.iter()
            .any(|c| matches!(c, Command::Click { clicks: 1, .. }))
    );
    let enter = rig.key(KeyName::Enter, Mods::default());
    assert!(!enter.is_empty());
}

#[test]
fn ime_composition_stays_uncommitted_until_the_commit_arrives() {
    let mut rig = Rig::new(TextField::new(32));
    rig.send(Event::Ime(Ime::Preedit {
        text: "ni".into(),
        cursor: Some((0, 2)),
    }));
    assert!(rig.field.composing());
    assert_eq!(rig.field.text(), "");
    rig.send(Event::Ime(Ime::Preedit {
        text: "nihon".into(),
        cursor: Some((0, 5)),
    }));
    assert!(rig.field.composing());
    assert_eq!(rig.field.text(), "");
    rig.send(Event::Ime(Ime::Commit("日本".into())));
    assert!(!rig.field.composing());
    assert_eq!(rig.field.text(), "日本");
}

#[test]
fn ime_events_outside_a_text_field_do_nothing() {
    let mut rig = Rig::new(TextField::new(32));
    rig.focused = false;
    let cmds = rig.send(Event::Ime(Ime::Commit("日本".into())));
    assert!(cmds.is_empty());
    assert_eq!(rig.field.text(), "");
}

#[test]
fn typing_text_through_key_events_reaches_the_field_and_enter_submits() {
    let mut rig = Rig::new(TextField::new(32));
    for c in "abc".chars() {
        rig.send(Event::Text(c.to_string()));
    }
    assert_eq!(rig.field.text(), "abc");
    rig.key(KeyName::Enter, Mods::default());
    assert_eq!(rig.submitted, 1);
}

#[test]
fn copy_cut_and_paste_go_through_the_clipboard_hook() {
    let mut rig = Rig::new(TextField::new(32).with_text("hello world"));
    rig.ctrl('a');
    rig.ctrl('c');
    assert_eq!(rig.clipboard.held.as_deref(), Some("hello world"));
    assert_eq!(rig.field.text(), "hello world");
    rig.ctrl('x');
    assert_eq!(rig.field.text(), "");
    rig.ctrl('v');
    assert_eq!(rig.field.text(), "hello world");
    assert_eq!(rig.clipboard.reads, 1);
}

#[test]
fn a_secret_field_never_reaches_the_clipboard() {
    let mut rig = Rig::new(TextField::new(32).secret().with_text("hunter2"));
    rig.ctrl('a');
    rig.ctrl('c');
    rig.ctrl('x');
    assert_eq!(rig.clipboard.held, None);
    assert_eq!(rig.field.text(), "hunter2");
}

#[test]
fn pasted_line_breaks_are_dropped_by_the_field() {
    let mut rig = Rig::new(TextField::new(32));
    rig.clipboard.set("one\ntwo".into());
    rig.ctrl('v');
    assert!(!rig.field.text().contains('\n'));
    assert!(rig.field.text().starts_with("one"));
}

#[test]
fn clipboard_shortcuts_outside_a_field_do_not_edit_or_copy() {
    let mut rig = Rig::new(TextField::new(32).with_text("keep"));
    rig.focused = false;
    rig.clipboard.set("other".into());
    rig.ctrl('v');
    rig.ctrl('x');
    assert_eq!(rig.field.text(), "keep");
    assert_eq!(rig.clipboard.reads, 0);
}
