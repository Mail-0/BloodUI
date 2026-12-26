# BloodUI

BloodUI is a Bloodlang library aiming for feature and behavior parity with [GPUI](https://www.gpui.rs/).
It currently provides the core runtime and deterministic headless testing. It does not open native windows or render pixels yet.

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

```sh
blood check
blood test
blood lint
```
