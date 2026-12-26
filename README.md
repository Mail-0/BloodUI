# BloodUI

BloodUI is a Bloodlang library aiming for feature and behavior parity with [GPUI](https://www.gpui.rs/).
It currently provides a deterministic headless UI runtime:

| Modules | What they provide |
| --- | --- |
| `geometry.blood` | Pixel units, geometry, and colors |
| `entity.blood`, `app.blood` | Generational entities, globals, and reactive updates |
| `window.blood`, `test_app.blood` | Windows, the headless platform host, and test input simulation |
| `layout.blood`, `style.blood`, `element.blood`, `div.blood` | Flexbox and basic grid layout, styles, and the element pipeline |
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

From the package root, run these commands with Blood installed:

```sh
blood check
blood test
blood lint
```
