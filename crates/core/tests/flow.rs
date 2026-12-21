use glass_bench_core::Rect;
use glass_bench_core::flow::*;

fn close(a: Rect, x: f32, y: f32, w: f32, h: f32) {
    let ok = (a.x - x).abs() < 1e-3
        && (a.y - y).abs() < 1e-3
        && (a.w - w).abs() < 1e-3
        && (a.h - h).abs() < 1e-3;
    assert!(ok, "{a:?} != ({x},{y},{w},{h})");
}

fn area() -> Rect {
    Rect::new(10.0, 20.0, 300.0, 100.0)
}

fn fixed(w: f32, h: f32) -> Item {
    Item::sized(w, h)
}

fn feature_test(f: Feature) {
    match f {
        Feature::FlexDirection => {
            let r = flex(
                area(),
                &FlexStyle::row().direction(Direction::RowReverse),
                &[fixed(50.0, 10.0), fixed(50.0, 10.0)],
            );
            close(r[0], 260.0, 20.0, 50.0, 10.0);
            close(r[1], 210.0, 20.0, 50.0, 10.0);
            let c = flex(
                area(),
                &FlexStyle::column().align_items(Align::Start),
                &[fixed(50.0, 10.0), fixed(50.0, 10.0)],
            );
            close(c[1], 10.0, 30.0, 50.0, 10.0);
        }
        Feature::FlexWrap => {
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 20.0),
                &FlexStyle::row().wrap().align_items(Align::Start),
                &[fixed(60.0, 10.0), fixed(60.0, 10.0), fixed(30.0, 10.0)],
            );
            close(r[1], 0.0, 10.0, 60.0, 10.0);
            close(r[2], 60.0, 10.0, 30.0, 10.0);
        }
        Feature::FlexGrow => {
            let r = flex(
                Rect::new(0.0, 0.0, 300.0, 40.0),
                &FlexStyle::row(),
                &[fixed(50.0, 10.0).grow(1.0), fixed(50.0, 10.0).grow(2.0)],
            );
            close(r[0], 0.0, 0.0, 50.0 + 200.0 / 3.0, 10.0);
            close(r[1], 50.0 + 200.0 / 3.0, 0.0, 50.0 + 400.0 / 3.0, 10.0);
        }
        Feature::FlexShrink => {
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 40.0),
                &FlexStyle::row(),
                &[fixed(100.0, 10.0), fixed(100.0, 10.0).shrink(0.0)],
            );
            close(r[0], 0.0, 0.0, 0.0, 10.0);
            close(r[1], 0.0, 0.0, 100.0, 10.0);
            let r = flex(
                Rect::new(0.0, 0.0, 150.0, 40.0),
                &FlexStyle::row(),
                &[fixed(100.0, 10.0), fixed(100.0, 10.0)],
            );
            close(r[0], 0.0, 0.0, 75.0, 10.0);
        }
        Feature::FlexBasis => {
            let r = flex(
                Rect::new(0.0, 0.0, 200.0, 40.0),
                &FlexStyle::row().align_items(Align::Start),
                &[Item::auto(30.0, 10.0).width(Dim::Percent(0.25)).grow(1.0)],
            );
            close(r[0], 0.0, 0.0, 200.0, 10.0);
            let r = flex(
                Rect::new(0.0, 0.0, 200.0, 40.0),
                &FlexStyle::row().align_items(Align::Start),
                &[Item::auto(30.0, 10.0), Item::auto(70.0, 10.0)],
            );
            close(r[1], 30.0, 0.0, 70.0, 10.0);
        }
        Feature::FlexGap => {
            let r = flex(
                Rect::new(0.0, 0.0, 300.0, 40.0),
                &FlexStyle::row().gap(8.0),
                &[fixed(50.0, 10.0), fixed(50.0, 10.0)],
            );
            close(r[1], 58.0, 0.0, 50.0, 10.0);
        }
        Feature::JustifyContent => {
            let base = [fixed(40.0, 10.0), fixed(40.0, 10.0), fixed(40.0, 10.0)];
            let at = |j| {
                flex(
                    Rect::new(0.0, 0.0, 180.0, 20.0),
                    &FlexStyle::row().justify(j),
                    &base,
                )
            };
            close(at(Justify::End)[0], 60.0, 0.0, 40.0, 10.0);
            close(at(Justify::Center)[0], 30.0, 0.0, 40.0, 10.0);
            close(at(Justify::SpaceBetween)[1], 70.0, 0.0, 40.0, 10.0);
            close(at(Justify::SpaceAround)[0], 10.0, 0.0, 40.0, 10.0);
            close(at(Justify::SpaceEvenly)[0], 15.0, 0.0, 40.0, 10.0);
        }
        Feature::AlignItems => {
            let at = |a| {
                flex(
                    Rect::new(0.0, 0.0, 100.0, 50.0),
                    &FlexStyle::row().align_items(a),
                    &[Item::auto(20.0, 10.0)],
                )
            };
            close(at(Align::Start)[0], 0.0, 0.0, 20.0, 10.0);
            close(at(Align::Center)[0], 0.0, 20.0, 20.0, 10.0);
            close(at(Align::End)[0], 0.0, 40.0, 20.0, 10.0);
            close(at(Align::Stretch)[0], 0.0, 0.0, 20.0, 50.0);
        }
        Feature::AlignSelf => {
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 50.0),
                &FlexStyle::row().align_items(Align::Start),
                &[Item::auto(20.0, 10.0).align_self(Align::End)],
            );
            close(r[0], 0.0, 40.0, 20.0, 10.0);
        }
        Feature::AlignContent => {
            let items = [fixed(60.0, 10.0), fixed(60.0, 10.0)];
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &FlexStyle::row().wrap().align_items(Align::Start),
                &items,
            );
            close(r[1], 0.0, 50.0, 60.0, 10.0);
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &FlexStyle::row()
                    .wrap()
                    .align_items(Align::Start)
                    .align_content(Justify::SpaceBetween),
                &items,
            );
            close(r[0], 0.0, 0.0, 60.0, 10.0);
            close(r[1], 0.0, 90.0, 60.0, 10.0);
        }
        Feature::Order => {
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 20.0),
                &FlexStyle::row(),
                &[fixed(10.0, 5.0).order(1), fixed(20.0, 5.0)],
            );
            close(r[0], 20.0, 0.0, 10.0, 5.0);
            close(r[1], 0.0, 0.0, 20.0, 5.0);
        }
        Feature::Margins => {
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 40.0),
                &FlexStyle::row().align_items(Align::Start),
                &[
                    fixed(20.0, 10.0).margin(Edges::xy(5.0, 3.0)),
                    fixed(20.0, 10.0),
                ],
            );
            close(r[0], 5.0, 3.0, 20.0, 10.0);
            close(r[1], 30.0, 0.0, 20.0, 10.0);
        }
        Feature::MinMax => {
            let r = flex(
                Rect::new(0.0, 0.0, 300.0, 40.0),
                &FlexStyle::row(),
                &[
                    fixed(50.0, 10.0).grow(1.0).max(80.0, 100.0),
                    fixed(50.0, 10.0).grow(1.0),
                ],
            );
            close(r[0], 0.0, 0.0, 80.0, 10.0);
            close(r[1], 80.0, 0.0, 220.0, 10.0);
            let r = flex(
                Rect::new(0.0, 0.0, 100.0, 40.0),
                &FlexStyle::row(),
                &[fixed(100.0, 10.0).min(70.0, 0.0), fixed(100.0, 10.0)],
            );
            close(r[0], 0.0, 0.0, 70.0, 10.0);
            close(r[1], 70.0, 0.0, 30.0, 10.0);
        }
        Feature::AspectRatio => {
            let r = flex(
                Rect::new(0.0, 0.0, 160.0, 100.0),
                &FlexStyle::row().align_items(Align::Start),
                &[Item::sized(160.0, 0.0).height(Dim::Auto).aspect(16.0 / 9.0)],
            );
            close(r[0], 0.0, 0.0, 160.0, 90.0);
        }
        Feature::PercentSizes => {
            let r = flex(
                Rect::new(0.0, 0.0, 200.0, 100.0),
                &FlexStyle::row().align_items(Align::Start),
                &[Item::auto(0.0, 0.0)
                    .width(Dim::Percent(0.25))
                    .height(Dim::Percent(0.5))],
            );
            close(r[0], 0.0, 0.0, 50.0, 50.0);
        }
        Feature::AbsolutePositioning => {
            let inset = Inset {
                right: Some(10.0),
                bottom: Some(5.0),
                ..Inset::default()
            };
            let r = flex(
                Rect::new(0.0, 0.0, 200.0, 100.0),
                &FlexStyle::row(),
                &[fixed(30.0, 20.0).absolute(inset), fixed(40.0, 10.0)],
            );
            close(r[0], 160.0, 75.0, 30.0, 20.0);
            close(r[1], 0.0, 0.0, 40.0, 10.0);
        }
        Feature::GridTracks => {
            let g = grid(
                Rect::new(0.0, 0.0, 300.0, 40.0),
                &GridStyle::new(vec![Track::Px(60.0), Track::Fr(1.0), Track::Fr(2.0)]),
                &[
                    GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
                ],
            );
            close(g[0], 0.0, 0.0, 60.0, 40.0);
            close(g[1], 60.0, 0.0, 80.0, 40.0);
            close(g[2], 140.0, 0.0, 160.0, 40.0);
        }
        Feature::GridAutoAndMinMax => {
            let g = grid(
                Rect::new(0.0, 0.0, 300.0, 40.0),
                &GridStyle::new(vec![
                    Track::Auto,
                    Track::MinMax(100.0, 150.0),
                    Track::Fr(1.0),
                ]),
                &[
                    GridItem::new(Item::auto(50.0, 10.0), Placement::auto()),
                    GridItem::new(Item::auto(200.0, 10.0), Placement::auto()),
                    GridItem::new(Item::auto(10.0, 10.0), Placement::auto()),
                ],
            );
            close(g[0], 0.0, 0.0, 50.0, 40.0);
            close(g[1], 50.0, 0.0, 150.0, 40.0);
            close(g[2], 200.0, 0.0, 100.0, 40.0);
        }
        Feature::GridRepeat => {
            assert_eq!(repeat(3, Track::Fr(1.0)).len(), 3);
            let g = grid(
                Rect::new(0.0, 0.0, 90.0, 20.0),
                &GridStyle::new(repeat(3, Track::Fr(1.0))),
                &[
                    GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
                ],
            );
            close(g[2], 60.0, 0.0, 30.0, 20.0);
        }
        Feature::GridSpans => {
            let g = grid(
                Rect::new(0.0, 0.0, 300.0, 100.0),
                &GridStyle::new(repeat(3, Track::Fr(1.0)))
                    .rows(vec![Track::Px(40.0), Track::Fr(1.0)]),
                &[
                    GridItem::new(Item::auto(0.0, 0.0), Placement::at(0, 0).span(2, 1)),
                    GridItem::new(Item::auto(0.0, 0.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 0.0), Placement::auto().span(1, 1)),
                ],
            );
            close(g[0], 0.0, 0.0, 200.0, 40.0);
            close(g[1], 200.0, 0.0, 100.0, 40.0);
            close(g[2], 0.0, 40.0, 100.0, 60.0);
        }
        Feature::GridNamedAreas => {
            let a = Areas::parse(&["head head", "nav main"]);
            assert_eq!(a.placement("head"), Some(Placement::at(0, 0).span(2, 1)));
            let g = grid(
                Rect::new(0.0, 0.0, 200.0, 100.0),
                &GridStyle::new(vec![Track::Px(50.0), Track::Fr(1.0)])
                    .rows(vec![Track::Px(20.0), Track::Fr(1.0)]),
                &[
                    GridItem::new(Item::auto(0.0, 0.0), a.placement("head").unwrap()),
                    GridItem::new(Item::auto(0.0, 0.0), a.placement("nav").unwrap()),
                    GridItem::new(Item::auto(0.0, 0.0), a.placement("main").unwrap()),
                ],
            );
            close(g[0], 0.0, 0.0, 200.0, 20.0);
            close(g[1], 0.0, 20.0, 50.0, 80.0);
            close(g[2], 50.0, 20.0, 150.0, 80.0);
        }
        Feature::GridAutoPlacement => {
            let items = [
                GridItem::new(Item::auto(0.0, 10.0), Placement::auto().span(2, 1)),
                GridItem::new(Item::auto(0.0, 10.0), Placement::auto().span(2, 1)),
                GridItem::new(Item::auto(0.0, 10.0), Placement::auto()),
            ];
            let g = grid(
                Rect::new(0.0, 0.0, 300.0, 20.0),
                &GridStyle::new(repeat(3, Track::Fr(1.0))).auto_row(Track::Px(10.0)),
                &items,
            );
            close(g[0], 0.0, 0.0, 200.0, 10.0);
            close(g[1], 0.0, 10.0, 200.0, 10.0);
            close(g[2], 200.0, 10.0, 100.0, 10.0);
        }
        Feature::GridGap => {
            let g = grid(
                Rect::new(0.0, 0.0, 110.0, 50.0),
                &GridStyle::new(repeat(2, Track::Fr(1.0)))
                    .rows(repeat(2, Track::Fr(1.0)))
                    .gap(10.0, 10.0),
                &[
                    GridItem::new(Item::auto(0.0, 0.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 0.0), Placement::auto()),
                    GridItem::new(Item::auto(0.0, 0.0), Placement::auto()),
                ],
            );
            close(g[1], 60.0, 0.0, 50.0, 20.0);
            close(g[2], 0.0, 30.0, 50.0, 20.0);
        }
        Feature::GridCellAlignment => {
            let g = grid(
                Rect::new(0.0, 0.0, 100.0, 100.0),
                &GridStyle::new(vec![Track::Fr(1.0)])
                    .rows(vec![Track::Fr(1.0)])
                    .justify_items(Align::Center)
                    .align_items(Align::End),
                &[GridItem::new(Item::auto(20.0, 10.0), Placement::auto())],
            );
            close(g[0], 40.0, 90.0, 20.0, 10.0);
        }
        Feature::ContentSize => {
            let items = [Item::auto(30.0, 10.0), Item::auto(20.0, 40.0)];
            let row = content_size(&FlexStyle::row().gap(5.0), &items, None);
            assert_eq!(row, (55.0, 40.0));
            let col = content_size(&FlexStyle::column().gap(5.0), &items, None);
            assert_eq!(col, (30.0, 55.0));
            let sized = content_size(&FlexStyle::row().gap(5.0), &items, Some(200.0));
            assert_eq!(sized, (200.0, 40.0));
            let grown = [Item::auto(0.0, 10.0).grow(1.0), Item::auto(20.0, 40.0)];
            let filled = flex_fit(
                Area {
                    x: 0.0,
                    y: 0.0,
                    w: Some(200.0),
                    h: None,
                },
                &FlexStyle::row(),
                &grown,
            );
            assert_eq!(filled.1, (200.0, 40.0));
            close(filled.0[0], 0.0, 0.0, 180.0, 40.0);
        }
    }
}

