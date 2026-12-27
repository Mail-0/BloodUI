use gpui::{
    actions, div, point, prelude::*, px, rgb, size, App, Application, Bounds, Context, KeyBinding,
    Modifiers, MouseButton, TestAppContext, Window, WindowBounds, WindowHandle, WindowOptions,
};

actions!(counter, [Increment]);

#[derive(Default)]
struct Counter(usize);

impl Counter {
    fn increment(&mut self, cx: &mut Context<Self>) {
        self.0 += 1;
        cx.notify();
    }
}

impl Render for Counter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .bg(rgb(0x172131))
            .text_color(rgb(0xffffff))
            .on_action(cx.listener(|counter, _: &Increment, _, cx| counter.increment(cx)))
            .child(
                div()
                    .id("increment")
                    .p_4()
                    .rounded_md()
                    .bg(rgb(0x225593))
                    .on_click(cx.listener(|counter, _, _, cx| counter.increment(cx)))
                    .child(format!("Count: {}", self.0)),
            )
    }
}

fn open(cx: &mut App) -> WindowHandle<Counter> {
    cx.bind_keys([KeyBinding::new("enter", Increment, None)]);
    let bounds = Bounds::centered(None, size(px(320.0), px(180.0)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        |_, cx| cx.new(|_| Counter::default()),
    )
    .expect("open counter")
}

fn main() {
    if std::env::args().any(|arg| arg == "--headless") {
        let cx = TestAppContext::new();
        let handle = cx.update(open);
        cx.update(|cx| {
            handle.update_window(cx, |window, _| {
                let bounds = window.element_bounds("increment").expect("laid-out button");
                let inside = point(bounds.origin.x + px(1.0), bounds.origin.y + px(1.0));
                assert!(window.queue_mouse_down(inside, MouseButton::Left, Modifiers::default()));
                assert!(window.queue_mouse_up(inside, MouseButton::Left, Modifiers::default()));
            })
        })
        .expect("enqueue click");
        cx.run_until_parked();
        assert_eq!(cx.read(|cx| handle.read(cx).unwrap().0), 1);
        println!("Count: 1");
    } else {
        let smoke = std::env::args().any(|arg| arg == "--smoke");
        Application::new().run(move |cx| {
            open(cx);
            if smoke {
                cx.quit();
            }
        });
    }
}
