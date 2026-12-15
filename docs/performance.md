# Render performance

Status: step 1 (baseline) done, steps 2 to 4 not started. Nothing in the renderer was changed except additive counters.

## Target

60 fps on a low end TV class core of about 1 GHz: 1e9 / 60 = 16.7 million cycles per frame for the whole app. The 2.0 ms desktop frame (500 fps) is only the safety margin.

Reference devices, in the order they decide things:

- Pi 2 (Cortex-A7, about 900 MHz, in order, armv7 hard float, VideoCore IV): the CPU floor. The VC4 Mesa driver on the Pi 2 and Pi 3 exposes GLES 2.0 only and wgpu's GL backend needs GLES 3.0, so the full wgpu path is expected not to start there. This is from the driver's published capabilities and has not been checked on a board. If it holds, the Pi 2 gets the CPU only bench (`--cpu-only`, the whole frame up to the final command list, run on the wgpu noop backend) and its cycle count is the proof. The GPU half is marked not measured there.
- Pi 4 (Cortex-A72, about 1.5 GHz, V3D 4.2, GLES 3.1 and Vulkan 1.2 through Mesa): the full pipeline low end device, where the Low tier must hold 60 fps end to end.
- The 4K TV (webOS, 32 bit ARM soft float userland, Mali GLES 3.2): the real target, measured by the supervisor.
- The Pi 5 is the app dev board and is never touched by this work.

## What is proven and what is a proxy

Proven on a real low end device: nothing yet. No board or TV has run the bench.

Proxies used so far:

- Instruction counts from callgrind on the x86_64 desktop (deterministic, load independent). They are instructions, not cycles. Cycles on a 1 GHz in order core are higher than instructions by an IPC factor that is not known yet.
- Wall and thread CPU time on three real GPU stacks: Apple M1 Pro (Metal), RTX 2060 (Vulkan, Windows) and one RTX PRO 6000 (GPU 1 on this desktop, shared, short run, no Xid seen). These are fast cores and fast GPUs: they say what the work is, not what the TV pays.

Calibration method (to run once board numbers exist): for each board run `--cpu-only` under `perf stat -e cycles,instructions` (or read the cycle counter) for the same scene, size and tier as the callgrind run, and take cycles on the board divided by instructions counted on the desktop. That ratio, per board, converts every later desktop instruction count into a cycle estimate on that board. The ratio is taken from the boards, not guessed. A change that lowers desktop milliseconds but raises instructions or counted GPU work is not an improvement.

## How to run

Desktop, real GPU:

```
scripts/bench-frames.sh --sizes 1280x720,1920x1080,3840x2160 --frames 60 --warm 10
```

Options: `--scenes a,b`, `--sizes WxH,...`, `--tiers low,medium,high`, `--glass on,off`, `--frames N`, `--warm N`, `--no-gpu` (skip the timestamp pass), `--noop` (wgpu noop backend, no GPU, counted work and CPU only).

Instruction counts per frame (callgrind, difference of a 2 frame and a 12 frame run so start up cancels):

```
SIZES=1280x720 scripts/instr-frames.sh
```

Counted work gate, no GPU needed:

```
cargo run --release -p glass_bench --example frame_bench -- --noop --check --no-gpu
cargo run --release -p glass_bench --example frame_bench -- --noop --write-baseline scripts/frame-baseline.txt --no-gpu
```

`--check` fails when any counted value (draws, passes, instances, pipeline and bind group sets, bytes uploaded, buffers and bind groups created, target bytes, sampled bytes, overdraw, allocations) is above `scripts/frame-baseline.txt`. The baseline file must change in the same commit as any increase. CI runs the check on the noop backend, so it covers counted work only. GPU time cannot run on a hosted runner. The CPU time gate (`--spread FRACTION`) is off in CI until the A/A spread is measured on the boards.

Cross builds (all self contained, one binary, no network, a table on stdout):

```
cargo build --release --target aarch64-unknown-linux-gnu -p glass_bench --example frame_bench
cargo build --release --target armv7-unknown-linux-gnueabi -p glass_bench --example frame_bench
```

