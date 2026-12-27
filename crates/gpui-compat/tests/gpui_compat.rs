use gpui::{
    actions, div, point, prelude::*, px, rgb, size, App, Application, Bounds, Context, FocusHandle,
    KeyBinding, Keystroke, Modifiers, MouseButton, TestAppContext, Window, WindowBounds,
    WindowOptions,
};

actions!(tests, [Increment, ParentAction, UnhandledAction]);

#[derive(IntoElement)]
struct Label<T: ToString + 'static>(T);

impl<T: ToString + 'static> RenderOnce for Label<T> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0.to_string()
    }
}

struct Counter {
    value: u32,
    focus: FocusHandle,
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("root")
            .size_full()
            .flex_col()
            .p(px(8.0))
            .gap(px(4.0))
            .bg(rgb(0x102030))
            .on_action(|_: &Increment, _, _| panic!("focused child handled Increment"))
            .on_action(cx.listener(|counter, _: &ParentAction, _, cx| {
                counter.value += 8;
                cx.notify();
            }))
            .child(
                div()
                    .id("button")
                    .w(px(60.0))
                    .h(px(30.0))
                    .bg(rgb(0x304050))
                    .track_focus(&self.focus)
                    .key_context("Counter")
                    .on_click(cx.listener(|counter, _, _, cx| {
                        counter.value += 1;
                        cx.notify();
                    }))
                    .on_action(cx.listener(|counter, _: &Increment, _, cx| {
                        counter.value += 2;
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(|counter, event: &gpui::KeyDownEvent, _, _| {
                        assert_eq!(event.keystroke.key, "u");
                        counter.value += 16;
                    }))
                    .child(Label(self.value)),
            )
    }
}

#[test]
fn counter_layout_focus_input_and_tasks_use_the_headless_runtime() -> anyhow::Result<()> {
    let cx = TestAppContext::new();
    let window = cx.update(|cx| {
        cx.bind_keys([KeyBinding::new("ctrl-k ctrl-i", Increment, Some("Counter"))]);
        cx.bind_keys([
            KeyBinding::new("p", ParentAction, None),
            KeyBinding::new("u", UnhandledAction, None),
        ]);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                    point(px(0.0), px(0.0)),
                    size(px(200.0), px(100.0)),
                ))),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|cx| Counter {
                    value: 0,
                    focus: cx.focus_handle(),
                })
            },
        )
    })?;
    cx.update(|cx| {
        window.update_window(cx, |window, _| {
            assert_eq!(window.viewport_size(), size(px(200.0), px(100.0)));
            let bounds = window.element_bounds("button").unwrap();
            assert_eq!(
                bounds,
                Bounds::new(point(px(8.0), px(8.0)), size(px(60.0), px(30.0)))
            );
            assert!(window.scene_counts().1 >= 2);
            assert_eq!(window.hit_test(point(px(-1.0), px(55.0))), None);
            assert!(window.measure_text("café", px(16.0), None).unwrap().width > 0.0);
            assert_eq!(window.measure_text("", px(16.0), None).unwrap().width, 0.0);
            assert!(window.measure_text("x", px(0.0), None).is_none());
            assert!(!window.resize(size(px(-1.0), px(100.0))));
            let pos = point(px(12.0), px(12.0));
            assert_eq!(window.hit_test(pos), Some("button".into()));
            assert!(window.queue_mouse_down(pos, MouseButton::Left, Modifiers::default()));
            assert!(window.queue_mouse_up(pos, MouseButton::Left, Modifiers::default()));
            assert!(window.queue_keystroke(Keystroke::parse("ctrl-k").unwrap()));
            assert!(window.queue_keystroke(Keystroke::parse("ctrl-i").unwrap()));
        })
    })?;
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().value), 3);
    cx.update(|cx| {
        window.update(cx, |view, window, cx| {
            assert!(view.focus.is_focused(window));
            cx.spawn(async move |counter, cx| {
                counter
                    .update(cx, |counter, cx| {
                        counter.value += 4;
                        cx.notify();
                    })
                    .unwrap();
            })
            .detach();
        })
    })?;
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().value), 7);
    cx.update(|cx| {
        window.update_window(cx, |window, _| {
            let mut printable = Keystroke::parse("p").unwrap();
            printable.key_char = Some("p".into());
            assert!(window.queue_keystroke(printable));
            assert!(window.queue_keystroke(Keystroke::parse("u").unwrap()));
        })
    })?;
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| window.read(cx).unwrap().value), 31);
    cx.update(|cx| {
        cx.background_executor()
            .block(cx.background_spawn(async { 42 }))
    });
    Ok(())
}

#[test]
fn printable_key_text_reaches_key_down_handlers() -> anyhow::Result<()> {
    struct KeyLog(Vec<Option<String>>);

    impl Render for KeyLog {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().on_key_down(cx.listener(|view, event: &gpui::KeyDownEvent, _, _| {
                view.0.push(event.keystroke.key_char.clone());
            }))
        }
    }

    let cx = TestAppContext::new();
    let window = cx.update(|cx| {
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| KeyLog(vec![])))
    })?;
    let long_text = "é".repeat(40);
    cx.update(|cx| {
        window.update_window(cx, |window, _| {
            let mut printable = Keystroke::parse("shift-é").unwrap();
            printable.key_char = Some("É".into());
            assert!(window.queue_keystroke(printable.clone()));
            printable.key_char = Some(long_text.clone());
            assert!(window.queue_keystroke(printable));
            assert!(window.queue_keystroke(Keystroke::parse("left").unwrap()));
        })
    })?;
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| window.read(cx).unwrap().0.clone()),
        vec![Some("É".into()), Some(long_text), None]
    );
    Ok(())
}

#[test]
fn application_accepts_an_empty_app_and_rejects_invalid_windows() {
    Application::headless().run(|cx| {
        let invalid = Bounds::new(point(px(0.0), px(0.0)), size(px(-1.0), px(10.0)));
        let result = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(invalid)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| gpui::Empty),
        );
        assert!(result.is_err());
        assert!(Keystroke::parse("ctrl-ctrl-k").is_err());
    });
}