#[test]
fn every_layout_feature_has_a_test() {
    for f in Feature::ALL {
        feature_test(*f);
    }
}

#[test]
fn wrapped_row_space_between_spreads_each_line() {
    let r = flex(
        Rect::new(0.0, 0.0, 100.0, 20.0),
        &FlexStyle::row()
            .wrap()
            .justify(Justify::SpaceBetween)
            .align_items(Align::Start),
        &[
            fixed(30.0, 10.0),
            fixed(30.0, 10.0),
            fixed(30.0, 10.0),
            fixed(30.0, 10.0),
        ],
    );
    close(r[0], 0.0, 0.0, 30.0, 10.0);
    close(r[1], 35.0, 0.0, 30.0, 10.0);
    close(r[2], 70.0, 0.0, 30.0, 10.0);
    close(r[3], 0.0, 10.0, 30.0, 10.0);
}

#[test]
fn three_column_grid_with_fr_track_and_spanning_cell() {
    let g = grid(
        Rect::new(0.0, 0.0, 320.0, 78.0),
        &GridStyle::new(vec![Track::Px(80.0), Track::Fr(1.0), Track::Fr(1.0)]).gap(8.0, 8.0),
        &[
            GridItem::new(Item::auto(0.0, 40.0), Placement::auto().span(3, 1)),
            GridItem::new(Item::auto(0.0, 30.0), Placement::auto()),
            GridItem::new(Item::auto(0.0, 30.0), Placement::auto()),
            GridItem::new(Item::auto(0.0, 30.0), Placement::auto()),
        ],
    );
    close(g[0], 0.0, 0.0, 320.0, 40.0);
    close(g[1], 0.0, 48.0, 80.0, 30.0);
    close(g[2], 88.0, 48.0, 112.0, 30.0);
    close(g[3], 208.0, 48.0, 112.0, 30.0);
}

