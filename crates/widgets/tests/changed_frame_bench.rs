use glass_bench_widgets::{Align, Harness, Id, Look, Query, Responses, Space, Tree};
use std::time::Instant;

fn build(t: &mut Tree, wobble: f32) {
    t.col().gap(Space::Sm).pad(Space::Md).align(Align::Start);
    for i in 0..40u32 {
        t.row().gap(Space::Md).align(Align::Center);
        t.label("Row label");
        t.spacer();
        t.button(Id::new("b").index(i), "Go");
        t.slider(Id::new("s").index(i), 0.4, 0.0, 1.0, 0.1)
            .w(200.0 + wobble);
        t.end();
    }
    t.end();
}

#[test]
#[ignore]
fn changed_frame_median() {
    let mut h = Harness::new(Look::cinema(), 1280.0, 720.0);
    let mut medians = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        for k in 0..100 {
            let w = (k % 2) as f32 * 3.0;
            h.step(1.0 / 60.0, &mut |t: &mut Tree, _: &Responses, _: &Query| {
                build(t, w)
            });
        }
        medians.push(start.elapsed().as_secs_f64() * 1e6 / 100.0);
    }
    medians.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "changed frame median {:.1} us of {:.0} us frame period",
        medians[10],
        1e6 / 60.0
    );
}
