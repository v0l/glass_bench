# Widget layer design

Status: design for review. No widget code is written yet.

## Problem

The parts in `core` and `ui` are free functions. Each screen does its own layout arithmetic, hit testing and event routing. The widget layer gives one way to lay out, one way to take input and one way to take style, and it wraps the existing parts instead of replacing them.

## Existing parts the layer wraps

| part | role behind the widget layer |
|---|---|
| `core::router` (`Hits`, `Layers`, `click`, `hover`, `back`, `command`) | hit registry and routing to the top layer. The input context fills a `Hits` from placed widgets. |
| `core::gestures` | pointer classifier, fed by the input context, output turned into per widget pointer state |
| `core::focus` | directional focus grid with column memory, built each frame from placed focusable rects |
| `core::keymap` | trigger to action table, default Back |
| `core::nav` (`NavStack::back`) | the only Back path |
| `core::scroll` (`Scroller`) | state behind the scroll area and virtual lists |
| `core::text_field`, `text_focus`, `text_touch`, `keyboard` | state behind the text field widget |
| `core::motion` (springs, tweens, reduced motion, `TimedGlide`) | per widget animation state |
| `core::scale` | dp to pixel |
| `ui::theme` | style slots |
| `ui::card`, `list`, `segmented`, `slider`, `settings_list`, `toast`, `dialog`, `scroll_view`, `input` | painters and geometry the widgets call. The free functions stay and keep working. |

Everything is additive. The new code lives in a new crate `glass_bench_widgets` (depends on core and ui, no toolkit), re-exported from the facade as `glass_bench::widgets`.

## Requirements that shape every option

* Layout is a pure function of constraints and content, tested with no GPU by asserting rects.
* TV focus needs the placed rects of every focusable widget before the key is processed.
* Hover never scrolls and never moves focus under a stationary cursor. A tap activates with no hover first. Back goes through `NavStack::back`. A focused text field owns the keys. Disabled widgets are skipped. Focus order follows layout and can be overridden.
* Reduced motion and frame rate independence, deterministic under a fake clock.

## Alternative A: immediate mode

Code runs every frame and draws as it goes. Widgets return a `Response` straight away.

```rust
fn settings(ui: &mut Ui, s: &mut Settings) {
    ui.column(|ui| {
        ui.heading("Settings");
        ui.list(|ui| {
            ui.row_item("Autoplay", |ui| { ui.toggle(&mut s.autoplay); });
            ui.row_item("Quality", |ui| { ui.segmented(&mut s.quality, &["Low", "High"]); });
            ui.row_item("Volume", |ui| { ui.slider(&mut s.volume, 0.0..=1.0); });
        });
        ui.grid(4, |ui| {
            for c in &s.cards {
                if ui.card(c.title).clicked() { s.open = Some(c.id); }
            }
        });
        if s.confirm && ui.dialog("Reset?").confirmed() { s.reset(); }
    });
}
```

* Focus and hit tests use the previous frame's rects, so a key is resolved against last frame's layout. A widget that appears this frame cannot take focus until the next.
* Single pass layout: a container cannot size from content before placing children. egui works around this with relayout passes, which cost double work and complicate determinism.
* Virtual lists are natural, but the extent of unseen rows is guessed from the previous frame.
* Text focus, IME, Back and animation are state keyed by Id: fine.
* Tests are deterministic only if the harness runs two frames per step.

## Alternative B: retained tree

The app owns a persistent widget tree and mutates it by messages.

```rust
struct SettingsScreen { tree: Node }
impl SettingsScreen {
    fn new() -> Self {
        let tree = column([
            heading("Settings"),
            list([
                row("Autoplay", toggle("autoplay")),
                row("Quality", segmented("quality", ["Low", "High"])),
                row("Volume", slider("volume", 0.0..=1.0)),
            ]),
            grid(4, cards.iter().map(|c| card(c.id, c.title))),
            dialog("reset", "Reset?"),
        ]);
        Self { tree }
    }
    fn on_event(&mut self, ev: Event) -> Vec<Msg> { self.tree.route(ev) }
    fn set(&mut self, id: &str, v: Value) { self.tree.find_mut(id).set(v); }
}
```

