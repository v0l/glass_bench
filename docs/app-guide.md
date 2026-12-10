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

## Settings rows

`core::settings::SettingsModel` holds categories and rows (toggle, choice, number, text, action, link) with search, deep link paths such as `audio/output`, and `layout_for` (columns on wide, stack on narrow). The app supplies rows and storage.
