# BloodUI-backed GPUI

The package is named `gpui` and targets the core GPUI 0.2.2 API. Add this to the root manifest of an application that uses `gpui = "0.2.2"`:

```toml
[patch.crates-io]
gpui = { path = "/path/to/BloodUI/crates/gpui-compat" }
```

If Cargo already locked a different GPUI version, run `cargo update -p gpui --precise 0.2.2`. The patch needs the complete BloodUI checkout. Use Rust 1.86 or newer and Blood 0.0.25. Cargo builds the BloodUI shared library for the current Linux or macOS host. Set `BLOOD` to override the compiler path and `BLOOD_CC` to override its native C compiler. Install the native dependencies needed by Blood's `ui` package. Cargo sets the library search path when it runs tests and examples. For binaries started outside Cargo, distribute `libbloodui_compat.so` (Linux) or `libbloodui_compat.dylib` (macOS) from Cargo's build output and make it visible to the platform loader.

```sh
cargo test --manifest-path crates/gpui-compat/Cargo.toml
cargo build --examples --manifest-path crates/gpui-compat/Cargo.toml
cargo run --manifest-path crates/gpui-compat/Cargo.toml --example counter -- --headless
cargo run --manifest-path crates/gpui-compat/Cargo.toml --example counter
```

Rust owns application state, closures, listener routing, key bindings and futures. BloodUI owns layout, prepaint, scene compilation, clipped hit testing, text metrics and native presentation. The compatibility surface includes entities, views, `div()`, common style builders, focus, mouse and key handlers, and the foreground and background executors. It does not implement every GPUI element, custom element lifecycle, platform option, key context expression, or OS integration. Headless windows have no native host.

## C ABI v2

From the BloodUI root, generate the shared library and C header:

```sh
blood build bloodui.c_abi --emit cdylib --emit-header bloodui_compat.h -o libbloodui_compat.so
```

Use a `.dylib` suffix on macOS. The generated header has the exact declarations and pointer aliasing rules. Call `blood_thread_enter` before using the engine and `blood_thread_leave` after freeing it. Keep engine and window handles on their creating thread; use the UI main thread for native windows. A zero handle or a false result is failure; check `blood_last_trap_code()` immediately after a call to distinguish a Blood trap from a regular error.

- `window_new` takes kind `0` for headless, `1` for native, or `2` for native fullscreen. Window extents, node bounds and pointer positions are in BloodUI viewport pixels.
- Start with `frame_begin`, then push one root with parent `0` followed by its descendants. Node indices are nonzero and frame-local. Optional hitbox IDs are caller-supplied; zero disables the hitbox. `frame_end` performs layout and scene compilation and `present` submits the result to the native host. Empty frames are valid.
- Width and height kinds are `0` auto, `1` pixels, and `2` fraction of parent. Style flags `1, 2, 4, 8, 16, 32, 64, 128, 256, 512` select column, centered items, centered justification, space-between justification, overflow clipping, background color, text color, border color, hidden display, and zero flex basis, respectively. Colors use `0xRRGGBBAA`. Set `shrink` to `1.0` for default flex shrinking.
- Event kinds `1–7` are mouse down, mouse up, mouse move, key down, key up, resize, and close. Mouse details `1–3` are left, right, and middle. Key detail `1` means repeat. Modifier bits from low to high are control, alt, shift, platform, and function. The poll buffer holds `out.key_len` UTF-8 bytes for the key followed by `out.text_len` UTF-8 bytes for the typed text (nonzero only on key down). Poll returns `0` for empty, `1` for an event, or `2` if the buffer is too small; resize the buffer to `out.key_len + out.text_len` and retry.
- `hit_test_all` and `shape_text` return the total result count and write up to the supplied capacity. `measure_text` reports shaped line width and metrics, plus a line count for the requested wrap width; zero wrap width disables wrapping. Text and titles are UTF-8.