* Measure then place is exact and placed rects exist before any key, so TV navigation is right.
* State lives in nodes, so the app keeps model and tree in sync by hand: two sources of truth, the bug class we want to remove. Data driven grids need diffing.
* Custom widgets implement node traits with lifecycle methods: highest cost.
* Virtualised lists need a node that builds children on demand, which fights "tree is data".
* Tests are very deterministic.

## Alternative C: hybrid, a value tree built each frame

The app function runs every frame and returns a cheap value tree (nodes with Ids, style and content). The framework runs measure, place, input routing and paint over it, and keeps per Id state (focus, scroll, text cursor, springs) in the context. Responses are returned by Id.

```rust
fn settings(s: &Settings) -> Node {
    col().gap(Space::Md).children([
        heading("Settings"),
        list("rows").children([
            row("Autoplay", toggle("autoplay", s.autoplay)),
            row("Quality", segmented("quality", s.quality, ["Low", "High"])),
            row("Volume", slider("volume", s.volume, 0.0..=1.0)),
        ]),
        grid("cards").cols(4).children(s.cards.iter().map(|c| card(c.id, c.title))),
        s.confirm.then(|| dialog("reset", "Reset?")),
    ])
}
let frame = ui.frame(input, |_| settings(&model));
if frame.changed("volume") { model.volume = frame.value("volume"); }
if frame.clicked("reset") { model.reset(); }
```

Frame order: input is collected; the app builds the tree from the model; measure; place; focus grid built from placed rects; input routed, giving this frame's Responses; paint. If a Response changes the model, the app rebuilds once (bounded at two passes) so no frame draws stale state.

* Model is the single source of truth, the tree is derived, no diffing.
* Exact two pass layout, real text measurement, and placed rects before the key is resolved: correct TV focus on the frame the key arrives.
* Loses the closure style of A: `if button.clicked()` becomes an Id query.
* Virtual lists: a node with a row count, a row extent and a builder, called for the visible window only. Extent comes from the count, not the previous frame.
* Custom widget: one trait with `measure`, `input`, `paint`, no lifecycle.
* Deterministic: no hidden previous frame dependency.

## Comparison

| concern | A immediate | B retained | C hybrid |
|---|---|---|---|
| TV focus (rects before key) | one frame stale | exact | exact |
| content sized containers | needs relayout | exact | exact |
| single source of truth | yes | no | yes |
| virtual lists of thousands | good | special node | node with count and builder |
| custom widget cost | lowest | highest | low |
| determinism | needs two frame rule | best | best |
| fit with `Hits`, `Layers`, focus grid | awkward | good | best |

## Choice: C

The existing parts already want placed rects up front (`Hits::item`, the focus grid, `Layers`), and a placed tree feeds them directly. Two pass layout and by Id state remove the one frame lag of A and the double source of truth of B. Tests assert rects and Responses on a pure function with no GPU.

## Design of C

### Crate modules

| module | content |
|---|---|
| `id` | `Id`: hash of parent path and key, stable across frames |
| `node` | `Node`, builders, `Widget` trait for custom widgets |
| `layout` | `Constraints`, `Size`, row, column, stack, grid, wrap, padding, align, spacer, flex, expand, min and max, scroll, safe area. Pure, takes a `TextMeasure` |
| `input` | `InputContext`, one per frame |
| `response` | `Response` |
| `style` | style slots and `with_style` scope |
| `ui` | `Ui`: state by Id, runs the frame |
| `widgets` | button, icon button, toggle, slider, segmented, tabs, text field, list row, card, progress, image, menu, dialog, toast, scroll area, label |
| `harness` | headless driver with a fake clock |

