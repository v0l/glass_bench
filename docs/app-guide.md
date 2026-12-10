# App guide

How an app builds a screen from glass_bench parts. Rule: scrolling, Back, key handling, pointer gestures and hit testing live once in `core` or `ui`. An app screen composes them and never writes its own.

## Scroll

`core::scroll::Scroller` holds offset, content and viewport sizes and the anchor rule `ScrollTarget` (one fraction, default 0.35, the same for vertical and horizontal). Sources: wheel, touch drag, keyboard (`ScrollKey`) and focus movement (`focus_item` with `FocusVia::Key` or `Tap`). `FocusVia::Hover` and `ScrollSource::Hover` never move anything, so a stationary or moving cursor cannot scroll or steal focus. Drags rubber band at the ends and coast with a spring on release. `snapshot` and `restore` keep a position across screens. Reduced motion jumps instead of gliding.

`ui::ScrollController` wraps a `Scroller` with theme tokens, consumes `Gesture` values and draws through `scroll_view` (clip, edge fades, scrollbar). `list_view` accepts either `ScrollState` or `ScrollController`.

## Gestures

`core::gestures::Gestures` turns pointer events into `Hover`, `Press`, `Tap`, `LongPress`, `DragStart`, `Drag`, `DragEnd`, `Wheel` and `EdgeSwipeBack`. Slop comes from `Scale::touch_slop` and `Scale::pointer_slop` (dp constants in `scale.rs`). A tap activates the focusable under it with no hover first. A drag cancels the tap and feeds the scroll view that owns the axis.

## Navigation and Back

`core::nav::NavStack` holds screens with push, pop, replace and reset. Escape, the remote Back, a pointer back and `Gesture::EdgeSwipeBack` all call `NavStack::back`. Back first closes the on screen keyboard (`core::text_focus::TextFocus`), then pops, and at the root returns `BackOutcome::Exit` for the app to decide. `remember` stores focus and scroll for the screen below, and the `Popped` event returns them. `ui::back_pill_for` returns a layout for every pushed screen unless it was pushed with `BackPill::OptOut`; the pill is labelled and at least `MIN_TOUCH_DP` (44 dp).

## Key maps

`core::keymap::KeyMap<A>` is a table of (key, remote, pad or pointer click, mode) to the app's action type. One `dispatch` serves keyboard, remote and pointer. Repeats pass only for bindings declared repeating. A trigger that is a Back and has no binding returns `Dispatch::Back` for the nav stack.

## Text focus

`core::text_focus::TextFocus` owns keyboard focus: one field at a time, the keyboard request follows focus, Back closes it first.

## Keyboard and text routing

`core::keyboard::Keyboard` is the on screen keyboard model: a `KeyLayout` (`qwerty`, `digits` or your own) over a column aligned `FocusGrid`, shift, secret fields with show and hide, done and back outcomes, tap by cell. `ui::keyboard_layout` lays keys out in any area (desktop and phone) and `keyboard` paints them. `core::text_touch::touch_edits` turns a tap into caret placement and a long press into word selection with a menu request.

## Router

`core::router` replaces the if let ladders over the open screen. Each screen or layer implements `Surface` (hits, focus_at, navigate, press, scroll, field). The app passes its layers top first. `hover`, `click`, `key`, `scroll`, `edit`, `submit`, `back` and `command` route to the top layer (a layer can refuse the pointer or be non modal), hover focuses with `FocusVia::Hover`, a click focuses with `FocusVia::Tap` then activates, and `back` closes the keyboard, asks the layer, pops the stack, then reports `Exit`. `Hits` is the registry painters fill each frame.

## Settings list and dialogs

`ui::SettingsView` draws a `SettingsModel`: categories in a left column when the area is wide and landscape, a stack of pages otherwise, search, deep links (`open("audio/output")`), toggles, choices, numbers, text and action rows, all on `ScrollController` and `NavStack`. The app reads `take_events()` and stores values. `ui::panel_frame`, `panel`, `scrim` and `dialog` are the one frame for panels and confirm dialogs; `core::dialog::Dialog` is the model.

## Why apps wrote their own

An audit of one app found a private copy of nearly every part. Reasons found and what changed here:

| Part | Why a copy was written | Change |
|---|---|---|
| `ToastStack` | measuring needed a `Renderer` the screen code did not hold, and a single text line was simpler | `measure_toasts_with` takes any `TextMeasure`, `ToastStack::say` for the common case |
| `ListMetrics` and `ScrollState` | no anchor rule, no hover rule, no touch drag, scroll offset tied to one state type | `list_view` takes any `ScrollOffset`, `ScrollController` has the anchor rule, drag and fling, `ListMetrics::row_top` and `ScrollController::follow_row` follow focus |
| `text_input` | no hit target for the router, no touch caret path | `register_text_input` and `core::text_touch` |
| `message` | fixed x, y and width, no centring, no way to fill an area | `message_in` fits an area and can centre |
| `skeleton_row` | horizontal only, one fixed row count | `skeleton_column` fills a column of rows and honours reduced motion |
| on screen keyboard | none in the library | `core::keyboard` and `ui::keyboard` |
| settings, dialogs, Back, key maps | none in the library | `SettingsView`, `dialog`, `NavStack`, `KeyMap` |
| segmented, slider | not known to exist | listed in `docs/parts.md` with a gallery scene each |

## Settings rows

`core::settings::SettingsModel` holds categories and rows (toggle, choice, number, text, action, link) with search, deep link paths such as `audio/output`, and `layout_for` (columns on wide, stack on narrow). The app supplies rows and storage.
