# Scroll anchor and insets

A focus follow aligns the focused row on the anchor line, a fraction of the viewport (`ScrollTarget::new(anchor)`, the theme's `scroll_anchor` for widgets lists).

## The rule

* Rows stay where the page lays them out until their centre passes the anchor line. The first rows are not pushed down to reach the line.
* After that the focused row sits on the line as the list scrolls.
* The last row reaches the line when the scroller has a trailing inset. Without it the offset stops at `content - viewport` and the last row drifts to the bottom edge.
* A short list that fits the viewport does not scroll, unless `end_room_when_short` is set.

## API

```rust
let mut s = Scroller::new(ScrollConfig::default());
let trailing = s.config().target.trailing_for(last_row_height, viewport);
s.set_insets(0.0, trailing);
s.set_end_room_when_short(false);
```

* `set_insets(leading, trailing)`: `max()` becomes `content - viewport + trailing` when the content is longer than the viewport. The leading inset is clearance kept above a focused row at the top.
* `ScrollTarget::offset_for_insets` is the focus rule with insets. `offset_for` is the same with no insets.
* `ScrollTarget::trailing_for(last_size, viewport)` gives `viewport * (1 - anchor) - last_size / 2`, the inset that puts the last row centre on the line.
* In the widgets crate, `Ui::set_end_anchor(list, true)` applies that inset to a virtual list every frame.

Reduced motion and the glide settle on the same offset. The steady state frame does no allocation and adds a few arithmetic operations.

The gallery scene `end_row_scene` shows the last row focused with the inset off and on.