#[test]
fn same_input_gives_identical_rects() {
    let style = FlexStyle::row()
        .wrap()
        .gap(7.0)
        .justify(Justify::SpaceEvenly);
    let items: Vec<Item> = (0..40)
        .map(|i| Item::auto(13.0 + i as f32 * 1.7, 9.0).grow((i % 3) as f32))
        .collect();
    let a = flex(Rect::new(0.0, 0.0, 333.3, 500.0), &style, &items);
    let b = flex(Rect::new(0.0, 0.0, 333.3, 500.0), &style, &items);
    assert_eq!(a, b);
    assert_eq!(a[0].w, 13.0);
}

#[test]
fn reversing_input_with_explicit_order_gives_the_same_rects() {
    let style = FlexStyle::row().gap(5.0).align_items(Align::Start);
    let forward: Vec<Item> = (0..6)
        .map(|i| Item::sized(10.0 + i as f32, 8.0).order(i as i16))
        .collect();
    let mut backward = forward.clone();
    backward.reverse();
    let a = flex(Rect::new(0.0, 0.0, 400.0, 50.0), &style, &forward);
    let mut b = flex(Rect::new(0.0, 0.0, 400.0, 50.0), &style, &backward);
    b.reverse();
    assert_eq!(a, b);
}

#[test]
fn memo_solves_once_per_distinct_input() {
    let mut memo: Memo<(Rect, usize), Vec<Rect>> = Memo::default();
    let mut runs = 0;
    let mut solve = |key: &(Rect, usize)| {
        runs += 1;
        flex(
            key.0,
            &FlexStyle::row().gap(4.0),
            &vec![Item::auto(0.0, 0.0).grow(1.0); key.1],
        )
    };
    let a = memo.get((area(), 2), &mut solve).clone();
    let b = memo.get((area(), 2), &mut solve).clone();
    assert_eq!(a, b);
    assert_eq!(memo.get((area(), 3), &mut solve).len(), 3);
    assert_eq!(runs, 2);
}
