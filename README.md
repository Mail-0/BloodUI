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

## Rune comparison

`rune_bench.blood` and `bench_rune_*` in `benches.blood` port [Rune](https://github.com/anomalyco/rune)'s `examples/perf-bench` workloads (same element counts, sizes, state changes, and input sequences) to BloodUI. To compare in both directions, BloodUI's `dashboard_table` and `realistic_ui` fixtures were also ported locally to Rune using matching non-virtualized rows, syntax color spans (`ColorSpan`), and per-panel `memo` keys (`ws.project`, `ws.editor.0`, `ws.editor.1`, `ws.agent`).

Both frameworks were measured on the same GPU-less Linux x86_64 VM (2 vCPUs, CPU frame time only; Rune headless runs built with `--profile perf` at commit `fe9b5cfd5409` omit GPU upload and presentation; BloodUI `blood bench` built at `-O3`). Numbers below are medians (and min-max ranges) across 3 alternating paired runs (11 measured iterations per run for Rune, 7 samples per run for BloodUI). Ratio is `Rune ms / BloodUI ms` (`>1x` means BloodUI is faster; `<1x` means Rune is faster).

| Scenario | Direction | Rune median ms (range) | BloodUI median ms (range) | Ratio (Rune/BloodUI) | Comparable |
| --- | --- | --- | --- | --- | --- |
| `static_repaint` | Rune -> BloodUI | 0.2669 (0.2410-0.3447) | 0.1305 (0.1253-0.1455) | 2.05x | Yes |
| `rebuild_50k_virt` | Rune -> BloodUI | 1.3929 (1.1522-1.4557) | 0.0828 (0.0788-0.0940) | 16.82x | Yes |
| `rebuild_50k_eager` | Rune -> BloodUI | 105.6836 (104.6047-120.0935) | 863.8429 (860.5111-891.6200) | 0.12x | Yes |
| `dynamic_list_churn_virt` | Rune -> BloodUI | 1.1466 (1.0087-1.2280) | 0.6925 (0.6750-1.3324) | 1.66x | Yes |
| `grid_13k_virt` | Rune -> BloodUI | 1.0771 (1.0528-1.1566) | 1.8403 (1.7795-1.8599) | 0.59x | Yes |
| `grid_13k_eager` | Rune -> BloodUI | 4.6750 (4.5666-4.9292) | 84.7970 (82.3559-86.4418) | 0.06x | Yes |
| `resize_10k_virt` | Rune -> BloodUI | 0.4310 (0.3995-0.4943) | 0.0630 (0.0612-0.0709) | 6.84x | Yes |
| `resize_10k_eager` | Rune -> BloodUI | 3.0648 (3.0233-3.1423) | 76.5707 (66.4135-83.3459) | 0.04x | Yes |
| `micro_point_hit` | Rune -> BloodUI | 0.000094 (0.000094-0.000103) | 0.000114 (0.000111-0.000115) | 0.82x | Yes |
| `micro_point_hit_all` | Rune -> BloodUI | 0.000103 (0.000101-0.000108) | 0.000351 (0.000329-0.000416) | 0.29x | Yes |
| `editor_typing` | Rune -> BloodUI | 0.2181 (0.2175-0.3320) | 0.2815 (0.2729-0.2834) | 0.77x | No |
| `micro_warm_shape` | Rune -> BloodUI | 0.000043 (0.000043-0.000047) | 0.001486 (0.001483-0.001653) | 0.03x | No |
| `micro_cold_wrap` | Rune -> BloodUI | 0.0224 (0.0208-0.0234) | 0.0080 (0.0073-0.0181) | 2.79x | No |
| `dashboard_table_30_refresh` | BloodUI -> Rune | 0.1511 (0.1312-0.1599) | 0.0779 (0.0775-0.0797) | 1.94x | Yes |
| `dashboard_table_30_hover` | BloodUI -> Rune | 0.1743 (0.1570-0.1800) | 0.0783 (0.0749-0.0833) | 2.23x | Yes |
| `dashboard_table_30_scroll` | BloodUI -> Rune | 1.2381 (1.1215-1.2925) | 0.0828 (0.0810-0.0875) | 14.96x | Yes |
| `dashboard_table_300_refresh` | BloodUI -> Rune | 1.5261 (1.4626-1.6402) | 0.5268 (0.5159-0.5360) | 2.90x | Yes |
| `dashboard_table_300_hover` | BloodUI -> Rune | 1.7285 (1.5407-2.0565) | 0.5875 (0.5148-0.8673) | 2.94x | Yes |
| `dashboard_table_300_scroll` | BloodUI -> Rune | 6.0237 (5.8013-6.0765) | 0.5992 (0.5553-0.6315) | 10.05x | Yes |
| `dashboard_table_3000_refresh` | BloodUI -> Rune | 34.9980 (20.8255-44.4082) | 4.9812 (4.7994-5.1517) | 7.03x | Yes |
| `dashboard_table_3000_hover` | BloodUI -> Rune | 19.9935 (18.8049-20.6443) | 5.1161 (4.9176-5.4438) | 3.91x | Yes |
| `dashboard_table_3000_scroll` | BloodUI -> Rune | 63.9473 (59.9411-74.1236) | 6.1477 (5.9025-6.2782) | 10.40x | Yes |
| `dashboard_table_3000_click` | BloodUI -> Rune | 24.5179 (20.4189-36.7653) | 4.9336 (4.9095-5.3968) | 4.97x | Yes |
| `realistic_ui_full_refresh` | BloodUI -> Rune | 0.4165 (0.3818-0.4679) | 0.2816 (0.2519-0.2900) | 1.48x | Yes |
| `realistic_ui_cursor_blink` | BloodUI -> Rune | 0.4764 (0.4508-0.5399) | 0.1562 (0.1482-0.1597) | 3.05x | Yes |
| `realistic_ui_typing` | BloodUI -> Rune | 0.7368 (0.6679-0.8186) | 0.1929 (0.1512-0.2121) | 3.82x | Yes |
| `realistic_ui_editor_scroll` | BloodUI -> Rune | 2.4292 (2.2022-2.8436) | 0.2283 (0.2231-0.2650) | 10.64x | Yes |
| `realistic_ui_project_panel_navigation` | BloodUI -> Rune | 0.2394 (0.2339-0.2670) | 0.0997 (0.0938-0.0997) | 2.40x | Yes |
| `realistic_ui_agent_streaming` | BloodUI -> Rune | 0.9579 (0.9148-1.1232) | 0.1740 (0.1665-0.2429) | 5.50x | Yes |
| `realistic_ui_hover` | BloodUI -> Rune | 0.2382 (0.2285-0.2577) | 0.0797 (0.0767-0.0843) | 2.99x | Yes |
| `realistic_ui_window_resize` | BloodUI -> Rune | 2.3640 (2.2276-2.7287) | 0.2841 (0.2774-0.5894) | 8.32x | Yes |
| `realistic_ui_font_zoom` | BloodUI -> Rune | 4.3640 (4.3478-6.3905) | 0.2548 (0.2508-0.2890) | 17.13x | Yes |

- **Geometric mean (29 comparable scenarios):** 2.41x faster for BloodUI overall (0.66x on the 10 Rune-originated scenarios, 4.78x on the 19 BloodUI-originated scenarios).
- **Architectural takeaways:** Rune is 8x-25x faster on large eager rebuilds (`rebuild_50k_eager`, `grid_13k_eager`, `resize_10k_eager`) where its retained node tree (`PaintKeep` + incremental layout diffing) avoids rebuilding unchanged subtrees, and 1.2x-3.4x faster on point hit-testing. BloodUI is 1.5x-17x faster on `dashboard_table`, `realistic_ui`, `static_repaint`, and the virtualized list benchmarks, where its per-frame `Ui` arena and lightweight layout/shaping incur less per-frame reconciliation overhead.
- **Not comparable (excluded from geometric mean):**
  - `editor_typing`, `micro_warm_shape`, `micro_cold_wrap`: Rune shapes text with full OpenType, bidi, script/font fallback, and a shaping cache, whereas BloodUI's `TextSystem` is a basic TrueType/ASCII subset with no OpenType, bidi, or font fallback (note that this simpler shaping also contributes to BloodUI's advantage in text-heavy end-to-end scenarios like `realistic_ui_font_zoom` and `realistic_ui_editor_scroll`).
  - `micro_rewrap`: Rune's own `micro_rewrap` benchmark panics on this VM (`expected >= 416 uncached rebreaks, observed 44`), and BloodUI's line wrapping is ASCII-only greedy wrapping.
  - `micro_caret_move`: BloodUI has no grapheme/bidi/soft-wrap caret navigation engine equivalent to Rune's `TextEdit` caret movement (Rune median: 0.000030 ms).
  - `side_spring_split`: Rune-specific spring-physics split-pane animation benchmark; BloodUI has no built-in spring physics engine (Rune median: 1.217 ms).
  - Virtualized list caveat: Rune's `virtual_rows` manages variable-height virtual slots across all 50k/10k/260 rows, while BloodUI's `rune_bench.blood` mounts a fixed visible window (40 rows for lists, 28 rows for the grid).
