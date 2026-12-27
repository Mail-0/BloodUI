use std::cell::Cell;
use std::rc::Rc;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct NodeStyle {
    pub width: f32,
    pub height: f32,
    pub width_kind: u32,
    pub height_kind: u32,
    pub flags: u32,
    pub background: u32,
    pub text_color: u32,
    pub border_color: u32,
    pub gap: f32,
    pub padding_x: f32,
    pub padding_y: f32,
    pub margin: f32,
    pub border: f32,
    pub radius: f32,
    pub text_size: f32,
    pub grow: f32,
    pub shrink: f32,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            width_kind: 0,
            height_kind: 0,
            flags: 0,
            background: 0,
            text_color: 0,
            border_color: 0,
            gap: 0.0,
            padding_x: 0.0,
            padding_y: 0.0,
            margin: 0.0,
            border: 0.0,
            radius: 0.0,
            text_size: 0.0,
            grow: 0.0,
            shrink: 1.0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextMetrics {
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
    pub lines: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapedGlyph {
    pub byte_index: u64,
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct Event {
    pub kind: u32,
    pub detail: u32,
    pub modifiers: u32,
    pub x: f32,
    pub y: f32,
    pub key_len: u64,
    pub text_len: u64,
}

extern "C" {
    fn bloodui_cabi_shape_text(
        engine: u64,
        window: u64,
        bytes: *const u8,
        len: usize,
        font_size: f32,
        glyphs: *mut ShapedGlyph,
        capacity: usize,
    ) -> u64;
    fn blood_thread_enter() -> i32;
    fn blood_thread_leave();
    fn bloodui_cabi_version() -> u32;
    fn bloodui_cabi_engine_new() -> u64;
    fn bloodui_cabi_engine_free(engine: u64) -> bool;
    fn bloodui_cabi_window_new(
        engine: u64,
        width: f32,
        height: f32,
        scale: f32,
        kind: u32,
        title: *const u8,
        len: usize,
    ) -> u64;
    fn bloodui_cabi_window_free(engine: u64, window: u64) -> bool;
    fn bloodui_cabi_window_resize(engine: u64, window: u64, width: f32, height: f32) -> bool;
    fn bloodui_cabi_window_set_title(
        engine: u64,
        window: u64,
        title: *const u8,
        len: usize,
    ) -> bool;
    fn bloodui_cabi_window_set_scale_factor(engine: u64, window: u64, scale: f32) -> bool;
    fn bloodui_cabi_window_viewport(engine: u64, window: u64, out: *mut Rect) -> bool;
    fn bloodui_cabi_frame_begin(engine: u64, window: u64) -> bool;
    fn bloodui_cabi_node_push(
        engine: u64,
        window: u64,
        parent: u64,
        style: *const NodeStyle,
        text: *const u8,
        len: usize,
        hitbox_id: u64,
    ) -> u64;
    fn bloodui_cabi_frame_end(engine: u64, window: u64) -> bool;
    fn bloodui_cabi_present(engine: u64, window: u64) -> bool;
    fn bloodui_cabi_node_bounds(engine: u64, window: u64, node: u64, out: *mut Rect) -> bool;
    fn bloodui_cabi_scene_batch_count(engine: u64, window: u64) -> u64;
    fn bloodui_cabi_scene_quad_count(engine: u64, window: u64) -> u64;
    fn bloodui_cabi_hit_test(engine: u64, window: u64, x: f32, y: f32) -> u64;
    fn bloodui_cabi_push_mouse_event(engine: u64, window: u64, event: *const Event) -> bool;
    fn bloodui_cabi_push_key_event(
        engine: u64,
        window: u64,
        kind: u32,
        modifiers: u32,
        detail: u32,
        bytes: *const u8,
        len: usize,
        text: *const u8,
        text_len: usize,
    ) -> bool;
    fn bloodui_cabi_poll_event(
        engine: u64,
        window: u64,
        wait_ms: u64,
        out: *mut Event,
        key: *mut u8,
        cap: usize,
    ) -> u32;
    fn bloodui_cabi_measure_text(
        engine: u64,
        window: u64,
        bytes: *const u8,
        len: usize,
        font_size: f32,
        wrap_width: f32,
        out: *mut TextMetrics,
    ) -> bool;
}

thread_local! { static ENGINES: Cell<usize> = const { Cell::new(0) }; }

pub(crate) struct Engine(u64);

impl Engine {
    pub fn new() -> Rc<Self> {
        ENGINES.with(|count| {
            if count.get() == 0 {
                unsafe { blood_thread_enter() };
            }
            count.set(count.get() + 1);
        });
        let engine = Self(unsafe { bloodui_cabi_engine_new() });
        assert!(
            engine.0 != 0 && unsafe { bloodui_cabi_version() } == 2,
            "cannot initialize BloodUI ABI v2"
        );
        Rc::new(engine)
    }

    pub fn open(
        self: &Rc<Self>,
        width: f32,
        height: f32,
        scale: f32,
        kind: u32,
        title: &str,
    ) -> Option<HostWindow> {
        let id = unsafe {
            bloodui_cabi_window_new(
                self.0,
                width,
                height,
                scale,
                kind,
                title.as_ptr(),
                title.len(),
            )
        };
        (id != 0).then(|| HostWindow {
            engine: self.clone(),
            id,
        })
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { bloodui_cabi_engine_free(self.0) };
        }
        ENGINES.with(|count| {
            count.set(count.get() - 1);
            if count.get() == 0 {
                unsafe { blood_thread_leave() };
            }
        });
    }
}

pub(crate) struct HostWindow {
    engine: Rc<Engine>,
    pub id: u64,
}

impl Drop for HostWindow {
    fn drop(&mut self) {
        unsafe { bloodui_cabi_window_free(self.engine.0, self.id) };
    }
}

impl HostWindow {
    pub fn shape_text(&self, text: &str, font_size: f32) -> Vec<ShapedGlyph> {
        let mut glyphs = vec![ShapedGlyph::default(); text.len()];
        let shape = |buffer: &mut [ShapedGlyph]| unsafe {
            bloodui_cabi_shape_text(
                self.engine.0,
                self.id,
                text.as_ptr(),
                text.len(),
                font_size,
                buffer.as_mut_ptr(),
                buffer.len(),
            ) as usize
        };
        let count = shape(&mut glyphs);
        if count > glyphs.len() {
            glyphs.resize(count, ShapedGlyph::default());
            let count = shape(&mut glyphs);
            glyphs.truncate(count);
        } else {
            glyphs.truncate(count);
        }
        glyphs
    }

    pub fn viewport(&self) -> Rect {
        let mut out = Rect::default();
        unsafe { bloodui_cabi_window_viewport(self.engine.0, self.id, &mut out) };
        out
    }

    pub fn resize(&self, width: f32, height: f32) -> bool {
        unsafe { bloodui_cabi_window_resize(self.engine.0, self.id, width, height) }
    }

    pub fn set_title(&self, title: &str) -> bool {
        unsafe {
            bloodui_cabi_window_set_title(self.engine.0, self.id, title.as_ptr(), title.len())
        }
    }

    pub fn set_scale(&self, scale: f32) -> bool {
        unsafe { bloodui_cabi_window_set_scale_factor(self.engine.0, self.id, scale) }
    }

    pub fn begin(&self) -> bool {
        unsafe { bloodui_cabi_frame_begin(self.engine.0, self.id) }
    }

    pub fn submit(&self, parent: u64, style: &NodeStyle, text: &str, hitbox: u64) -> u64 {
        unsafe {
            bloodui_cabi_node_push(
                self.engine.0,
                self.id,
                parent,
                style,
                text.as_ptr(),
                text.len(),
                hitbox,
            )
        }
    }

    pub fn end(&self) -> bool {
        unsafe { bloodui_cabi_frame_end(self.engine.0, self.id) }
    }

    pub fn present(&self) -> bool {
        unsafe { bloodui_cabi_present(self.engine.0, self.id) }
    }

    pub fn node_bounds(&self, node: u64) -> Option<Rect> {
        let mut out = Rect::default();
        unsafe { bloodui_cabi_node_bounds(self.engine.0, self.id, node, &mut out) }.then_some(out)
    }

    pub fn scene_counts(&self) -> (u64, u64) {
        unsafe {
            (
                bloodui_cabi_scene_batch_count(self.engine.0, self.id),
                bloodui_cabi_scene_quad_count(self.engine.0, self.id),
            )
        }
    }

    pub fn hit_test(&self, x: f32, y: f32) -> u64 {
        unsafe { bloodui_cabi_hit_test(self.engine.0, self.id, x, y) }
    }

    pub fn push_mouse(&self, event: Event) -> bool {
        unsafe { bloodui_cabi_push_mouse_event(self.engine.0, self.id, &event) }
    }

    pub fn push_key(&self, kind: u32, modifiers: u32, detail: u32, key: &str, text: &str) -> bool {
        unsafe {
            bloodui_cabi_push_key_event(
                self.engine.0,
                self.id,
                kind,
                modifiers,
                detail,
                key.as_ptr(),
                key.len(),
                text.as_ptr(),
                text.len(),
            )
        }
    }

    pub fn poll(&self, wait: u64) -> Option<(Event, String, Option<String>)> {
        let mut event = Event::default();
        let mut short = [0_u8; 64];
        let read = |event: &mut Event, buf: &mut [u8], wait| unsafe {
            bloodui_cabi_poll_event(
                self.engine.0,
                self.id,
                wait,
                event,
                buf.as_mut_ptr(),
                buf.len(),
            )
        };
        let decode = |event: Event, bytes: &[u8]| {
            let key_end = event.key_len as usize;
            let text_end = key_end + event.text_len as usize;
            let key = std::str::from_utf8(bytes.get(..key_end)?).ok()?.to_owned();
            let text = std::str::from_utf8(bytes.get(key_end..text_end)?).ok()?;
            Some((event, key, (!text.is_empty()).then(|| text.to_owned())))
        };
        match read(&mut event, &mut short, wait) {
            1 => decode(event, &short),
            2 => {
                let mut long = vec![0; (event.key_len + event.text_len) as usize];
                if read(&mut event, &mut long, 0) != 1 {
                    return None;
                }
                decode(event, &long)
            }
            _ => None,
        }
    }

    pub fn measure_text(&self, text: &str, font_size: f32, wrap: f32) -> Option<TextMetrics> {
        let mut out = TextMetrics::default();
        unsafe {
            bloodui_cabi_measure_text(
                self.engine.0,
                self.id,
                text.as_ptr(),
                text.len(),
                font_size,
                wrap,
                &mut out,
            )
        }
        .then_some(out)
    }
}
