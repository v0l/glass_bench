# Changelog

## Unreleased

- 3D: a world can be Y up. Set `Scene::up` to `Up::Y` and load models with `Model::load_for` or `Model::open_for`: the orbit camera, lights, environment, area lights and path tracer follow it, and nothing has to be turned by hand. `Model::add_to` turns a model to the way up of its scene, and a rig with another way up than its scene is refused with the reason. `Rig::with_up` says it for a rig built by hand. Z up stays the default.
- 3D: `Pose::look_at` turns a head toward a point within the yaw and pitch limits of a `LookAt`, `Pose::aim_at` points a bone at a point, and `Pose::weighted` applies any of them part of the way over what a `Mixer` left. `Pose::blend` mixes two poses.
- 3D: `Pose::reach`, `turn` and `orient` are right under a scaled, stretched or mirrored parent or root. They missed by a wide margin under a model root with a scale. `Pose::aim` turns a bone to a direction straight behind it instead of leaving it.
- `showcase_3d` has a seventh scene, Reach: a figure follows a moving ball with its head and hands while its feet stay planted.
- 3D: hair shows less grain in soft shadows. The four pixels of a quad share one set of shadow samples, so each takes fewer and the result is smoother, at a slightly lower cost.
- 3D: `Model::grow_hair` gives hair that is skinned to the head alone its own spring chains, and fills the body with colliders, so it swings and drapes instead of passing through the shoulders. `HairGrowth` sets the strands, links and feel. A model with its own head springs is left as it is. `SpringSim` now settles a strand against several colliders at once and skips the ones out of reach.
- 3D: a scene with no shining area light no longer pays for area light shading, and one with `Effects::sky_shadows` off no longer pays for sky shadows. On an Intel iGPU that code could take longer than the rest of the scene pass.
- 3D: `Viewer::region` names the part of the frame an app will show. Area shadows, screen shadows and occlusion are not worked out away from it. Bloom still gathers light from there, so name a region somewhat wider than what is shown.
- 3D: the sky and environment light is now blocked by geometry. `Effects::sky_shadows` (on in `HIGH` and `ULTRA`) draws a small shadow map for each lit part of the sky, so a neck under hair or a floor under a roof goes dark as it does in a path trace. It costs GPU time: turn it off with `sky_shadows: false`.
- 3D: rough surfaces and skin keep their diffuse light at grazing angles. A strong normal map no longer draws a black line round nostrils and along the jaw.
- 3D: cut out hair fades in by its opacity instead of stepping at the cutoff, skin seen through a narrow gap in hair is lit by its own shadows, and blended brows and lashes block sky light from the skin under them.
- 3D: scene textures are stored as BC7, ASTC 4x4 or ETC2 blocks when the device was opened with that feature, a quarter of the memory of RGBA8 or less. A picture stays RGBA8 when its size is not whole blocks, when a format is more than 4 of 255 rms off, or when cut out coverage would move by more than 2 percent. Software adapters keep RGBA8, which they sample faster. `Gpu` asks for the features; an app that opens its own device adds `glasswork_gpu::block_textures(&adapter)`. `Renderer3d::textures` lists what was chosen and why, `Renderer3d::limit_block_textures` narrows the choice, and `avatar --textures plain|bc|astc|etc2` does so from the command line.
- 3D: `Viewer::area_lights` takes any number of rectangular `AreaLight` panels (position, target, size, power, colour) beside the key and fill. They light every finish, cast shadows as soft as the panel is large, and the path tracer draws them too.
- 3D: scenes of hundreds of small batches take about a third to a half of the CPU time they did. Neighbouring batches that share a pipeline and textures are drawn together, on every backend. Smaller scenes draw as before. `Drawn` has `draw_calls`.
- 3D: see through surfaces that are not hair blend triangle by triangle from back to front, across materials, so crossing and nested panes no longer depend on triangle order. At most 16384 triangles are sorted a frame, smallest batches first. `Drawn` has `triangles_sorted` and `sorted_draws`.
- 3D: a blended surface without texture coordinates no longer draws black on Mesa's software OpenGL.
- On an OpenGL context older than 4.2 that claims compute shaders (NVIDIA's driver gives wgpu a 3.3 one), `Gpu` now fails with that cause instead of `Device(Lost)`. `glasswork_gpu::check_adapter` makes the same check for apps that open their own device.
- 3D: `Renderer3d::set_pass_profiling(true)` times every GPU pass and `pass_times` gives the milliseconds by label, empty when off or when the adapter has no timestamp queries. `cargo run --release -p glasswork_3d --example scene3d -- --passes 60 --scene skin --quality high --json` prints them. A custom `Stage` is timed as a whole; one that implements `Stage::render_timed` can time each of its passes.
- New crate `glasswork_gpu` holds `GpuTimer`, still reachable as `glasswork_render::gpu_timer`. It times compute passes too, and as many passes as a query set holds instead of 64. Time that overlapping passes share is counted once, so on a tiled GPU such as Apple Silicon the times add up to what the frame took instead of many times that. A custom 3D stage is timed there too instead of reading 0.
- Text that changes scale every frame reuses glyphs drawn at the nearest half pixel of font size and settles to the exact size when it stops. `Renderer::text_settling` says that one more frame is needed; the bundled runners draw it, and `Renderer::frame_key` is `None` until then.
- 3D: cut out and blended textures such as brows, lashes and hair no longer thin out or darken with distance. Mips weigh colour by alpha in linear light and keep coverage at the material's cutoff. `ExplicitImage` mips are used as given.
- 3D: with soft shadows, brows and lashes keep the shadow they cast on skin. The search for what blocks the light often missed strands thinner than its spacing and then drew no shadow at all.
- 3D: brows, lashes and other hair hold back sky light from the skin under them by their opacity, also where no strand is solid. With shadow maps on, a screen contact shadow no longer darkens skin again under hair lifted off it.
- 3D: `Pose::reach` bends a two bone limb so its end lands on a point, with the elbow or knee toward a direction and every bone at its own length. `Pose::orient` sets the scene rotation of a node. `Pose::reach_through` takes the three joints, for limbs with twist bones between them.
- 3D: a `Material::shader` that samples the environment (`reflected_light`) no longer panics at pipeline creation. Every pass that runs `material()` can read it; the depth and shadow passes read an empty shadow map.
- `glasswork_game`: `Controls` and `TouchStick` (held actions over `core::keymap`), `Physics::cast_fixed`, feature `level` (TOML tile maps) and feature `gamepad` (gilrs).
- Feature `scene3d` adds `scene_view::SceneView`, which draws a `glasswork_3d::Viewer` under the UI: it owns the texture, follows the window size, and draws the scene smaller when GPU memory is short. `Viewer::scale_lines` scales line widths with it.
- `TextureLayers` draws a texture under the UI, `Surface::cuboid` builds a box mesh, `components::touch_stick` draws a stick.
- `games_demo`: Island Hop, a low poly platform game with five courses, a bot that can finish them, and a headless `run` command.
- `image_out::decode_png` reads a PNG from memory, palette pictures included.
- 3D: a face whose corners share one texture coordinate no longer draws black pixels, which bloom spread over the frame, on GPUs with anisotropic filtering that divide by the texel footprint (seen on llvmpipe).
- `Surface::ellipsoid` builds a rounded mesh.
- New crate `glasswork_game`: orbit, follow, first person, third person, side and top down camera rigs with smoothing and collision through a caller supplied cast. Its types are `glam` 0.33, the version Bevy 0.20 uses; pass `to_array()` to `glasswork_3d::Vantage`.
- `glasswork_game`: feature `physics` adds `Physics` on rapier3d 0.36: static boxes, falling and stacking boxes, capsule characters, a fixed step with interpolated poses, and a `cast` for `Camera::step`. Example `cubes_3d`.
- 3D: `Viewer::vantage` places the camera by eye, target, up, vertical field of view, near and far (`glasswork_3d::Vantage`). It overrides the orbit `Camera`, is always perspective, and `view`, `projector`, `pick`, culling, shadows and the traced passes follow it.
- 3D: `Renderer3d::mark_passes` calls back after each GPU pass, so an app can write a timestamp there. `Stage::label` names a custom stage, and the `avatar`, `scene3d` and `culling` examples print pass times with `--passes FRAMES`. `Drawn::vertices_deformed` counts the vertices a rig moved.
- 3D: faster reflections, rig deform, hair after a depth prepass and supersampled occlusion.
- 3D: soft hair edges no longer depend on triangle order, and a blended hair card covers as much as its opacity says.
- 3D: blended hair such as brows and lashes casts a shadow as strong as its opacity. Strands under half opacity used to cast none, so faint brows looked pale and thin.
- 3D: reflections no longer smear an edge into the gap between an object and the glossy surface under it.
- 3D: `Model::bones` is filled from Mixamo bone names when a glTF is not a VRM, and a Mixamo skeleton exported with every bone side by side is nested by name. `Model::bones_in` reads only the bones of a file.
- 3D: `HumanArm`, `Pose::rest_hand` and `Pose::aim` put a humanoid hand on a surface palm down, `Pose::shift` moves a node along scene axes, `Pose::place` says where a node is, `SkinPatch` finds the skin a bone moves, and `Model::plain_face_hair` draws brows and lashes without the hair finish.

## 0.4.0

The first tagged release. 0.3.0 was never tagged or published, so its changes are listed here.

### Breaking

- The project is now glasswork. Every `glass_bench*` crate is `glasswork*` (`glass_bench_3d` is `glasswork_3d`), the Android class is `org.glasswork.text.TextBridge`, and `GLASS_BENCH_BLESS` is `GLASSWORK_BLESS`. Consumers repin and rename their imports.
- `glasswork_3d`: `Effects`, `Surface` and `Painted` gain fields, so a struct literal of them needs the new ones. `Renderer3d` is no longer `Sync`.
- `glasswork_ui`: `Fx` gains `Rim` and `Inset`, `Cmd` gains `RimRing` and `InnerShadow`, and `GlassTokens` gains the `rim_*` and `inner_shadow_*` fields.
- `glasswork_widgets`: `Response` gains `double_clicked`.

### 3D rendering

- The `gltf` feature of `glasswork_3d` loads glTF and VRM models with `Model::load`, with clips, a `Mixer`, skinning, morph targets and VRM spring bones. Stored tangents are used. See the `avatar` example.
- Skin, eyes and hair have their own `Finish`. `Effects` gains soft, contact and fill shadows, skin scatter, surface detail, tone curve, depth of field and supersampling, and an `ULTRA` level.
- Unseen work is skipped by default: frustum, back face and occlusion culling, mesh levels of detail and a depth prepass. `Viewer::culling` sets it (`Culling::OFF` turns it off) and `Renderer3d::last_drawn` reports what was skipped. See the `culling` example.
- `glasswork_3d` draws on the GL backend. Where the driver binds shader resources wrongly (older than OpenGL 4.2), `unsupported` returns `MISBOUND_GL` and 3D is refused.
- The path tracer's BVH traversal is fixed on Intel GPUs.

### Windows, widgets and text

- `WindowApp::wanted_fullscreen` and `fullscreen_changed` enter, leave and follow full screen.
- `set_device_opener` in `glasswork_render` lets an app open the wgpu device itself.
- `Response::double_clicked` reports double clicks.
- A text field's caret is placed from the text as drawn.
- Wrapped labels keep their hard line breaks.
- A touch area that cannot grow evenly takes the rest on the crowded side, so it no longer reaches into a neighbour further off on the other.
- `WindowApp::wanted_size` lets a running app resize its `layer_run` surface without opening it again. The size is logical and leaves the bleed out. With bleed, `Zone::Own` now stays `Zone::Own` so the reserved space follows the size.
- A passive list row stays hovered when the pointer is over its text or icons, not only its free space.

### Also new

- `glasswork_soft` measures and draws tabular digits when `TextStyle::tabular` is set.
- `Renderer::text_lines` and `TextEngine::lines` give the lines a text breaks into for a style.
- New `core::crawl::Crawl`: an endless line of items moving left that keeps items on screen in place when the feed changes.
- `glasswork_3d`: running out of GPU memory is an error from `render`, not a crash, and `Renderer3d::release` frees everything sized to the window. A new `Stage::release` does the same for custom stages.
- `Gpu` asks wgpu for small memory blocks, so less GPU memory sits unused.
- `showcase_3d` example: six 3D scenes in a window, with a panel that switches each effect.
- `Gpu` asks for the storage buffer limits the adapter offers, so `glasswork_3d` can path trace on a device it opened.
- `glasswork_3d`: a live trace starts again when the environment or the render mode changes, and bright lines no longer bloom.
- `type_scale.tabular` also applies to typed text in a `Field`, its caret, and the text `glasswork_ui` paints. Measurers that draw digits should override `TextMeasure::width_digits` or `Measurer::measure_editing_digits`; the defaults ignore the flag.
- `Tree::media_card_linked` gives the card's name an id, so it takes its own click.
- `theme.panel.scrim_color` and `theme.panel.scrim_blur` set the colour behind dialogs and blur the page under them. `DrawOp` gains `Snapshot`.
- New `glasswork_3d` crate: a wgpu 3D renderer that draws straight into a caller's texture view, without the 2D painter. HDR with neutral tone mapping, GGX shading, prefiltered environment reflections, cascaded key light shadows, screen-space occlusion and reflections, bloom and a path tracer. `Effects` on `Viewer` turns each one off. `Material::shader` adds a WGSL surface function to a material, lit like any other. `Renderer3d::stages_mut` adds, removes, reorders or replaces render stages: `SceneStage` for custom geometry that can cast shadows, `Stage` or `ShaderStage` before and after tone mapping.
- `paged(pitch)` makes a scroll turn one page per swipe, flick or wheel turn. `Ui::page` reads the page, `Ui::page_by` turns it and `Ui::start_scroll` puts a scroll back where it was before its first frame.
- A slider whose part has a `_done` part is a flat track from edge to edge, and a finger drags any slider.
- Glass drawn with no `snapshot_backdrop` in the frame shows what is under it instead of a light bar.
- `ChartData::stacked` draws several coloured `ChartSeries` in one bar. `with_axis` draws a counting y axis with tick marks and `with_tip` a hover or tap tip on the `Tree::chart` part. `ChartData` and `ChartLayout` gain fields, so build `ChartData` with its constructors.
- A field styled by a part paints no surface, so focus no longer turns its typed text and placeholder dark.
- `layer-shell` feature: `layer_run` runs a `WindowApp` on Wayland layer shell surfaces, with `layer_demo` and `layer_probe` examples.
- `layer_run` takes touch, composed text through `text-input-v3` and the clipboard. `WindowApp` gains `ime_caret`, `copied`, `paste_requested` and `paste`; `Ui::ime_caret` reports the caret of the typed field. Lock surfaces get touch and composed text but no clipboard.
- `session-lock` feature: `lock_run` runs a `WindowApp` on an `ext-session-lock-v1` lock surface per output and unlocks only when the app asks, with a `lock_probe` example.
- `Painter::gradient_stops` draws one quad, so a three stop gradient no longer shows a line at the middle stop and runs the same way as `gradient` at every angle. `Instance::mid_stop`, `ramp_at` and `fill_ends` read the middle stop.
- `Renderer::set_translucent` draws premultiplied frames. `layer_run` uses it when the surface offers premultiplied alpha, so unpainted areas show the desktop, and stays opaque otherwise.
- Glass themes can light a rim from the top and shade recessed fields: `theme.glass.rim_*` and `inner_shadow_*`, off by default. Adds `Fx::Rim`, `Fx::Inset`, `Cmd::RimRing`, `Cmd::InnerShadow`, `Painter::gradient_ring` and `Painter::inner_shadow`. An exhaustive match on `Fx` or `Cmd` needs the new arms, and a `GlassTokens` literal needs the new fields.
- `WindowApp`, `Options`, `Flow` and `FrameTimes` also live in `glasswork::window`; `WindowApp::flow` lets an app ask its runner to close.

## 0.1.0

First release.

- Renderer: instanced SDF drawing on wgpu (rounded rects, rings, glow, shadows, gradients, images with cover crop, text), frosted backdrop blur, analytic anti-aliasing, a quality ladder and optional HDR tone mapping (`glass_bench_render`).
- Painter: the command list shared by every backend, `no_std` with alloc (`glass_bench_paint`), and a CPU renderer into a caller supplied pixel buffer (`glass_bench_soft`).
- Motion: springs and tweens with reduced motion, frame clock and repaint requests (`glass_bench_core`).
- Focus and input: directional focus grid with column memory, pointer and focus modes, key maps, gestures, scroll, text fields with IME and clipboard hooks, back stack.
- Layout: `core::flow`, flex and grid on taffy, with a dp scale.
- Components and themes: glass panel, pill focus, tabs, buttons, rails, toasts, skeletons, dialogs, settings rows and keyboard on the painter, `Theme::cinema()` and a second theme (`glass_bench_ui`), plus a widget layer (`glass_bench_widgets`).
- Headless stills: render any scene to PNG without a window, with deterministic layout helpers.
- Check crate: overlap, clipping, contrast over the real background, truncation, mid word wrapping and tap target tests (`glass_bench_check`).
- SVG icons through resvg cached as textures (`glass_bench_svg`), optional Inter and Noto subsets (`glass_bench_fonts`, OFL-1.1), and the `glass_bench` facade with a gallery and minimal examples.
