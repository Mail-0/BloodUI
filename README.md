# BloodUI

BloodUI is a Bloodlang library aiming for feature and behavior parity with [GPUI](https://www.gpui.rs/).
It currently provides a deterministic headless UI runtime:

| Modules | What they provide |
| --- | --- |
| `geometry.blood` | Pixel units, geometry, and colors |
| `entity.blood`, `app.blood` | Generational entities, globals, and reactive updates |
| `window.blood`, `test_app.blood` | Windows, the headless platform host, and test input simulation |
| `layout.blood`, `style.blood`, `element.blood`, `div.blood` | Flexbox and basic grid layout (`LayoutStyle`, out-of-line `RareLayout`/`GridStyle`), styles, and the element + per-frame `Ui` arena builder pipeline |
| `scene.blood`, `text_system.blood` | Clipped draw-order batches and text shaping, measurement, and wrapping |
| `input.blood`, `focus.blood`, `keymap.blood`, `animation.blood` | Input events, action dispatch, context-aware key bindings, and animation timing |
| `scroll.blood`, `elements_extra.blood` | Scroll state, virtual lists, custom scene drawing, sprites, anchored children, and overlays |
| `os_integration.blood` | Clipboard, drag-and-drop, menu, IME, and accessibility data and state |

BloodUI does not open native windows or render pixels yet. Images and SVGs use registered atlas entries; BloodUI does not decode or rasterize their source files. The supplied platform host keeps clipboard text in memory. Native drag-and-drop, menus, IME, and accessibility bridges are not implemented.

```blood
let cx = TestAppContext.new()
defer cx.close()
let counter = cx.app.new_entity(0u64)?
cx.app.update_entity(counter) { count, entity_cx =>
    count += 1
    entity_cx.notify()?
}?
assert cx.app.read(counter) { count => count }? == 1
```

Entities live until `App.release` or app shutdown; copying a handle does not extend an entity's lifetime.
Use `Subscription.unsubscribe` to stop listening or `Subscription.detach` to listen until the entity is released.
Stored callbacks must be noncapturing on Blood 0.0.23.

`LayoutStyle` keeps hot flex/box/padding fields inline and stores rare layout fields (`min_size`, `max_size`, `margin`, `border`, `inset`) in `rare: Vec<RareLayout>` and grid fields in `grid: Vec<GridStyle>`. For high-throughput views, build directly into the window's per-frame `Ui` arena with `Div.push(child, mut ui)`, `Div.push_text(shared, mut ui)` (`SharedString` pre-hashed strings for zero-clone borrowed text shaping), `Window.begin_ui()`, `Window.finish_ui(root)`, or `Window.render_ui(root)`. `LayoutTree` incrementally reuses unchanged and purely translated subtrees across frames and invalidates on style, child, measured-content, font/rem, or viewport changes.

From the package root, run these commands with Blood installed:

```sh
blood check
blood test
blood lint
blood bench
```

`blood bench` runs CPU-side frame benchmarks modeled on GPUI's `dashboard_table` and `realistic_ui` suites ([zed#67868](https://github.com/zed-industries/zed/pull/67868)):

- `bench_dashboard_table_{30,300,3000}_{refresh,hover,scroll}` and `bench_dashboard_table_3000_click` mirror GPUI's non-virtualized 1280x800 table row for row (order number, initials avatar, customer, status pill, progress bar, amount) and its hover and scroll inputs.
- `bench_realistic_ui_*` covers full refresh, cursor blink, typing with a completion menu, editor scroll, project panel navigation, agent streaming, hover, window resize, and font zoom on a 1728x1080 workspace sized like GPUI's (2,000-line file, 600 project entries, 24 chat messages, 7 tabs per pane) with the same input sequences for typing bursts, hover sweeps, resize, and 11 to 20 px zoom.
- `bench_dashboard_table_3000_compile_frame` isolates `compile_frame`, and `bench_uniform_list_1m_scroll` scrolls a 1,000,000-row `UniformList`.

Each frame times layout, prepaint, and paint (`render_ns`) separately from `compile_frame` (`compile_ns`). `FrameStats` reports p50/p90/p95/p99/max and overruns against a `FrameBudget` such as `FrameBudget.at_hz(144)`. `BenchFrame.present` adds native present time when a `NativeWindow` is available. GPU timestamps and shader statistics are not measured because `pkg/ui` does not expose them.