with `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc` and `CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_LINKER=arm-linux-gnueabi-gcc` (the soft float TV target, same linker as the app's webOS build). Both built here. The hard float Pi 2 target `armv7-unknown-linux-gnueabihf` needs `arm-linux-gnueabihf-gcc`, which is not installed on this desktop. A static musl hard float binary was built instead (`armv7-unknown-linux-musleabihf`, `RUSTFLAGS="-C link-self-contained=yes -L <dir with an empty libdl.a>"`, linker `rust-lld`).

On a board:

```
scripts/run-bench-on-board.sh <host> <binary> --cpu-only --scenes card_grid --sizes 1920x1080 --tiers low --glass off --frames 300
scripts/run-bench-on-board.sh <host> <binary> --frames 60 --warm 10
```

The script copies the binary, prints cpuinfo, the cpufreq governor and frequency, temperature and `vcgencmd get_throttled` before and after, runs the bench and deletes the binary. A throttled or powersave board shows in the report.

Not done yet: a scene with a video hole for the TV acceptance test, and the render scale review of the app side Render scale setting (UI at 1080p scaled by the 4K panel). `Renderer::render_scale` exists in the render crate; the benches below run at render scale 1.0.

## Baseline

Scenes are in `crates/glass_bench/examples/common/bench_scenes.rs`: card_grid (18 cards, one focused), settings, long_list, dialog (dialog over a blurred backdrop), text_heavy, toasts, anim_cards (32 moving cards with shine and focus). Quality tiers as defined in `crates/render/src/renderer.rs`: Low blur divisor 16 with 1 blur pass, Medium divisor 8 with 1 pass, High divisor 4 with 2 passes. All tiers keep shadows, glows, and analytic AA. Glass off turns the backdrop blur off for the run.

Milliseconds below are p50 over 60 frames with a fixed scene clock. cpu is thread CPU time for scene build plus render (encode and submit), gpu is the summed pass timestamps, total is cpu plus gpu, share is of 2.0 ms. Full per scene, per tier tables for all three sizes and the percentiles are printed by the bench; the rows here are the ones that decide the plan.

### Real GPUs, 1920x1080, glass on

| scene | tier | device | cpu ms | gpu ms | total | fps | share of 2.0 ms |
|---|---|---|---|---|---|---|---|
| card_grid | low | M1 Pro Metal | 0.288 | 3.619 | 3.906 | 256 | 195% |
| card_grid | high | M1 Pro Metal | 0.321 | 4.112 | 4.433 | 226 | 222% |
| settings | low | M1 Pro Metal | 0.086 | 0.524 | 0.611 | 1638 | 31% |
| long_list | low | M1 Pro Metal | 0.180 | 0.705 | 0.884 | 1131 | 44% |
| dialog | low | M1 Pro Metal | 0.179 | 2.952 | 3.131 | 319 | 157% |
| dialog | high | M1 Pro Metal | 1.018 | 3.623 | 4.641 | 215 | 232% |
| text_heavy | low | M1 Pro Metal | 0.183 | 0.454 | 0.638 | 1569 | 32% |
| toasts | low | M1 Pro Metal | 0.187 | 2.734 | 2.920 | 342 | 146% |
| anim_cards | low | M1 Pro Metal | 3.114 | 5.211 | 8.325 | 120 | 416% |
| anim_cards | high | M1 Pro Metal | 3.420 | 6.136 | 9.555 | 105 | 478% |
| card_grid | low | RTX 2060 Vulkan | 0.570 | 0.473 | 1.043 | 959 | 52% |
| card_grid | high | RTX 2060 Vulkan | 0.599 | 0.422 | 1.021 | 980 | 51% |
| settings | low | RTX 2060 Vulkan | 0.201 | 0.125 | 0.325 | 3074 | 16% |
| long_list | low | RTX 2060 Vulkan | 0.381 | 0.156 | 0.537 | 1864 | 27% |
| dialog | low | RTX 2060 Vulkan | 0.288 | 0.225 | 0.513 | 1951 | 26% |
| text_heavy | low | RTX 2060 Vulkan | 0.426 | 0.114 | 0.540 | 1853 | 27% |
| toasts | low | RTX 2060 Vulkan | 0.314 | 0.167 | 0.481 | 2077 | 24% |
| anim_cards | low | RTX 2060 Vulkan | 5.087 | 2.186 | 7.273 | 138 | 364% |
| anim_cards | high | RTX 2060 Vulkan | 5.131 | 1.789 | 6.919 | 145 | 346% |
| card_grid | low | RTX PRO 6000 Vulkan (GPU 1) | 0.246 | 0.062 | 0.308 | 3242 | 15% |
| card_grid | high | RTX PRO 6000 Vulkan (GPU 1) | 0.259 | 0.069 | 0.327 | 3058 | 16% |
| dialog | low | RTX PRO 6000 Vulkan (GPU 1) | 0.107 | 0.046 | 0.153 | 6539 | 8% |

### Real GPUs, 3840x2160 (the TV panel size), glass on, Low tier

| scene | M1 Pro total ms | RTX 2060 total ms |
|---|---|---|
| card_grid | 16.103 | 2.044 |
| settings | 2.045 | 0.712 |
| long_list | 2.763 | 1.043 |
| dialog | 13.791 | 1.099 |
| text_heavy | 1.883 | 0.874 |
| toasts | 12.972 | 0.884 |
| anim_cards | 24.265 | 9.762 |

### CPU only: instructions per frame, 1280x720

Callgrind on x86_64, scene build plus render on the noop backend, per frame. Same numbers at 1920x1080 except where noted by the counted work table. 16.7 M cycles is the budget per frame at 1 GHz and 60 fps; at an assumed IPC of 1.0 (an assumption only until a board is measured) instructions equal cycles.

| scene | tier | glass | instructions per frame | share of 16.7 M at IPC 1.0 |
|---|---|---|---|---|
| card_grid | low | on | 1,061,270 | 6.4% |
| card_grid | low | off | 849,051 | 5.1% |
| card_grid | high | on | 1,141,531 | 6.8% |
| settings | low | any | 297,646 | 1.8% |
| long_list | low | any | 1,010,798 | 6.1% |
| dialog | low | on | 361,666 | 2.2% |
| dialog | high | on | 423,486 | 2.5% |
| text_heavy | low | any | 2,149,366 | 12.9% |
| toasts | low | on | 448,812 | 2.7% |
| anim_cards | low | on | 15,070,354 | 90.2% |
| anim_cards | low | off | 14,830,515 | 88.8% |

Each of these is a steady state frame with the glyph atlas warm. anim_cards is the outlier: its callgrind profile over 6 frames is 27% in the glyph rasteriser line_to, 9% in its rasterize closure, and the rest in outline loading and atlas allocation. The animated scene re-rasterises glyphs because moving and scaled cards change the glyph size every frame. That is the first thing for step 2.

Percentile CPU time on this desktop for the same scenes (thread CPU clock, render path only) is 0.065 ms for card_grid at Low on the noop backend and about 0.46 ms with a real Vulkan driver (llvmpipe) because command recording is included. These are not cycle counts and are not used for the target.

### Counted work, 1280x720, card_grid, per frame

| tier | glass | draws | passes | blur passes | pipeline sets | bind group sets | bytes uploaded | target bytes written | texture bytes sampled | overdraw | buffers created | bind groups created | allocations (render) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| low | on | 113 | 8 | 6 | 90 | 174 | 11,136 | 8,582,400 | 7,176,768 | 7.91 | 6 | 6 | 654 |
| high | on | 113 | 10 | 8 | 92 | 176 | 11,168 | 9,907,200 | 12,720,768 | 7.91 | 8 | 8 | 752 |
| low | off | 111 | 1 | 0 | 82 | 164 | 10,936 | 3,686,400 | 2,075,684 | 7.84 | 0 | 0 | 365 |

Overdraw is quad area (with the shader's padding) over target pixels. The full set for 7 scenes, Low and High, glass on and off is `scripts/frame-baseline.txt`, which is also the regression gate input.

## Fixes kept (steps A to C)

Callgrind is exact for a fixed binary: two runs of the same build gave 14,828,563 and 14,828,597 instructions per frame for anim_cards (spread 34, 0.0002%). Every change below is far outside that. Instructions are per frame at 1280x720, glass on unless noted, render scale 1.0.

| change | scene | before | after |
|---|---|---|---|
| text scale snapped to a ladder of half pixel steps across the string width (`ladder_scale` in `crates/render/src/text.rs`), so moving and scaled cards reuse cached glyphs | anim_cards Low | 15,070,354 | 6,509,044 |
| same | anim_cards High | 15,093,951 | 6,902,632 |
| Low tier drops blur, shadow and glow (profile flags, applied once in `build_batches`, under every Painter call) | card_grid Low | 1,061,270 | 843,003 |
| same | dialog Low | 361,666 | 155,526 |
| same | toasts Low | 448,812 | 243,609 |
| backdrop blur only for the blurred rect plus kernel margin (scissor on every blur pass), and no blur at all when no draw samples it | dialog High, target bytes written | 9,907,200 | 8,263,360 |

anim_cards Low is now 39% of a 16.7 M cycle frame at IPC 1.0 (6,509,044 / 16,700,000), down from 90%. It is still the largest scene. What remains is first use glyph rasterisation at each ladder step, then atlas allocation (9%) and the rasteriser (21%) in the profile.

The stills gate: A/A pixel diff between two runs of the old build is 0 on every gallery still (the renderer is deterministic), so the derived tolerance for unchanged scenes is 0. The new build differs from the old only where text is drawn at a scale other than 1 (scroll and settings parts, cinema and daylight, plus the two main gallery stills): max channel difference 224 on the scroll still, in at most 0.3% of pixels, all glyph edges. The golden showcase and the pinned SDR hash were re-blessed for that reason. The ladder step is half a pixel of error across the string width at most (steps of 1/(2 x width) in scale), the coarsest step that keeps the golden showcase close: the golden spread against the old image is max channel 65, 0.29% bad pixels, so the golden was re-blessed rather than loosened. This is a sub pixel glyph shift, not a layout change. Stills were read at 1280x720 and 390x844 and text and layout were intact; the 1920x1080 and 412x900 stills were produced and diffed with the same result but not all read.

Low now costs, counted at 1280x720 (card_grid, glass on): passes 1 (High 10), blur passes 0 (High 8), draws 93 (High 113), render target bytes 3.7 M (High 7.8 M), texture bytes sampled 1.5 M (High 3.4 M), render path allocations 394 (High 771), overdraw 4.8 (High 6.3). The fallback for a blurred backdrop at Low is no quad at all in the painter; the tinted fill that follows the blur in `glass` still draws. The widget layer's ladder (tinted fill for backdrop blur, shadow and glow dropped) is therefore what Low does underneath. Gradient to first colour and noise dropped are the widget layer's expansion and are not done here.

The overdraw number in the counted tables changed definition: it is now clipped to the target, because a full screen scrim written as a 20000 pixel square counted 437 times in the dialog scene. Compare overdraw only within the new baseline file.

## Not done yet

- Cutting overdraw on the 4K card grid beyond Low dropping shadows, and the render scale review.
- A shared counting allocator test util: the widget branch has none, so the counter lives in `frame_bench` only.
- The Pi 2 binary is a static musl hard float build (`armv7-unknown-linux-musleabihf`), used for the CPU only bench because no hard float glibc cross compiler is installed. Kept on purpose.

## Blur reuse and the after tables

The blurred backdrop is cached under a key made of every draw item before the snapshot, the blurred rect, the blur passes, the divisor and the shadow and glow flags. A frame with the same key skips the whole blur chain. A moving backdrop changes the key and re-blurs. Test: `blur_is_reused_while_the_backdrop_is_unchanged_and_redone_when_it_moves` in `crates/render/tests/quality_flags.rs` (frame 1 runs 8 blur passes, frame 2 runs 0, a moved backdrop runs 8 again). In the counted baseline the dialog and card grid at High go from 8 blur passes to 0 in steady state; the cold frame still runs 10 passes and is recorded as `cold_passes`, `cold_target_bytes` and `cold_sampled_bytes` in `scripts/frame-baseline.txt`. A video layer disables the cache.

The toast width fix (issue 2429, `crates/ui/src/toast.rs`): a toast is capped at half the stack width (at least 420 or the whole width if narrower) so long text wraps at the same point the painter breaks it.

Times below are p50 ms, cpu plus gpu total, before (the step 1 build) then after (this build), glass on, render scale 1.0 (the UI is drawn at the panel size; the TV runs it at 1080p).

| scene | size | tier | M1 Pro | RTX 2060 |
|---|---|---|---|---|
| card_grid | 1920x1080 | low | 3.906 to 1.184 | 1.043 to 0.642 |
| card_grid | 1920x1080 | high | 4.433 to 1.760 | 1.021 to 0.696 |
| card_grid | 3840x2160 | low | 16.103 to 3.990 | 2.044 to 1.293 |
| card_grid | 3840x2160 | high | 19.636 to 6.377 | 1.988 to 1.568 |
| dialog | 1920x1080 | low | 3.131 to 0.780 | 0.513 to 0.313 |
| dialog | 1920x1080 | high | 4.641 to 1.167 | 0.573 to 0.349 |
| dialog | 3840x2160 | low | 13.791 to 2.622 | 1.099 to 0.782 |
| toasts | 1920x1080 | low | 2.920 to 0.563 | 0.481 to 0.275 |
| toasts | 1920x1080 | high | 3.659 to 0.948 | 0.543 to 0.325 |
| toasts | 3840x2160 | low | 12.972 to 1.772 | 0.884 to 0.622 |
| anim_cards | 1920x1080 | low | 8.325 to 2.209 | 7.273 to 1.959 |
| anim_cards | 1920x1080 | high | 9.555 to 3.387 | 6.919 to 2.643 |
| anim_cards | 3840x2160 | low | 24.265 to 7.447 | 9.762 to 6.533 |
| anim_cards | 3840x2160 | high | 28.052 to 11.891 | 9.951 to 5.875 |
| settings, long_list, text_heavy | all | low, high | unchanged within 0.05 ms | unchanged within 0.06 ms |

No scene got slower on either device beyond the run to run noise of the unchanged scenes (about 0.01 to 0.06 ms on text_heavy at 4K on the RTX 2060, which is the largest unchanged scene drift seen; this machine has a miner running, and the A/A spread of wall time was not measured, so milliseconds here are indicative and the instruction and counted numbers are the proof).

The same builds with these changes run on the M1 Pro and compile under the macOS toolchain (`cargo build --release` of the example and `cargo check` of render and ui on the Mac). Clippy with all features on the Mac's older toolchain reports two needless range loop lints in `crates/render/src/dovi.rs` that this work did not touch and that the project toolchain here does not report.

Instructions per frame, 1280x720, glass on (callgrind), and what each share of the 16.7 M budget is at IPC 1.0:

| scene | Low | share | High | share |
|---|---|---|---|---|
| card_grid | 847,275 | 5.1% | 924,655 | 5.5% |
| settings | 306,356 | 1.8% | 310,504 | 1.9% |
| long_list | 1,075,037 | 6.4% | 1,077,319 | 6.5% |
| dialog | 155,934 | 0.9% | 185,980 | 1.1% |
| text_heavy | 2,175,494 | 13.0% | 2,176,004 | 13.0% |
| toasts | 244,030 | 1.5% | 273,298 | 1.6% |
| drawer (widgets, 2000 rows, `widget_cost 110 drawer`, all three tiers averaged) | 515,000 | 3.1% | 515,000 | 3.1% |
| anim_cards | 6,519,852 | 39.0% | 6,663,954 | 39.9% |

The High column fell with the blur reuse (dialog High 427,137 to 185,980) because steady frames no longer encode the chain.

### Overdraw at 1280x720, card grid (step D, measured, not yet cut)

Per kind pixels shaded per frame, clipped to the target (the screen is 921,600 pixels): fill 3,464,762 (3.76 screens), shadow 1,339,875 at High and 0 at Low, ring 212,827, image 432,806, shine 350,661. Overdraw is 6.29 at High and 4.77 at Low. The causes in order: filled quads (two full screen backdrop layers, the glass panel fills and the card gradients), then shadow quads at High (a shadow quad is the card grown by three sigma plus two pixels, so about 2.4 times a card at the focus blur), then images. Moving cards: shadows are 5.19 M pixels of 11.37 M at High, which is why Low drops that to 6.11 M. Not cut: the two full screen layers cannot be merged without changing the gradient alpha, and front to back sorting needs opaque cards, which the cinema theme does not use. The honest status of D is that it is diagnosed and Low already removes the shadow share; nothing further was changed.

### Overdraw options, measured on the CPU side (card_grid, noop backend, glass on)

Every number is per frame at the stated render scale. The TV renders the UI at 1080p, so the 1920x1080 rows are the TV rows. Callgrind instructions per frame at 1280x720 are the scene build and record cost.

| render scale | tier | px_fill | px_shadow | px_image | px_shine | quad pixels | overdraw | render target bytes |
|---|---|---|---|---|---|---|---|---|
| 1280x720 | low | 3,464,762 | 0 | 363,535 | 350,661 | 4,391,786 | 4.77 | 3,686,400 |
| 1280x720 | high | 3,464,762 | 1,339,875 | 432,806 | 350,661 | 5,800,932 | 6.29 | 7,372,800 |
| 1920x1080 | low | 7,755,812 | 0 | 810,512 | 781,665 | 9,820,768 | 4.74 | 8,294,400 |
| 1920x1080 | high | 7,755,812 | 2,988,950 | 963,481 | 781,665 | 12,962,687 | 6.25 | 16,588,800 |
| 3840x2160 | low | 30,864,460 | 0 | 3,212,416 | 3,097,503 | 39,041,299 | 4.71 | 33,177,600 |
| 3840x2160 | high | 30,864,460 | 11,853,211 | 3,812,745 | 3,097,503 | 51,494,839 | 6.21 | 66,355,200 |

Instructions per frame at 1280x720: Low 30,450,944, High 31,671,989.

**1. Merging the two backdrop layers.** The bench and gallery backdrop is an opaque ink fill under a gradient from accent at 0.35 alpha to opaque ink. Replacing both with one gradient from a premixed start colour is not exact: the layer alpha runs from 0.35 to 1.0 while the colour runs from accent to ink, so the result over ink is quadratic in the gradient position and no two stop gradient matches it. The measured maximum channel difference of the premixed merge against the two layer render is 35 of 255, against 0 between two identical renders (the A/A diff), so a tolerance of zero applies and the premixed merge is rejected for a translucent first colour. The kept API is `backdrop_gradient` in `ui`: when both gradient colours are opaque it draws one layer (exact, zero differing pixels in `an_opaque_backdrop_gradient_is_one_layer_with_the_same_pixels`), otherwise it draws the base fill and the gradient as before (`a_translucent_backdrop_gradient_keeps_both_layers`). The gallery and bench scenes call it, so with the cinema backdrop their counted work and stills are unchanged (the table above). An app whose backdrop colours are both opaque saves one screen of fill and of overdraw: 0.92 M pixels at 720p, 2.07 M at 1080p, 8.29 M at 4K, with no change in render target bytes, since that counter is per pass.

**2. Shine and image quads clipped to the card rect.** Shine is already drawn under a clip of the card rect, and image quads are the card rect plus the 1.5 pixel anti aliasing pad the shader needs for the edge. The only area left to cut is that pad, 3 times (w + h) plus 9 pixels per quad. For a card of 240 by 360 at 1080p that is 1,809 of 86,400 pixels, 2.1 percent of the image and shine share, about 0.04 screens in total, and the edge coverage would be lost. Not adopted.

**3. Skipping fully covered cards.** In the card grid no card is covered by an opaque surface: cards sit on the glass panel row and the backdrop only, and the cinema card fill is translucent. There is nothing to skip, so nothing was changed. A scene with an opaque dialog over a grid would qualify, and that needs a covered test over the painter item list, which is not built.

**4. Opaque card path and a depth or stencil attachment, CPU side numbers.** Front to back drawing with early depth rejection saves the pixels of each opaque quad hidden behind a later opaque quad. The cinema card fill is translucent, so the saved fill is 0 for the cinema grid today. The upper bound for an opaque fill theme is the fill share of the frame less one screen: 2,543,164 pixels at 720p, 5,834,212 at 1080p, 22,570,066 at 4K. The cost of a depth attachment is w times h times bytes per pixel times the passes that use it, plus a clear: Depth16 is 4,147,200 bytes per pass at 1080p and 16,588,800 at 4K. On a tile GPU the attachment stays on chip when it is not stored, so the real cost is the per fragment test over all quad pixels (the table), not the bytes. Break even is saved fragments times the fragment cost against the quad pixels times the depth test cost, and only the Pi 4 run can supply those two costs. No Pi result is guessed here.

### Board runs (filled in from `scripts/run-bench-on-board.sh`)

| board | build | governor | frequency | cycles per frame | instructions per frame | cycles per instruction |
|---|---|---|---|---|---|---|
| Pi 2 | static musl hard float, CPU only | not run | not run | not run | not run | not run |
| Pi 4 | aarch64, full path | not run | not run | not run | not run | not run |
| LG C4 | armv7 soft float, GLES | not run | not run | not run | not run | not run |

## Reading of the baseline

- The Low tier is not much cheaper than High. Low only changes the blur divisor (16 against 4) and passes (1 against 2). It still draws shadows, glows and the full blur chain (three down samples, a horizontal and vertical pass, and a final copy). Medium and Low measured the same within noise on the M1 Pro and RTX 2060 at 1080p, so the blur tail is not where the GPU time goes on those.
- On the M1 Pro (a tile GPU) GPU time grows with pixels, not with draw count: card_grid at 4K Low is 16 ms against 3.9 ms at 1080p, about 4.1 times for 4 times the pixels. At 4K the M1 Pro does not hold 60 fps for card_grid, dialog, toasts or anim_cards even at Low. A TV class Mali is slower than an M1 Pro. The UI therefore has to render at 1080p or less and be scaled by the panel, and the overdraw of 7.9 for card_grid (every pixel shaded about eight times) is the number to cut.
- A dialog or toast over a blurred backdrop costs 2.7 to 3.0 ms of GPU on the M1 Pro at 1080p for nearly no draws: the cost is the full resolution scene copy into the blur chain (target and sampled bytes above), not the dialog.
- Allocation per frame is high (365 to 750 in the render path for a small scene). A real count of where is step 2.
- The CPU side of the 2D scenes is small in instructions (under 7% of a 16.7 M frame at IPC 1.0) except text_heavy at 13% and anim_cards at 90%. anim_cards fails the target on the CPU alone if IPC is below about 1.1, which an in order A7 is likely to be.

## Not done

- Step 2 (cost table with profiles of the worst scene), step 3 (fixes) and the final per tier table.
- Board runs (Pi 2, Pi 4, the TV): need the supervisor and the user. Exact commands are above.
- Calibration ratio: needs those board runs.
- Video hole scene and render scale review.
- Windows and Mac numbers for 1280x720 and Medium are in the bench output but not copied here.
- A/A spread: not yet measured; no CPU time gate is on, and no fix has been kept or rejected yet.
