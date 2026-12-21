use glass_bench::Rect;
use glass_bench::core::flow::{
    Align, Areas, FlexStyle, GridItem, GridStyle, Item, Justify, Placement, Track, flex, grid,
    repeat,
};

fn named(name: &str, w: f32, h: f32) -> Option<Vec<(String, Rect)>> {
    let area = Rect::new(0.0, 0.0, w, h);
    match name {
        "holy-grail" => {
            let areas = Areas::parse(&["head head head", "nav main side", "foot foot foot"]);
            let names = ["head", "nav", "main", "side", "foot"];
            let items: Vec<GridItem> = names
                .iter()
                .map(|n| GridItem::new(Item::auto(0.0, 0.0), areas.placement(n).unwrap()))
                .collect();
            let style = GridStyle::new(vec![Track::Px(160.0), Track::Fr(1.0), Track::Px(120.0)])
                .rows(vec![Track::Px(64.0), Track::Fr(1.0), Track::Px(48.0)])
                .gap(8.0, 8.0);
            Some(
                names
                    .iter()
                    .map(|n| n.to_string())
                    .zip(grid(area, &style, &items))
                    .collect(),
            )
        }
        "chips" => {
            let items = vec![Item::sized(96.0, 44.0); 9];
            let style = FlexStyle::row()
                .wrap()
                .gap(12.0)
                .justify(Justify::SpaceBetween)
                .align_items(Align::Start);
            Some(
                flex(area, &style, &items)
                    .into_iter()
                    .enumerate()
                    .map(|(i, r)| (format!("chip{i}"), r))
                    .collect(),
            )
        }
        "tiles" => {
            let items = vec![GridItem::new(Item::auto(0.0, 120.0), Placement::auto()); 7];
            let cols = ((w + 16.0) / (160.0 + 16.0)).floor().max(1.0) as usize;
            let style = GridStyle::new(repeat(cols, Track::Fr(1.0))).gap(16.0, 16.0);
            Some(
                grid(area, &style, &items)
                    .into_iter()
                    .enumerate()
                    .map(|(i, r)| (format!("tile{i}"), r))
                    .collect(),
            )
        }
        _ => None,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let rest: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();
    let Some(name) = rest.first() else {
        eprintln!("usage: layout_rects <holy-grail|chips|tiles> [width height] [--json]");
        std::process::exit(2);
    };
    let num = |i: usize, d: f32| rest.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (w, h) = (num(1, 1280.0), num(2, 720.0));
    let Some(rects) = named(name, w, h) else {
        eprintln!("unknown layout {name}");
        std::process::exit(2);
    };
    if json {
        let body: Vec<String> = rects
            .iter()
            .map(|(n, r)| {
                format!(
                    "{{\"name\":\"{n}\",\"x\":{},\"y\":{},\"w\":{},\"h\":{}}}",
                    r.x, r.y, r.w, r.h
                )
            })
            .collect();
        println!(
            "{{\"layout\":\"{name}\",\"width\":{w},\"height\":{h},\"rects\":[{}]}}",
            body.join(",")
        );
    } else {
        println!("{name} {w}x{h}");
        for (n, r) in rects {
            println!(
                "{n:10} x={:8.2} y={:8.2} w={:8.2} h={:8.2}",
                r.x, r.y, r.w, r.h
            );
        }
    }
}
