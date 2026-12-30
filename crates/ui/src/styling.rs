use alloc::format;
use alloc::string::String;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    Radius,
    Pad,
    Gap,
    Border,
    Paint,
    Text,
    Icon,
    Shadow,
    Rest,
    Hover,
    Focus,
    Pressed,
    Disabled,
    MinHit,
}

impl Aspect {
    pub const ALL: [Aspect; 14] = [
        Aspect::Radius,
        Aspect::Pad,
        Aspect::Gap,
        Aspect::Border,
        Aspect::Paint,
        Aspect::Text,
        Aspect::Icon,
        Aspect::Shadow,
        Aspect::Rest,
        Aspect::Hover,
        Aspect::Focus,
        Aspect::Pressed,
        Aspect::Disabled,
        Aspect::MinHit,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Aspect::Radius => "radius",
            Aspect::Pad => "pad",
            Aspect::Gap => "gap",
            Aspect::Border => "border",
            Aspect::Paint => "paint",
            Aspect::Text => "text",
            Aspect::Icon => "icon",
            Aspect::Shadow => "shadow",
            Aspect::Rest => "rest",
            Aspect::Hover => "hover",
            Aspect::Focus => "focus",
            Aspect::Pressed => "pressed",
            Aspect::Disabled => "disabled",
            Aspect::MinHit => "min_hit",
        }
    }
}

pub const LITERAL: &str = "none: literal in the painter";

#[derive(Clone, Copy, Debug)]
pub struct Component {
    pub module: &'static str,
    pub name: &'static str,
    pub controls: &'static [(Aspect, &'static str)],
}

impl Component {
    pub fn control(&self, a: Aspect) -> &'static str {
        self.controls
            .iter()
            .find(|(x, _)| *x == a)
            .map(|(_, v)| *v)
            .unwrap_or(LITERAL)
    }

    pub fn key(&self) -> String {
        format!("{}::{}", self.module, self.name)
    }
}

pub fn is_none(control: &str) -> bool {
    control.starts_with("none")
}

use Aspect::*;

const fn c(
    module: &'static str,
    name: &'static str,
    controls: &'static [(Aspect, &'static str)],
) -> Component {
    Component {
        module,
        name,
        controls,
    }
}

