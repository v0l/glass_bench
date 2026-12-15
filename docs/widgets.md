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

## Effects are applied, never baked into a widget

A widget paints its content and asks for a semantic surface. It never calls `blurred_backdrop`, `glow`, `shadow`, `ring`, a gradient or a tint. Only the painter's surface pass emits those commands.

### Surface slots

`Surface::Panel`, `Raised`, `InputField`, `Row`, `Pill`, `FocusRing`, `Overlay`, `Scrim`, `Track`, `Thumb`. A widget passes the slot, the rect, the corner radius token and its state weights (rest, hover, focus, pressed, disabled, each 0 to 1).

```rust
painter.surface(rect, Radius::Panel, Surface::Panel, &state);
```

### Effect stack

A theme maps `(Surface, state)` to an ordered `EffectStack`. Plain data, serde derived, dp units and theme colour names, so a theme file restyles an app with no recompile.

```rust
pub enum Effect {
    Fill { color: ColorRef, alpha: f32 },
    Gradient { from: ColorRef, to: ColorRef, angle: f32 },
    Border { color: ColorRef, width_dp: f32 },
    BackdropBlur { radius_dp: f32, tint: ColorRef, tint_alpha: f32 },
    Shadow { color: ColorRef, blur_dp: f32, dx_dp: f32, dy_dp: f32, alpha: f32 },
    Glow { color: ColorRef, blur_dp: f32, inflate_dp: f32, alpha: f32 },
    InnerHighlight { color: ColorRef, alpha: f32 },
    Noise { amount: f32 },
}
pub struct EffectStack(pub Vec<Effect>);
pub struct SurfaceStyle { pub rest: EffectStack, pub hover: Option<EffectStack>, pub focus: Option<EffectStack>, pub pressed: Option<EffectStack>, pub disabled: Option<EffectStack> }
```

A missing state stack inherits rest. Between two stacks of the same shape the surface pass interpolates every numeric field with the widget's spring (snapped under reduced motion). Stacks of different shape cross fade per effect, so a theme can add a glow only on focus.

```toml
[surface.panel.rest]
effects = [
  { backdrop_blur = { radius_dp = 24, tint = "ink", tint_alpha = 0.35 } },
  { fill = { color = "paper", alpha = 0.06 } },
  { border = { color = "paper", width_dp = 1, alpha = 0.12 } },
]
[surface.pill.focus]
effects = [ { glow = { color = "accent", blur_dp = 24, alpha = 0.5 } }, { fill = { color = "paper", alpha = 0.9 } } ]
```

`Theme::from_toml(&str)` and `Theme::from_json`. A test loads two files and renders both.

### Overrides

