use glass_bench_core::flow::{Inset, Justify};
use glass_bench_core::prelude::*;
use glass_bench_core::text_focus::KeyboardHint;

use crate::Id;
use crate::tree::{Align, B, Tree};

const PIN: Inset = Inset {
    left: Some(0.0),
    top: Some(0.0),
    right: Some(0.0),
    bottom: Some(0.0),
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavItem<'a> {
    pub id: Id,
    pub label: &'a str,
    pub icon: &'a str,
    pub selected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tag<'a> {
    pub part: &'a str,
    pub icon: Option<&'a str>,
    pub text: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct MediaCard<'a> {
    pub id: Id,
    pub name: &'a str,
    pub picture: Option<&'a str>,
    pub placeholder: &'a str,
    pub left: Option<Tag<'a>>,
    pub right: Option<Tag<'a>>,
    pub title: &'a str,
    pub by: &'a str,
    pub note: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct Hero<'a> {
    pub id: Id,
    pub action: Id,
    pub picture: Option<&'a str>,
    pub flag: &'a str,
    pub title: &'a str,
    pub title_size: f32,
    pub meta: &'a [String],
    pub button: Option<&'a str>,
    pub roomy: bool,
    pub ratio: f32,
    pub max_height: f32,
    pub fill: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StatRow {
    pub label: String,
    pub value: String,
    pub note: String,
}

#[derive(Clone, Copy, Debug)]
pub struct StatPanel<'a> {
    pub id: Id,
    pub label: &'a str,
    pub total: &'a str,
    pub unit: &'a str,
    pub rows: &'a [StatRow],
    pub fill: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CoverCard<'a> {
    pub id: Option<Id>,
    pub name: &'a str,
    pub cover: &'a str,
    pub picture: Option<&'a str>,
    pub badge: Option<Tag<'a>>,
    pub title: &'a str,
    pub note: &'a str,
}