pub const COMPONENTS: &[Component] = &[
    c(
        "components",
        "touch_stick",
        &[(Paint, "slider.track_alpha"), (Paint, "slider.ring_alpha")],
    ),
    c(
        "back_pill",
        "back_pill",
        &[
            (Focus, "focus.fill"),
            (Pad, "back_pill.pad_ratio"),
            (Rest, "back_pill.fill_alpha"),
            (Paint, "back_pill.ink_alpha"),
        ],
    ),
    c(
        "header_bar",
        "header_bar",
        &[
            (MinHit, "header_bar.height"),
            (Pad, "header_bar.pad"),
            (Gap, "header_bar.gap"),
            (Text, "header_bar.title_size"),
            (Text, "header_bar.title_alpha"),
            (Paint, "header_bar.fill_alpha"),
            (Border, "header_bar.rule_width"),
            (Paint, "header_bar.rule_alpha"),
            (MinHit, "header_bar.centre_max_w"),
        ],
    ),
    c(
        "avatar",
        "avatar",
        &[
            (Border, "avatar.ring_width"),
            (Paint, "avatar.ring_color"),
            (Gap, "avatar.gap"),
            (MinHit, "avatar.size"),
            (MinHit, "avatar.small_size"),
            (MinHit, "avatar.large_size"),
        ],
    ),
    c(
        "badge",
        "badge",
        &[
            (Pad, "badge.pad_x"),
            (Pad, "badge.pad_y"),
            (Text, "badge.text"),
            (Icon, "badge.mark"),
            (Icon, "badge.dot"),
            (Gap, "badge.gap"),
            (Radius, "badge.radius"),
            (Paint, "badge.fill_alpha"),
            (Paint, "badge.halo"),
            (Paint, "badge.halo_alpha"),
        ],
    ),
    c(
        "badge",
        "corner_badge",
        &[(Pad, "badge.inset"), (Text, "badge.text")],
    ),
    c(
        "badge",
        "badge_pair",
        &[(Pad, "badge.inset"), (Gap, "badge.gap")],
    ),
    c(
        "card",
        "card",
        &[
            (Radius, "radii.card"),
            (Radius, "frame.card.radius"),
            (Border, "card.edge_ring_width"),
            (Paint, "card.dim"),
            (Text, "card.title_size"),
            (Shadow, "card.rest_shadow_blur"),
            (Rest, "card.rest_shadow_alpha"),
            (Focus, "card.focus_shadow_alpha"),
            (Focus, "card.halo_alpha"),
            (Hover, "card.pointer_ring_alpha"),
            (Paint, "card.wash_alpha"),
        ],
    ),
    c(
        "card",
        "corner_pills",
        &[
            (Gap, "card.pill_gap"),
            (Pad, "card.pill_inset"),
            (Text, "card.chip_size"),
        ],
    ),
    c(
        "card",
        "hero_text",
        &[(Text, "hero.title_leading"), (Gap, "hero.title_gap")],
    ),
    c(
        "chart",
        "sparkline",
        &[
            (Rest, "chart.spark_fill_alpha"),
            (Border, "chart.spark_line_w"),
        ],
    ),
    c(
        "chart",
        "sparkline_area",
        &[
            (Rest, "chart.spark_fill_alpha"),
            (Border, "chart.spark_line_w"),
        ],
    ),
    c(
        "chart",
        "line_chart",
        &[
            (Border, "chart.line_w"),
            (Text, "chart.axis_scale"),
            (Gap, "chart.gap"),
            (Text, "chart.readout_alpha"),
            (Text, "chart.char_w"),
            (Focus, "chart.focus_epsilon"),
        ],
    ),
    c(
        "chart",
        "trend_chart",
        &[
            (Border, "chart.line_w"),
            (Text, "chart.axis_scale"),
            (Gap, "chart.gap"),
            (Text, "chart.readout_alpha"),
            (Text, "chart.char_w"),
        ],
    ),
    c("chart", "chart_cursor", &[]),
    c("chart", "chart_tip", &[(Text, "chart.char_w")]),
    c(
        "chart",
        "bar_chart",
        &[
            (Radius, "chart.bar_radius"),
            (Gap, "chart.bar_gap_ratio"),
            (Rest, "chart.bar_alpha"),
            (Text, "chart.value_scale"),
            (Text, "chart.readout_alpha"),
            (Text, "chart.char_w"),
            (Focus, "chart.focus_epsilon"),
            (Radius, "frame.chart_bar.radius"),
        ],
    ),
    c(
        "components",
        "glass",
        &[
            (Border, "glass.ring_width"),
            (Paint, "glass.tint"),
            (Radius, "frame.panel.radius"),
        ],
    ),
    c(
        "components",
        "pill_focus",
        &[
            (Focus, "focus.glow_alpha"),
            (Shadow, "focus.button_glow_blur"),
        ],
    ),
    c(
        "components",
        "focus_ring",
        &[
            (Focus, "focus.pointer_ring_alpha"),
            (Border, "focus.pointer_ring_width"),
            (Gap, "focus.pointer_ring_grow"),
        ],
    ),
    c(
        "components",
        "selected_fill",
        &[
            (Pressed, "focus.selected_ring_alpha"),
            (Border, "focus.selected_ring_width"),
            (Paint, "focus.high_contrast_selected_fill"),
        ],
    ),
    c("components", "blur_ramp", &[]),
    c("components", "backdrop_gradient", &[]),
    c(
        "components",
        "wash",
        &[(Paint, "panel.wash_alpha"), (Paint, "card.wash_alpha")],
    ),
    c(
        "components",
        "tab_bar",
        &[
            (Radius, "tab.radius"),
            (Rest, "tab.selected_fill"),
            (Gap, "tab.text_gap"),
            (Pad, "spacing.tab_pad"),
            (Gap, "spacing.tab_gap"),
            (MinHit, "spacing.tab_height"),
            (Text, "type_scale.tab"),
            (Focus, "focus.tab_glow_blur"),
            (Shadow, "focus.tab_glow_blur"),
        ],
    ),
    c(
        "components",
        "button",
        &[
            (Radius, "button.radius"),
            (Paint, "button.fill"),
            (Rest, "button.fill_alpha"),
            (Border, "button.ring_alpha"),
            (Gap, "button.text_gap"),
            (Hover, "button.hover_ring_width"),
            (Pad, "spacing.button_pad"),
            (MinHit, "spacing.button_height"),
            (Text, "type_scale.button"),
            (Focus, "focus.button_glow_alpha"),
            (Shadow, "focus.button_glow_blur"),
        ],
    ),
    c(
        "components",
        "accent_button",
        &[
            (Radius, "button.accent_radius"),
            (Gap, "button.text_gap"),
            (Pad, "spacing.button_pad"),
            (MinHit, "spacing.button_height"),
            (Text, "type_scale.button"),
            (Paint, "accent"),
            (Focus, "focus.button_glow_alpha"),
            (Shadow, "focus.button_glow_blur"),
        ],
    ),
    c(
        "components",
        "pill",
        &[
            (Radius, "chip.radius"),
            (Paint, "chip.shape"),
            (Pad, "chip.pad_ratio"),
            (Text, "chip.text_ratio"),
            (Gap, "spacing.pill_gap"),
            (Text, "type_scale.hint"),
        ],
    ),
    c(
        "components",
        "message_fit",
        &[(Text, "type_scale.title"), (Gap, "spacing.message_gap")],
    ),
    c(
        "components",
        "message_in",
        &[(Text, "type_scale.title"), (Gap, "spacing.message_gap")],
    ),
    c(
        "components",
        "message",
        &[(Text, "type_scale.title"), (Gap, "spacing.message_gap")],
    ),
    c(
        "components",
        "skeleton_column",
        &[
            (Radius, "radii.skeleton"),
            (Radius, "frame.skeleton.radius"),
        ],
    ),
    c(
        "components",
        "skeleton_row",
        &[
            (Radius, "radii.skeleton"),
            (Radius, "frame.skeleton.radius"),
        ],
    ),
    c(
        "components",
        "toast",
        &[
            (Radius, "toast.radius"),
            (Pad, "toast.pad"),
            (Text, "type_scale.hint"),
            (Radius, "frame.toast.radius"),
        ],
    ),
    c("dialog", "scrim", &[]),
    c(
        "dialog",
        "panel",
        &[
            (Pad, "panel.pad_min"),
            (Gap, "panel.gap"),
            (Radius, "radii.panel"),
            (Radius, "frame.panel.radius"),
            (Paint, "panel.wash_alpha"),
        ],
    ),
    c(
        "dialog",
        "dialog",
        &[(Gap, "panel.gap"), (Radius, "radii.panel")],
    ),
    c("effects", "paint_stack", &[]),
    c("effects", "replay", &[]),
    c(
        "epg",
        "epg_block",
        &[
            (Text, "type_scale.caption"),
            (Pad, "spacing.control_inset"),
            (Pad, "epg.block_pad"),
            (Radius, "epg.block_radius"),
            (Rest, "epg.rest"),
            (Focus, "epg.ring_focus"),
        ],
    ),
    c(
        "epg",
        "epg_time_tick",
        &[
            (Text, "type_scale.caption"),
            (Text, "epg.tick_label_size"),
            (Gap, "epg.tick_top"),
            (Border, "epg.tick_w"),
        ],
    ),
    c(
        "epg",
        "epg_time_tick_within",
        &[
            (Text, "type_scale.caption"),
            (Text, "epg.tick_label_size"),
            (Gap, "epg.tick_top"),
            (Border, "epg.tick_w"),
        ],
    ),
    c(
        "epg",
        "channel_logo",
        &[(Radius, "epg.logo_radius"), (Pad, "epg.logo_inset")],
    ),
    c("epg", "text_underline", &[(Text, "epg.underline_alpha")]),
    c(
        "epg",
        "epg_now_line",
        &[
            (Border, "epg.now_w"),
            (Gap, "epg.now_top"),
            (Radius, "epg.now_radius"),
            (Radius, "epg.now_head_radius"),
        ],
    ),
    c(
        "feed_stack",
        "feed_stack",
        &[
            (Radius, "toast.radius"),
            (Pad, "toast.pad"),
            (Gap, "spacing.message_gap"),
            (Paint, "feed_stack.glass_dark"),
            (Border, "feed_stack.ring_ratio"),
            (Paint, "feed_stack.initial_fade"),
            (Text, "feed_stack.text_alpha"),
        ],
    ),
    c("fps_overlay", "fps_overlay", &[]),
    c("glyphs", "glyph", &[]),
    c("glyphs", "glyph_badge", &[]),
    c("glyphs", "skip_badge", &[]),
    c("icons", "icon", &[(Border, "icons.stroke")]),
    c("icons", "icon_fit", &[(Icon, "icons.glyph")]),
    c("icons", "icon_with", &[(Border, "icons.stroke")]),
    c(
        "image_card",
        "image_card",
        &[
            (Radius, "image_card.radius"),
            (Pad, "image_card.inset"),
            (Gap, "image_card.gap"),
            (Text, "image_card.meta_size"),
            (Paint, "image_card.scrim_alpha"),
            (Radius, "frame.image_card.radius"),
        ],
    ),
    c(
        "input",
        "text_input",
        &[
            (Radius, "text_input.radius"),
            (Pad, "text_input.pad"),
            (Text, "text_input.text_size"),
            (MinHit, "text_input.min_height"),
            (Rest, "text_input.rest_alpha"),
            (Focus, "text_input.glow_blur"),
            (Shadow, "text_input.glow_blur"),
            (Radius, "frame.text_input.radius"),
            (Border, "frame.text_input.border"),
        ],
    ),
    c(
        "input",
        "text_input_with",
        &[
            (Radius, "text_input.radius"),
            (Pad, "text_input.pad"),
            (Text, "text_input.text_size"),
            (MinHit, "text_input.min_height"),
            (Rest, "text_input.rest_alpha"),
            (Focus, "text_input.glow_blur"),
        ],
    ),
    c(
        "keyboard",
        "key",
        &[
            (Text, "type_scale.medium"),
            (Pad, "spacing.control_inset"),
            (Text, "keyboard.label_ratio"),
            (Rest, "keyboard.rest_alpha"),
            (Radius, "keyboard.radius_ratio"),
            (Focus, "keyboard.glow_ratio"),
        ],
    ),
    c(
        "keyboard",
        "key_fitted",
        &[
            (Text, "type_scale.medium"),
            (Pad, "spacing.control_inset"),
            (Text, "keyboard.label_ratio"),
            (Rest, "keyboard.rest_alpha"),
            (Radius, "keyboard.radius_ratio"),
            (Focus, "keyboard.glow_ratio"),
        ],
    ),
    c(
        "keyboard",
        "keyboard",
        &[
            (Text, "type_scale.medium"),
            (Pad, "spacing.control_inset"),
            (Text, "keyboard.label_ratio"),
            (Rest, "keyboard.rest_alpha"),
            (Radius, "keyboard.radius_ratio"),
            (Focus, "keyboard.glow_ratio"),
        ],
    ),
    c(
        "keyboard",
        "keyboard_fitted",
        &[
            (Text, "type_scale.medium"),
            (Pad, "spacing.control_inset"),
            (Text, "keyboard.label_ratio"),
            (Rest, "keyboard.rest_alpha"),
            (Radius, "keyboard.radius_ratio"),
            (Focus, "keyboard.glow_ratio"),
        ],
    ),
    c(
        "key_hints",
        "hint_bar",
        &[
            (Text, "key_hints.label_size"),
            (Pad, "key_hints.bar_pad"),
            (Gap, "key_hints.cap_gap"),
            (Radius, "key_hints.cap_radius"),
            (Rest, "key_hints.cap_alpha"),
            (Text, "type_scale.hint"),
        ],
    ),
    c("levels", "signal_bars", &[]),
    c("levels", "bar_columns", &[]),
    c(
        "list",
        "paint_list_scroll_bar",
        &[
            (Pad, "list.bar_inset"),
            (Rest, "list.bar_alpha"),
            (MinHit, "list.bar_touch_width"),
        ],
    ),
    c(
        "list",
        "list_view",
        &[
            (Radius, "list.row_radius"),
            (Pad, "list.cell_pad"),
            (Gap, "list.cell_gap"),
            (Rest, "list.zebra_alpha"),
            (Focus, "list.focus_glow"),
            (Pressed, "list.selected_alpha"),
            (Radius, "frame.list_row.radius"),
            (MinHit, "frame.list_row.min_height"),
        ],
    ),
    c(
        "list",
        "list_view_with",
        &[
            (Radius, "list.row_radius"),
            (Pad, "list.cell_pad"),
            (Gap, "list.cell_gap"),
            (Rest, "list.zebra_alpha"),
            (Focus, "list.focus_glow"),
        ],
    ),
    c(
        "list",
        "tile_cell",
        &[(Radius, "radii.card"), (Text, "type_scale.caption")],
    ),
    c(
        "lit_glow",
        "lit_glow",
        &[
            (Paint, "plan.lit_color"),
            (Rest, "plan.lit_alpha"),
            (Shadow, "plan.breath_depth"),
        ],
    ),
    c("look", "paint_fx", &[]),
    c("look", "glow", &[(Shadow, "focus.glow_alpha")]),
    c("look", "wash", &[(Paint, "glass.tint")]),
    c("look", "drop_shadow", &[(Shadow, "card.rest_shadow_blur")]),
    c("look", "ring", &[(Border, "glass.ring_width")]),
    c("look", "fill", &[(Paint, "glass.tint")]),
    c(
        "meter",
        "spectrum_bars",
        &[(Gap, "chart.bar_gap_ratio"), (MinHit, "chart.min_bar_h")],
    ),
    c("qr", "paint_qr", &[]),
    c(
        "room_tile",
        "room_tile",
        &[
            (Radius, "plan.radius"),
            (Pad, "plan.pad"),
            (Gap, "plan.gap"),
            (Paint, "plan.fill_alpha"),
            (Border, "plan.focus_ring_width"),
            (Focus, "plan.focus_ring_alpha"),
            (Radius, "frame.plan_tile.radius"),
            (Text, "room_tile.name_alpha"),
            (Text, "room_tile.line_alpha"),
            (Focus, "room_tile.focus_epsilon"),
        ],
    ),
    c("scene_parts", "glowing_backdrop", &[]),
    c("scene_parts", "dimmed_backdrop", &[]),
    c("scene_parts", "fade_to_ink", &[]),
    c("scene_parts", "cover_layers", &[]),
    c("scene_parts", "themed_text", &[(Text, "type_scale.medium")]),
    c("scene_parts", "colored_text", &[]),
    c("scene_parts", "cover_image", &[]),
    c("scene_parts", "bubble_thumb", &[]),
    c("scroll_view", "scroll_view", &[(Rest, "list.bar_alpha")]),
    c("scroll_view", "edge_fades", &[]),
    c(
        "scroll_view",
        "scroll_bar",
        &[
            (Pad, "list.bar_inset"),
            (Rest, "list.bar_alpha"),
            (MinHit, "list.bar_touch_width"),
        ],
    ),
    c(
        "segmented",
        "segmented_control",
        &[
            (Radius, "segmented.radius"),
            (Pad, "segmented.pad"),
            (Gap, "segmented.gap"),
            (Border, "segmented.border"),
            (Text, "segmented.text_size"),
            (Rest, "segmented.label_alpha"),
            (Focus, "segmented.focus_glow"),
            (Pressed, "segmented.selected_alpha"),
            (MinHit, "segmented.height"),
            (Icon, "segmented.mark_size"),
            (Gap, "segmented.mark_gap"),
            (Pad, "segmented.float_inset"),
            (Shadow, "segmented.float_shadow_blur"),
            (Rest, "segmented.float_shadow_alpha"),
            (Radius, "frame.segmented.radius"),
        ],
    ),
    c(
        "settings_list",
        "paint",
        &[
            (Gap, "settings.gap"),
            (MinHit, "settings.row_h"),
            (Radius, "frame.settings.radius"),
            (Pad, "frame.settings.pad"),
        ],
    ),
    c(
        "slider",
        "slider",
        &[
            (Radius, "slider.track_radius"),
            (Gap, "slider.gap"),
            (Text, "slider.label_size"),
            (Paint, "slider.fill_alpha"),
            (Shadow, "slider.thumb_shadow_blur"),
            (Rest, "slider.track_alpha"),
            (Paint, "slider.ink_alpha"),
            (Text, "slider.label_alpha"),
            (Focus, "slider.glow_alpha"),
            (Pressed, "slider.pressed_alpha"),
            (Disabled, "slider.disabled_alpha"),
            (MinHit, "slider.min_height"),
            (Radius, "frame.slider_track.radius"),
        ],
    ),
    c(
        "slider",
        "stepper",
        &[
            (Gap, "slider.stepper_gap"),
            (Pad, "slider.button_inset"),
            (Rest, "slider.stepper_rest_alpha"),
            (Pressed, "slider.pressed_alpha"),
            (Disabled, "slider.disabled_alpha"),
            (MinHit, "slider.stepper_button"),
        ],
    ),
    c(
        "toast",
        "toast_stack",
        &[
            (Radius, "toast.radius"),
            (Pad, "toast.pad"),
            (Text, "type_scale.hint"),
            (Radius, "frame.toast.radius"),
            (Pad, "frame.toast.pad"),
        ],
    ),
    c(
        "transport",
        "seek_bar",
        &[
            (Text, "type_scale.caption"),
            (Paint, "transport.track_alpha"),
            (Paint, "transport.played_alpha"),
            (Paint, "transport.mark_alpha"),
            (Shadow, "transport.knob_glow_blur"),
            (Radius, "transport.knob_r"),
            (Radius, "transport.knob_r_focus"),
        ],
    ),
    c(
        "transport",
        "seek_times",
        &[
            (Text, "type_scale.caption"),
            (Text, "transport.time_alpha"),
            (Text, "transport.remain_alpha"),
        ],
    ),
    c(
        "transport",
        "chip",
        &[
            (Paint, "accent"),
            (Focus, "transport.focus_glow_alpha"),
            (Rest, "transport.open_alpha"),
            (Rest, "transport.rest_alpha"),
        ],
    ),
    c(
        "transport",
        "chip_label",
        &[(Text, "transport.chip_ink_alpha")],
    ),
    c(
        "transport",
        "level_bar",
        &[(Paint, "transport.level_track_alpha")],
    ),
    c(
        "transport",
        "bubble",
        &[
            (Radius, "transport.bubble_radius"),
            (Shadow, "transport.bubble_shadow_blur"),
            (Paint, "transport.bubble_fill_alpha"),
        ],
    ),
    c(
        "transport",
        "caption",
        &[
            (Pad, "transport.plate_pad"),
            (Radius, "transport.plate_radius"),
        ],
    ),
];

pub fn components() -> &'static [Component] {
    COMPONENTS
}

pub fn render_text() -> String {
    let mut out = String::new();
    for comp in COMPONENTS {
        out.push_str(&comp.key());
        out.push('\n');
        for a in Aspect::ALL {
            out.push_str(&format!("  {:<9}{}\n", a.name(), controls_of(comp, a)));
        }
    }
    out
}

fn controls_of(comp: &Component, a: Aspect) -> String {
    let mut found = comp
        .controls
        .iter()
        .filter(|(x, _)| *x == a)
        .map(|(_, v)| *v);
    match found.next() {
        None => String::from(LITERAL),
        Some(first) => found.fold(String::from(first), |mut s, v| {
            s.push_str(", ");
            s.push_str(v);
            s
        }),
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub fn render_json() -> String {
    let mut out = String::from("[");
    for (i, comp) in COMPONENTS.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"module\":\"{}\",\"name\":\"{}\"",
            json_escape(comp.module),
            json_escape(comp.name)
        ));
        for a in Aspect::ALL {
            out.push_str(&format!(
                ",\"{}\":\"{}\"",
                a.name(),
                json_escape(&controls_of(comp, a))
            ));
        }
        out.push('}');
    }
    out.push(']');
    out
}