* per theme: `Theme::cinema()` (today's look as its stacks), `Theme::flat()` (no blur, solid fills, thin borders), and one more theme with a different glow
* per subtree: `ui.with_effects(Surface::Panel, stack, |ui| ...)` and `ui.scope(|ui| ...)` for several at once
* per instance: `button(..).effects(stack)` or `.surface(Surface::Raised)`

Resolution order, last wins: theme, subtree scope, instance, quality ladder.

### Painter effect pass API

```rust
impl Painter {
    pub fn surface(&mut self, rect: Rect, radius: f32, stack: &EffectStack, weights: &StateWeights);
}
```

It expands the stack into the existing primitives (`blurred_backdrop`, `fill`, `ring`, `glow`, `shadow`) in order, converting dp to pixels with the scale. The expansion is a pure function `expand(stack, rect, scale, quality) -> Vec<Cmd>`, so tests compare command lists without a GPU.

### Quality ladder

Each effect has a cost class and a defined fallback, applied in `expand` from `Quality` and never visible to the widget:

| effect | Low | Medium | High |
|---|---|---|---|
| `BackdropBlur` | tinted fill (tint colour at tint alpha plus the backdrop stand in colour) | blur at half radius | full |
| `Shadow` | dropped | single pass | full |
| `Glow` | dropped | half blur | full |
| `Gradient` | first colour fill | full | full |
| `Noise` | dropped | dropped | full |
| `Fill`, `Border`, `InnerHighlight` | kept | kept | kept |

Content is never dropped. The ladder can also be set per surface (`Surface::Overlay` keeps blur longer than `Row`).

### Cost stats

`expand` counts effect passes by kind. The gallery shows the count and the measured frame time per theme, so an app sees what a theme costs.

### Migration table: where today's parts hardcode effects

| file and call | hardcodes | becomes |
|---|---|---|
| `components::glass` | blurred backdrop, ink fill, paper tint, ring, high contrast branch | `Surface::Panel` stack in each theme. High contrast is a theme variant stack. `glass` stays as a wrapper that calls `surface` |
| `components::pill_focus` | pointer ring and fill, glow, fill ramp | `Surface::Pill` with rest and focus stacks. Pointer mode is a `pointer` state variant of the stack |
| `components` tabs, line 156 | glow with `tab_glow_blur` | `Surface::Pill` focus stack on the tab |
| `components` button, lines 226 to 238 | accent glow and a 40 px black shadow on focus | `Surface::Raised` focus stack (glow plus shadow) |
| `components` message pill, line 526 | `glass` with 0.35 dark | `Surface::Overlay` |
| `components::blur_ramp` | banded `blurred_backdrop` | a `Surface::Scrim` stack with a gradient blur effect, or kept as a wrapper |
| `card.rs` lines 73 to 103 | focus and rest shadows, accent glow | `Surface::Raised` with rest and focus stacks. `CardTokens` shadow and glow numbers move into the cinema stack |
| `dialog.rs` lines 47 and 136 | `glass` for the panel, `pill_focus` for buttons | `Surface::Panel` and `Surface::Pill` |
| `toast.rs` line 396 | `glass` | `Surface::Overlay` |
| `back_pill.rs` line 51 | `pill_focus` with half glow | `Surface::Pill` |
| `settings_list.rs` line 468 | `pill_focus` with zebra rest | `Surface::Row` |
| `list.rs` line 434 | `pill_focus` with row radius and zebra | `Surface::Row` |
| `segmented.rs` line 518 | `pill_focus`, glow zeroed while scrolling | `Surface::Pill`, with scrolling as a state weight that drops the focus glow |
| `slider.rs` lines 517 to 530, 606 | thumb glow, thumb shadow, focus pill | `Surface::Thumb`, `Surface::Track`, `Surface::Pill` |
| `input.rs` line 285 | `pill_focus` | `Surface::InputField` |
| `keyboard.rs` line 105 | `pill_focus` | `Surface::Pill` (key variant) |
| `chart.rs` lines 430 and 465 | accent glow on a point and a bar | `Surface::Thumb` focus stack |
| `theme.rs` `GlassTokens`, `FocusTokens`, `CardTokens`, `SliderTokens` glow, shadow, blur fields | numbers read by each part | they stay for compatibility and are the source the cinema stacks are built from, so existing looks do not move |

The old free functions keep their signatures. Each one is reimplemented as a call to `painter.surface` with the cinema stack, and a test checks the draw command list is identical to today's for cinema before any widget uses it. Until that parity test is green the old body stays.

### Settings sketch, slots only

The node tree in alternative C already has no effect call. A node names its surface, or takes the widget default.

```rust
col().gap(Space::Md).children([
    heading("Settings"),
    list("rows").surface(Surface::Panel).children([
        row("Autoplay", toggle("autoplay", s.autoplay)),
        row("Volume", slider("volume", s.volume, 0.0..=1.0)),
    ]),
    grid("cards").cols(4).children(cards.map(|c| card(c.id, c.title))),
    dialog("reset", "Reset?"),
])
```

The rows get `Surface::Row`, cards `Surface::Raised`, the dialog `Surface::Panel` over `Surface::Scrim`, focus `Surface::FocusRing` or `Pill`. Switching `Theme::cinema()` to `Theme::flat()` changes the look and nothing in this function. One tweaked card is `card(..).effects(stack)`. A subtree without blur is `ui.with_effects(Surface::Panel, flat_panel, ..)`.

### Tests this adds

* the same screen under cinema and flat: different effect stacks, identical layout rects, identical Responses
* a recorded draw list for every widget: blur, shadow, glow and gradient commands appear only through `surface`
* quality Low removes the blur command, keeps the tint fill and all content commands
* a state change from rest to focus interpolates over steps under a fake clock, and snaps under reduced motion
* two theme files load through `Theme::from_toml` and render different stacks
* cinema parity: `expand` of the cinema stacks equals the command list of today's `glass` and `pill_focus`
* stills of one screen in cinema, flat and the glow theme at 1280x720 and 390x844

## What was built (design C, reduced)

The crate is `glass_bench_widgets` (re-exported as `glass_bench::widgets`). It depends on core, render and ui only: `cargo tree` shows zero new crates.

| piece | what it does |
|---|---|
| `Id` | u32 FNV hash of a path and a key, const, 32 bit friendly |
| `Tree` | one node arena, a Vec cleared each frame, text in one String, builder methods in dp tokens |
| `Layout` | measure then place, O(nodes), row, column, stack, grid, wrap, padding, align, spacer, flex, min and max, scroll, safe area |
| `Ui::frame` | build, measure, place, route input over the placed rects, rebuild once if a Response changed, animate |
| routing | `core::input::Input` classifies events, focus moves with `core::focus::FocusGrid` over placed rects, Back with `NavStack::back` and `TextFocus`, scroll with `Scroller`, text with `TextField` |
| effects | `Stack` of up to 6 `Fx` (fixed array, no heap), `SurfaceStyle` per state, `expand_stack` into a reused Vec, quality fallbacks |
| looks | `Look::cinema()`, `Look::flat()`, `Look::neon()`, `Look::from_text` |
| harness | `Harness` with scripted keys, taps, wheel, text, IME, Back and a fake clock |

Existing public items wrapped: `core::input::Input`, `core::focus::FocusGrid`, `core::nav::NavStack`, `core::text_focus::TextFocus`, `core::text_field::TextField`, `core::scroll::Scroller`, `core::motion::Spring`, `core::scale::Scale`, `ui::Theme`, `render::Painter`, `render::Quality`. Nothing existing changed except one added method `Painter::dump`.

### Rules that hold by construction, with their tests

| rule | test |
|---|---|
| focus order follows layout, order override for Tab | `focus_order_follows_layout_and_order_override_wins_for_tab` |
| disabled widgets are skipped | `disabled_widgets_are_skipped_by_focus` |
| a tap activates with no hover first | `tap_activates_with_no_hover_first` |
| hover never moves focus, even if layout moves under a still cursor | `hover_never_moves_focus_and_never_scrolls`, `stationary_cursor_does_not_steal_focus_when_layout_moves_under_it` |
| Back goes through `NavStack::back`, a dialog and the keyboard close first | `back_goes_through_nav_stack_back`, `dialog_traps_focus_and_back_cancels_it_before_the_stack_pops`, `text_back_closes_keyboard_before_leaving` |
| a focused text field owns the keys | `focused_text_field_owns_the_keys` |
| two siblings with one key are caught, state never leaks | `duplicate_keys_*`, `looped_cards_without_item_keys_*` |
| a Response that changes the model never draws a stale frame, at most two builds | `response_that_changes_the_model_never_draws_a_stale_frame`, `rebuild_is_bounded_to_two_builds_*` |
| only visible rows are built, 100000 rows, off screen focus works | `virtual_list_builds_only_the_window_with_100000_rows`, `off_screen_row_can_be_focused_and_scrolled_into_view` |
| steady state frames allocate nothing | `steady_state_frames_allocate_nothing` |
| cinema stacks equal today's `glass` and `pill_focus` command lists | `cinema_panel_matches_old_glass_call`, `pill_rest_and_focus_match_old_pill_focus` |
| quality Low drops blur and keeps a tinted fill and all content | `quality_low_drops_blur_and_keeps_tinted_fill`, `effects_only_come_from_surface_requests_and_quality_low_drops_blur_keeps_content` |
| two looks, identical layout and Responses, different effects | `same_screen_under_two_looks_has_identical_layout_and_different_effects`, `responses_are_identical_under_two_looks` |
| overrides per instance and per subtree | `a_per_instance_override_changes_one_widget_without_touching_the_rest`, `scope_override_applies_to_a_subtree` |
| stack interpolation, frame rate independence, reduced motion | `focus_stack_interpolates_over_frames_under_the_fake_clock`, `animation_is_frame_rate_independent`, `reduced_motion_snaps_to_the_target_in_one_frame` |
| a theme text file loads and changes the look | `theme_text_loads_two_looks_that_differ` |

Duplicate ids: the tree names both node indices in a `Collision` and panics in debug builds. A virtual list keys rows by `list.index(row)` so rows never collide.

The second build runs only when routing produced an event (a click, a change, a Back). It reads the new Responses so the drawn frame matches the model. It never runs a third time.

## What we do not build

A widget zoo (menus, tabs, trees, colour pickers, plots, drag and drop, docking, windows), a text layout engine (the layer asks the existing text path to measure), a second animation system (springs from `core::motion`), a closure based immediate mode API, per widget lifecycle, reflection. A widget no app needs today does not exist.

Cut from the first draft: `InnerHighlight` and `Noise` effects, trait objects for custom widgets (a custom node is `Tree::custom`, a rectangle in layout, focus and Responses that the app paints itself), `FocusRing` and `Scrim` surfaces.

### Theme files

Two loaders, same effect grammar (`parse_fx`), so a file can move between them unchanged:

* `Look::from_text`, always available, no dependency: a line format.
* `Look::from_toml`, behind the cargo feature `toml` (off by default, adds `toml`, `serde_core`, `winnow` and three small crates only when enabled; the default tree has none of them, checked with `cargo tree`). It reads a table per surface and state with an `fx` array of effect strings.

The effect strings stay one short line each (`glow accent 0.5 24 0`) instead of nested TOML tables, because a stack is read by eye and diffed as a list, and the same string works in both loaders. A stricter schema (one TOML table per effect, typed fields) would catch more typos at load time but triples the file length and needs serde derive on every effect. Not chosen: low end apps pay for it and the load errors already name the surface, state and line.

Line format:

```
[panel.rest]
fx = "blur 1 ink 0.4" "fill paper 0.05"
[pill.focus]
fx = "glow accent 0.5 24 0" "fill paper 0.9"
```

The same in TOML:

```toml
[panel.rest]
fx = ["blur 1 ink 0.4", "fill paper 0.05"]

[pill.focus]
fx = ["glow accent 0.5 24 0", "fill paper 0.9"]
```

Tests: `crates/ui/tests/toml_themes.rs` loads two themes from text, renders both and checks the stacks differ and that TOML and the line format give identical commands (run with `cargo test -p glass_bench_ui --features toml`).

### Quality ladder

The tier rules are not a second copy. `expand_stack` reads `Quality::profile()` from the renderer (`blur`, `shadow`, `glow` flags), the same flags the Painter uses when it drops quads. `expansion_under_every_tier_equals_high_minus_what_the_painter_profile_drops` checks every surface and every tier. A blur effect keeps its tint fill when blur is off, so the surface still reads as a panel.

## Cost, measured

Release build, one core pinned with taskset, 200 frames, noop GPU, host busy with other work, so treat times as an upper bound. The counting allocator and the series helpers are the ones from `frame_bench` (`crates/glass_bench/examples/common/counting.rs`, included by both examples). Run it yourself:

```
cargo run --release -p glass_bench --example widget_cost
```

Settings screen from `SettingsScreen` (5 rows, 19 nodes) and the 2000 row virtual list (24 nodes built), per tier:

| screen | tier | frame p50 / p99 | paint to ops p50 | renderer CPU p50 | effect passes | allocs per steady frame | share of 16.7 ms (frame plus paint) |
|---|---|---|---|---|---|---|---|
| settings | High | 1.9 / 2.6 us | 0.7 us | 21.3 us | 3 | 0 | 0.016% |
| settings | Medium | 1.8 / 2.4 us | 0.7 us | 19.5 us | 3 | 0 | 0.015% |
| settings | Low | 2.0 / 2.1 us | 0.7 us | 20.2 us | 0 | 0 | 0.016% |
| 2000 row list | High | 1.8 / 2.0 us | 1.0 us | 15.0 us | 1 | 0 | 0.017% |
| 2000 row list | Medium | 1.3 / 2.0 us | 0.6 us | 10.8 us | 1 | 0 | 0.011% |
| 2000 row list | Low | 1.9 / 2.0 us | 1.0 us | 14.9 us | 0 | 0 | 0.017% |

Low drops all three effect passes and 3 of 24 painter items for the settings screen; the renderer CPU falls from 21.3 to 20.2 us. The settings screen used to allocate 4 times per frame. They were not in `apply` or the number label: `SettingsModel::page` split its path into a `Vec<&str>` on every `row_count` call, and the screen calls it twice per frame. A single segment path now returns the category without splitting, and `crates/widgets/tests/alloc.rs` asserts 0 allocations for the settings screen and the 2000 row list. The table was measured again after that change.

Deterministic instruction counts (callgrind, release, measured again after the allocation fix): 10 frames of every tier and screen is 41.5 M instructions and 110 frames is 183.2 M, so one frame of all six tier and screen runs is 1.42 M instructions (it was 1.40 M before the sweep), about 0.24 M per run, at one instruction per cycle on a 1 GHz core about 1.4% of the 16.7 M cycle frame for the whole renderer CPU path (widget layer plus Painter submit on the noop GPU). The widget layer alone is under 0.1 M instructions per frame.

Text measurement goes through a 1024 slot cache keyed by text, size, weight and width (`Cached` in `ui.rs`), so a steady frame calls the real text engine zero times. That cache is why the settings frame fell from 8.1 us to 2.0 us once measurement was cached.

The widget path costs about 2 us more per frame than calling the painter with hand placed rects. `cargo check -p glass_bench_widgets --target armv7-unknown-linux-gnueabi` passes. No low end CPU was used for timing (the Pi 5 and the TV were not touched), so there are no armv7 times, only these host instruction counts. Ids are 32 bit and the hot paths have no atomics, f64 or 64 bit hashes.

Binary size: the stripped release `minimal` example (58 lines, widget layer) is 16.5 MB and `hello` (free functions) is 18.8 MB; the two draw different things so this only shows the widget layer is not the dominant cost. The widgets rlib is 0.96 MB unstripped in release. Cold compile of the crate on a busy host: about 25 s.

The Mac compile and test run (core and widgets, `cargo check` plus the widget test files) passed in a scratch directory that was removed afterwards.

## Test run times

Workspace, single threaded, both software renderer variables, all features: 87 s wall (88 s with the 2425 merge; the 80 s earlier figure was before the merge). The slowest five test binaries: `crates/render/tests/aa.rs` 53 s, `crates/render/tests/bench_gpu.rs` 18 s, `crates/ui/tests/segmented.rs` 1.8 s, `crates/ui/tests/components.rs` 1.4 s, `crates/render/tests/quality_flags.rs` 1.4 s. The first two are GPU pixel tests and are the only slow ones. All widget test files together take under 0.2 s.

## Migration status per part

| part | on the widget layer | parity test | old free function |
|---|---|---|---|
| `glass` panel and overlay | `Surface::Panel`, `Surface::Overlay` | green, cinema command list equal | body is now a thin wrapper over the effect stack (same signature, high contrast branch kept) |
| `pill_focus` | `Surface::Pill`, `Row`, `Field` | green at rest, half and full focus, both pointer modes | untouched: the old code cuts the glow below focus 0.02, the blended stack does not, so a wrapper would differ for tiny focus values |
| list row | `Tree::list_row`, `Surface::Row` | green | untouched |
| settings list | `SettingsScreen` | green: row rects, focus order, events for every row kind | `SettingsView` untouched, still the engine for apps that pin it |
| text input | `Tree::field` | geometry comes from the same `text_input_geometry` | untouched |
| slider | `Tree::slider` | thumb, track and shadow commands equal | untouched |
| segmented | `Tree::segmented` | cell focus commands equal | untouched |
| card | `Tree::card` | rest and focus shadow and glow equal; art painting stays in the app | untouched |
| dialog | `Tree::dialog` | panel equal | untouched |
| toast | `Tree::toasts` over `ToastStack` | overlay equal; wrap uses `break_lines` | untouched |

`glass` is the one body replaced, because it is the one place where parity was exact and the signature did not need to change. The others stay as they are until a wrapper can be shown equal at every focus value, which an app pinning an older rev needs.

## An app with its own screens and back stack

A TV style app owns a screen enum, a `NavStack`, and its own event sources. It feeds the layer like this:

```rust
enum Screen { Home, Settings, Player }

struct App { ui: Ui, nav: NavStack<Screen>, model: Model, settings: SettingsScreen }

impl App {
    fn frame(&mut self, events: &[Event], dt: f32, meas: &mut dyn Measurer) -> Option<BackKind> {
        let nav = &mut self.nav;
        let model = &mut self.model;
        let settings = &mut self.settings;
        let screen = *nav.current();
        let mut build = |t: &mut Tree, r: &Responses, q: &Query| match screen {
            Screen::Home => home(t, r, q, model),
            Screen::Settings => {
                settings.apply(r);
                let rows = settings.row_count();
                settings.build(t, q.window(settings.list, rows, PITCH_DP));
            }
            Screen::Player => player(t, r, q, model),
        };
        let info = self.ui.frame(nav, events, dt, meas, &mut build);
        if self.ui.responses.clicked(Id::new("open-settings")) {
            self.nav.push(Screen::Settings);
        }
        info.back
    }
}
```

The platform converts its own events (winit, Android, a remote key map) into `core::input::Event` (pointer, touch, key, text, IME) and passes them in the slice. The layer runs them through `core::input::Input` itself, so the app no longer calls it. `info.back` says what Back did: `Popped`, `ClosedKeyboard`, `Dialog` (a dialog was cancelled, the stack was not touched) or `Exit` (the stack was at its root, the app should leave). Pasting is a hook: when `ui.want_paste` is set, read the clipboard and call `ui.paste(text)`; after a copy or cut `ui.clipboard_out` holds the text to put on the clipboard.

What the app can drop once its screens run through the layer: its own `Scroller` per list (the layer keeps one per scroll area or list id, with the same anchor rule and focus following), the `Hits` registry and router ladders for those screens, per screen `keymap` tables for focus movement (arrow keys, Tab, Home and End are handled by the layer), `TextFocus` bookkeeping for fields (the layer sets and releases it), and hover to focus code (hover only updates the hovered flag).

What the app keeps: the screen enum and the `NavStack` itself (the layer calls `NavStack::back`, the app pushes and pops for navigation), its model, any `keymap` for app actions (play, search), its renderer and image textures, and the code that paints art (card images, video) inside a `Tree::custom` rectangle. Screens not yet moved keep using the parts they use today; both can live in one app.

## How to add a widget in 5 steps

1. Add a `Kind` variant in `crates/widgets/src/tree.rs` and a builder method on `Tree` that sets its fields (id, value, text, surface, focusable).
2. Give it a size in `Layout::content` in `layout.rs` using `Metrics` (dp tokens, never raw numbers).
3. Route its input in `Ui::activate`, `Ui::click` and `Ui::key` in `ui.rs`: set `changed`, `value` and `activated` on its Response.
4. Paint it in `Ui::paint_ops` by asking for surfaces (`self.surface(..)`) and text. Never call blur, glow or shadow there.
5. Add a harness test in `crates/widgets/tests/input.rs`, a row in the settings scene in `crates/glass_bench/examples/common/widgets_scene.rs` and a row in `docs/parts.md`.

For one off visuals use `Tree::custom(id, w_dp, h_dp)`: it takes part in layout, focus and Responses, and the app paints inside its placed rect.

## Two apps on the layer only

`crates/glass_bench/examples/kiosk.rs` (a clock and a 120 row list on remote keys and touch, 1280x720 and 1920x1080) and `crates/glass_bench/examples/phone.rs` (a settings screen with a text field at 390 and 412 wide) are built only on `glass_bench::widgets`. `crates/glass_bench/tests/kiosk.rs` and `crates/glass_bench/tests/phone.rs` run the scripted journeys headless on the harness clock: move focus, activate, scroll, pick, type, Back, plus a still at each size. `examples/minimal.rs` stays the 58 line starting point.

## Migrating an app that wires the free functions by hand

Do the steps in order. The order comes from the audit of the first app that adopted the parts: an app with 11 scroll owners (9 private wheel clamps, 4 indicator tracks, one easing inside paint), 15 Back handlers, 14 hand written key press functions, 6 pointer and 5 text routing ladders, 5 text fields with 4 on screen keyboards, 7 row painters, 3 panel kinds and 4 settings row sets. Each step is safe to ship alone, and the older parts keep working beside the layer, so one screen can move at a time.

| step | old hand wiring | becomes | risk |
|---|---|---|---|
| 1 | settings rows by hand, one row set per screen | `SettingsModel` and `SettingsScreen` | low, parity tested against `SettingsView` |
| 2 | toasts and empty states drawn per screen | `Tree::toasts` over `ToastStack`, `Tree::label` with `Role::Hint` in a `Tree::panel` | low |
| 3 | one private scroll owner per list: wheel clamp, indicator track, easing in paint | `Tree::vlist` and `Query::window`, or `Tree::scroll`, one screen at a time on the shared `Scroller` | low to medium |
| 4 | Back handlers per screen, `TextFocus` and keyboard bookkeeping | `Ui::frame` with the app's `NavStack`, read `FrameInfo::back` | medium |
| 5 | hand written key press functions and a `Hits` registry with pointer ladders | `Responses` by `Id` (`clicked`, `activated`, `acted`), focus from placed rects, `.order(n)` and `.default_focus()`; app actions stay in a `keymap` | medium |
| 6 | text input state, IME, paste, on screen keyboards | `Tree::field`, `Ui::field_text`, `Ui::paste`, `Ui::clipboard_out` | higher |
| 7 | panel, dialog and row painters with hand placed rects | `Tree::panel`, `Tree::dialog`, `Tree::list_row`, `Tree::card` with a `Surface` | higher, many visual parity checks |
| 8 | the whole screen | one build function per screen on the widget layer | per screen |

A render scale setting stays in the app. It builds the `Scale` it gives to `Ui::new` or `Ui::scale`, and every size in the tree is dp, so a changed scale moves the whole screen with no per screen code. Pixel numbers in a screen become `Space` tokens and theme tokens (for example `Spacing::toast_max_w`, `Spacing::control_inset`) before any of the steps above.

### Gaps found by the first adopter

| gap | covered today | where |
|---|---|---|
| follow focus anchor as a fraction of the viewport, set by the theme | yes, `Spacing::scroll_anchor` feeds every scroll area and list; default 0.35, an app sets 0.38 in its theme | `crates/widgets/tests/adoption.rs` `follow_focus_anchor_is_a_theme_fraction` |
| indicator painter at the window edge | yes, `Tree::scroll_indicator(id, target, horizontal)` is a leaf that paints a `Surface::Track` and `Surface::Thumb` at the edge of its parent from the target scroller; `Ui::indicator` still gives the raw geometry | `crates/widgets/tests/indicator.rs`, `crates/widgets/tests/adoption.rs` `scroll_indicator_geometry_tracks_the_offset` |
| stateless row window for lists drawn from a slice | yes, `row_window(offset, view, count, row_dp)` is a pure function and `Query::window` calls it | `crates/widgets/tests/adoption.rs` `row_window_is_a_pure_function_of_offset_view_and_count` |
| flow list drags must not become key presses or activations | yes, a touch drag scrolls the list, activates no row and leaves focus alone | `crates/widgets/tests/adoption.rs` `a_touch_flow_drag_scrolls_and_never_activates_or_presses_keys` |
| end room and top clearance in a scroll area | yes, vertical padding on a `Tree::scroll` child or on a `Tree::vlist` is both top clearance and end room, so the last row scrolls clear of the edge | `crates/widgets/tests/adoption.rs` `padding_inside_a_scroll_area_adds_top_clearance_and_end_room`, `padding_on_a_virtual_list_gives_top_clearance`, `a_virtual_list_with_padding_can_scroll_its_last_row_clear_of_the_edge` |

### Scroll indicator

`Tree::scroll_indicator(id, target, horizontal)` goes last inside a `Tree::stack` that also holds the `Tree::scroll` or `Tree::vlist` with id `target`. It sits on the right edge (or the bottom edge when horizontal) and draws nothing when the content fits.

- Sizes come from `ListTokens`: `bar_width`, `bar_inset`, `min_thumb`. Below `COMPACT_WIDTH_DP` the track uses `bar_touch_width` and the hit area is at least `MIN_TOUCH_DP`.
- Dragging the thumb moves the offset one to one with the content ratio and sets `changed`, `dragged` and `value` (the offset) on the indicator's `Response`.
- A click on the track pages toward the click with the same page step as the keyboard. A click on the thumb does nothing. Hover never scrolls.
- The indicator fades after `bar_hold` plus `bar_fade` seconds of idle on the frame clock, and wakes on scroll, hover or press. With reduced motion it stays fully shown and never animates.
- A steady frame allocates nothing, covered by `crates/widgets/tests/alloc.rs`.

For each screen keep the model and the screen enum in the app, build the tree from the model every frame, and apply `Responses` to the model at the top of the build closure.

### Behaviour that must not change

- Focus order is the layout order: compare `Harness::focus_order` before and after for every screen, and keep the same default focus.
- Column memory: moving down and back up returns to the same column.
- Anchor scroll: focus moving past the edge scrolls just enough, and a restored screen returns to the same offset.
- Hover never scrolls and never moves focus under a stationary cursor. A tap activates with no hover first.
- Back always goes through `NavStack::back`: keyboard first, then a dialog, then the stack, then exit.
- A focused text field owns the keys, and Back leaves the field before it pops the screen.
- Touch targets stay at least `MIN_TOUCH_DP`.
- Reduced motion still snaps.
- Check each moved screen at 1280x720, 1920x1080, 390x844 and 412x900, and keep a harness test of its journey as the kiosk and phone tests do.

## Old free function to widget

| old | widget | note |
|---|---|---|
| `components::glass` | `Surface::Panel`, `Surface::Overlay` | parity tested, body is a thin wrapper over the effect stack, signature unchanged |
| `components::pill_focus` | `Surface::Pill`, `Surface::Row`, `Surface::Field` | parity tested for rest, focus, pointer |
| `components::button` | `Tree::button` | tabs are not built, no app needs them yet |
| `card::card` | `Tree::card` | `Surface::Raised`, art painting stays in the app |
| `slider::slider` | `Tree::slider` | keys, drag and snap by step |
| `segmented::segmented_control` | `Tree::segmented` | equal width cells |
| `input::text_input` | `Tree::field` | `core::text_field::TextField` behind it |
| `list::list_view` | `Tree::vlist` with `Query::window` | only the window is built |
| `scroll_view::scroll_view` | `Tree::scroll` | `core::scroll::Scroller` per id |
| `dialog::dialog` | `Tree::dialog` | traps focus, Back cancels it first |
| `toast::toast_stack` | `Tree::toasts` over `ToastStack` | one overlay row per toast, text wrapped with `break_lines` |
| `settings_list` | `SettingsScreen` | built from widgets, parity tested against `SettingsView` |

Parity is green for every row above; see the migration status table for what was wrapped. Only `glass` has its body replaced, a thin wrapper that paints through the same effect stack. Every other old function keeps its code, because a wrapper must be equal at every focus value and apps pin an older rev.