impl Tree {
    pub fn app_bar(&mut self) -> B<'_> {
        self.row()
            .part("app_bar")
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .named("bar")
    }

    pub fn icon_button(&mut self, part: &str, id: Id, name: &str, icon: &str) {
        self.stack().part(part).id(id).focusable().named(name);
        self.svg(&format!("{part}_icon"), icon)
            .align_self(Align::Center, Align::Center)
            .named(&format!("{name}.icon"));
        self.end();
    }

    pub fn action_button(
        &mut self,
        part: &str,
        id: Id,
        name: &str,
        icon: Option<&str>,
        label: &str,
    ) {
        self.row()
            .part(part)
            .align(Align::Center)
            .id(id)
            .focusable()
            .named(name);
        if let Some(icon) = icon {
            self.svg("button_icon", icon).named(&format!("{name}.icon"));
        }
        if !label.is_empty() {
            self.text(&format!("{part}_text"), label)
                .named(&format!("{name}.text"));
        }
        self.end();
    }

    pub fn search_box(&mut self, field: Id, go: Id, placeholder: &str, icon: &str) {
        self.row()
            .part("search")
            .align(Align::Center)
            .flex(1.0)
            .named("bar.search");
        self.field(field, placeholder)
            .keyboard(KeyboardHint::Search)
            .part("search_field")
            .flex(1.0)
            .named("bar.search.input");
        self.svg("search_icon", icon)
            .id(go)
            .focusable()
            .named("bar.search.icon");
        self.end();
    }

    pub fn nav_list(&mut self, name: &str, items: &[NavItem]) {
        self.col().part("nav_list");
        for (i, item) in items.iter().enumerate() {
            let own = format!("{name}.item.{i}");
            let row = self
                .row()
                .part("nav_item")
                .align(Align::Center)
                .id(item.id)
                .focusable()
                .selected(item.selected)
                .named(&own);
            if item.selected {
                row.default_focus();
            }
            self.svg("nav_icon", item.icon)
                .named(&format!("{own}.icon"));
            self.text("nav_text", item.label)
                .named(&format!("{own}.text"));
            self.end();
        }
        self.end();
    }

    pub fn person_row(&mut self, id: Id, name: &str, picture: Option<&str>, label: &str) {
        self.row()
            .part("person_row")
            .align(Align::Center)
            .id(id)
            .focusable()
            .named(name);
        self.picture("person_picture", picture);
        self.text("person_text", label).flex(1.0).wrap_lines(1);
        self.stack().part("person_dot");
        self.end();
        self.end();
    }

    pub fn tab_strip(&mut self, scroll: Id, tabs: &[NavItem]) {
        self.stack().part("tab_strip").named("tabs");
        self.stack()
            .part("tab_rule")
            .inset(Inset { top: None, ..PIN });
        self.end();
        self.scroll_x(scroll).part("tab_scroll").inset(PIN);
        self.row().part("tab_row");
        for (i, tab) in tabs.iter().enumerate() {
            let own = format!("tabs.{i}");
            self.row()
                .part("tab")
                .id(tab.id)
                .focusable()
                .selected(tab.selected)
                .named(&own);
            self.text("tab_text", tab.label)
                .named(&format!("{own}.text"));
            self.end();
        }
        self.end();
        self.end();
        self.end();
    }

    pub fn tag(&mut self, name: &str, tag: Tag) {
        self.row().part(tag.part).align(Align::Center).named(name);
        match tag.icon {
            Some(icon) => {
                self.svg("tag_icon", icon);
            }
            None => {
                self.stack().part(&format!("{}_dot", tag.part));
                self.end();
            }
        }
        self.text(&format!("{}_text", tag.part), tag.text)
            .named(&format!("{name}.text"));
        self.end();
    }

    pub fn section_title(&mut self, name: &str, text: &str) {
        self.col().part("section_title").named(name);
        self.text("section_title_text", text)
            .named(&format!("{name}.text"));
        self.end();
    }

    pub fn media_card(&mut self, c: &MediaCard) {
        self.media_card_with(c, None);
    }

    pub fn media_card_linked(&mut self, c: &MediaCard, by: Id) {
        self.media_card_with(c, Some(by));
    }

    fn media_card_with(&mut self, c: &MediaCard, by: Option<Id>) {
        let name = c.name;
        self.col()
            .part("card")
            .align_self(Align::Stretch, Align::Start)
            .id(c.id)
            .focusable()
            .named(name);
        self.stack()
            .part("card_media")
            .aspect(16.0 / 9.0)
            .named(&format!("{name}.thumb"));
        self.picture("card_picture", c.picture).inset(PIN);
        if c.picture.is_none() {
            self.svg("card_placeholder", c.placeholder)
                .align_self(Align::Center, Align::Stretch)
                .named(&format!("{name}.placeholder"));
        }
        self.row()
            .part("card_tags")
            .align(Align::Start)
            .justify(Justify::SpaceBetween)
            .inset(Inset {
                bottom: None,
                ..PIN
            });
        if let Some(tag) = c.left {
            self.tag(&format!("{name}.left"), tag);
        }
        if let Some(tag) = c.right {
            self.tag(&format!("{name}.right"), tag);
        }
        self.end();
        self.stack().part("card_edge").inset(PIN);
        self.end();
        self.end();
        self.row();
        self.col().part("card_text");
        self.text("card_title", c.title)
            .named(&format!("{name}.title"));
        self.row().named(&format!("{name}.by"));
        let text = self
            .text("card_by", c.by)
            .shrinks()
            .named(&format!("{name}.by.text"));
        if let Some(id) = by {
            text.id(id).focusable();
        }
        if let Some(note) = c.note {
            self.text("card_note", note).shrinks();
        }
        self.end();
        self.end();
        self.end();
        self.end();
    }

    pub fn hero(&mut self, h: &Hero) {
        let card = self
            .stack()
            .part("hero")
            .aspect(h.ratio)
            .max_h(h.max_height)
            .id(h.id)
            .focusable()
            .named("hero");
        if h.fill {
            card.flex(1.0);
        }
        self.picture("hero_picture", h.picture).inset(PIN);
        self.stack().part("hero_shade").inset(PIN);
        self.end();
        self.row()
            .part(if h.roomy {
                "hero_body"
            } else {
                "hero_body_small"
            })
            .align(Align::End)
            .justify(Justify::SpaceBetween)
            .inset(Inset { top: None, ..PIN });
        self.col().align(Align::Start).shrinks();
        self.row()
            .part("hero_flag")
            .align(Align::Center)
            .named("hero.flag");
        self.stack().part("hero_dot").named("hero.dot");
        self.end();
        self.text("hero_flag_text", h.flag).named("hero.flag.text");
        self.end();
        self.text("hero_title", h.title)
            .text_size(h.title_size)
            .named("hero.title");
        self.wrap().part("hero_meta");
        for (i, part) in h.meta.iter().enumerate() {
            self.text("hero_meta_text", part)
                .named(&format!("hero.meta.{i}"));
        }
        self.end();
        self.end();
        if let Some(label) = h.button {
            self.action_button("hero_button", h.action, "hero.action", None, label);
        }
        self.end();
        self.end();
    }

    pub fn stat_panel(&mut self, p: &StatPanel) {
        let panel = self
            .col()
            .part(if p.fill {
                "stat_panel"
            } else {
                "stat_panel_short"
            })
            .id(p.id)
            .named("stats");
        if p.fill {
            panel.flex(1.0);
        }
        self.col()
            .part("stat_head")
            .align(Align::Start)
            .named("stats.head");
        self.row().align_self(Align::Stretch, Align::Inherit);
        self.text("stat_label", p.label)
            .flex(1.0)
            .named("stats.label");
        self.end();
        self.row().part("stat_total").named("stats.total");
        self.text("stat_total_text", p.total)
            .named("stats.total.text");
        self.text("stat_unit", p.unit)
            .align_self(Align::Inherit, Align::Start)
            .named("stats.unit");
        self.end();
        self.end();
        for (i, row) in p.rows.iter().enumerate() {
            let own = format!("stats.row.{i}");
            let last = i + 1 == p.rows.len() && !p.fill;
            self.col()
                .part(if last { "stat_row_last" } else { "stat_row" })
                .named(&own);
            self.row().part("stat_line");
            self.text("stat_who", &row.label)
                .flex(1.0)
                .named(&format!("{own}.who"));
            self.text("stat_value", &row.value)
                .named(&format!("{own}.value"));
            self.end();
            if !row.note.is_empty() {
                self.text("stat_note", &row.note)
                    .named(&format!("{own}.message"));
            }
            self.end();
        }
        self.end();
    }

    pub fn cover_card(&mut self, c: &CoverCard) {
        let name = c.name;
        let card = self
            .col()
            .part("cover_card")
            .align_self(Align::Stretch, Align::Start)
            .named(name);
        if let Some(id) = c.id {
            card.id(id).focusable();
        }
        self.stack()
            .part(c.cover)
            .aspect(3.0 / 4.0)
            .named(&format!("{name}.cover"));
        if c.picture.is_some() {
            self.picture("cover_picture", c.picture).inset(PIN);
        }
        if let Some(badge) = c.badge {
            self.row()
                .part("cover_tags")
                .align(Align::Start)
                .inset(Inset {
                    bottom: None,
                    right: None,
                    ..PIN
                });
            self.tag(&format!("{name}.badge"), badge);
            self.end();
        }
        self.end();
        self.col();
        self.text("cover_title", c.title)
            .named(&format!("{name}.name"));
        self.text("cover_note", c.note)
            .named(&format!("{name}.sub"));
        self.end();
        self.end();
    }
}