### Layout

Units are dp through `core::scale`; spacing and radii are theme tokens (`Space::Sm`, `Space::Md`), never raw numbers in a screen. Pass one, `measure(node, Constraints) -> Size`, runs bottom up. Pass two, `place(node, Rect)`, runs top down. `flex(n)` shares leftover main axis space, `expand` fills, `min` and `max` clamp, `wrap` breaks rows by available width, `grid` uses fixed columns or an auto column count from a minimum cell, `safe_area` insets by the platform rect, `scroll` wraps a `Scroller` and measures its child with an unbounded main axis. Text measures through the existing `ui::input::TextMeasure` trait, so the real text engine is used in the app and a fixed width fake in tests.

### Input

`InputContext` is built once per frame from `input::Event`s, pointer events, keys, remote keys, gamepad, text, IME and clipboard. Widgets never read events. Routing resolves:

* pointer and gestures through `Gestures` into per Id `pressed`, `hovered`, `clicked`, `long_pressed`, `dragged`
* directional keys through the focus grid built from placed focusable nodes in layout order, with an optional `focus_order` override, disabled nodes excluded
* Back only through `NavStack::back`; dialogs and open menus are `Layers`, so Back closes the top layer first
* text keys go first to the focused text field through `TextFocus`
* hover updates the hovered Id only when the pointer moved; it never changes focus or scroll with a still pointer, even if layout moves under it
* a tap activates directly with no hover step first

### Response

```rust
pub struct Response {
    pub id: Id, pub rect: Rect,
    pub hovered: bool, pub pressed: bool, pub clicked: bool,
    pub long_pressed: bool, pub focused: bool, pub activated: bool,
    pub dragged: bool, pub changed: bool,
}
```

`activated` is Enter or remote OK. `clicked` is a tap or click. Value widgets expose the value through `frame.value(id)`.

### Style

Slots: `background`, `border`, `focus_ring`, `text` (per role), `radius`, `spacing`, `motion`, read from the `Theme` by name. `with_style(slots, subtree)` overrides a subtree and a node can carry a style hook that edits the resolved slots. Cinema stays the default, a second theme in the gallery proves the seam.

### Motion

Per Id state (spring for scale and glow, `TimedGlide` for fades) lives in the `Ui`, stepped with the frame `dt`, snapped under reduced motion. Tests use a fake clock, so values are exact.

### Custom widget example

```rust
struct Rating { id: Id, value: u8 }
impl Widget for Rating {
    fn measure(&self, cx: &MeasureCx, c: Constraints) -> Size { cx.row_of(5, cx.dp(24.0)).fit(c) }
    fn input(&mut self, cx: &mut InputCx, r: Rect) -> Response { cx.focusable_press(self.id, r) }
    fn paint(&self, cx: &mut PaintCx, r: Rect, resp: &Response) { cx.slot_fill(r, Slot::Background, resp) }
}
```

### Test harness

`Harness::new(theme, size)` with `step(dt)`, `key(Key)`, `tap(x, y)`, `wheel(dy)`, `type_text(s)`, `back()`, then `response(id)`, `rect(id)`, `focus_order()`, `text(id)`. Gallery scenes and stills call the same `Ui::frame`, so a test asserts what the still draws.

### Compatibility

New crate, re-exported from the facade. Old free functions remain untouched unless a widget can replace one as a thin wrapper with no behaviour change.

## Build plan

1. Core: `Id`, `Response`, `Constraints`, layout containers with rect tests, `InputContext` wired to router, gestures, focus and nav, style slots, harness. Red tests first.
2. Port button, toggle, slider, segmented, text field, list row, card, scroll area, dialog, toast, then rebuild `settings_list` from widgets, each with a harness test and gallery scene.
3. `examples/minimal` of 60 lines, the gallery in the widget layer, a five step how to add a widget and an old function to widget table in this file.
