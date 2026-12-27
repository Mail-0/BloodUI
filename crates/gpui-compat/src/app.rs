use crate::{
    ffi::Engine, px, size, AnyView, BackgroundExecutor, FocusHandle, ForegroundExecutor,
    KeyBinding, Pixels, Render, SharedString, Size, Task, Window, WindowBounds, WindowHandle,
    WindowOptions,
};
use anyhow::{anyhow, ensure, Result};
use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    future::Future,
    marker::PhantomData,
    ops::{Deref, DerefMut},
    panic::{catch_unwind, resume_unwind, AssertUnwindSafe},
    rc::{Rc, Weak},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct EntityId(u64);

pub struct Entity<T> {
    identity: Rc<EntityId>,
    marker: PhantomData<fn() -> T>,
}

impl<T> Clone for Entity<T> {
    fn clone(&self) -> Self {
        Self {
            identity: self.identity.clone(),
            marker: PhantomData,
        }
    }
}

impl<T> PartialEq for Entity<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.identity, &other.identity)
    }
}
impl<T> Eq for Entity<T> {}

impl<T: 'static> Entity<T> {
    pub fn entity_id(&self) -> EntityId {
        *self.identity
    }
    pub fn downgrade(&self) -> WeakEntity<T> {
        WeakEntity {
            identity: Rc::downgrade(&self.identity),
            marker: PhantomData,
        }
    }
    pub fn read<'a>(&self, cx: &'a App) -> &'a T {
        let slot = &cx.entities[&self.entity_id()];
        assert!(
            slot.identity.ptr_eq(&Rc::downgrade(&self.identity)),
            "entity belongs to another app"
        );
        slot.value.downcast_ref().expect("entity type mismatch")
    }
    pub fn update<R>(&self, cx: &mut App, update: impl FnOnce(&mut T, &mut Context<T>) -> R) -> R {
        let id = self.entity_id();
        assert!(
            cx.entities
                .get(&id)
                .is_some_and(|slot| slot.identity.ptr_eq(&Rc::downgrade(&self.identity))),
            "entity is already updating or belongs to another app"
        );
        let mut slot = cx.entities.remove(&id).unwrap();
        let result = catch_unwind(AssertUnwindSafe(|| {
            let model = slot.value.downcast_mut().expect("entity type mismatch");
            update(
                model,
                &mut Context {
                    app: cx,
                    this: self.clone(),
                },
            )
        }));
        cx.entities.insert(id, slot);
        result.unwrap_or_else(|panic| resume_unwind(panic))
    }
}

pub struct WeakEntity<T> {
    identity: Weak<EntityId>,
    marker: PhantomData<fn() -> T>,
}

impl<T> Clone for WeakEntity<T> {
    fn clone(&self) -> Self {
        Self {
            identity: self.identity.clone(),
            marker: PhantomData,
        }
    }
}

impl<T: 'static> WeakEntity<T> {
    pub fn upgrade(&self) -> Option<Entity<T>> {
        Some(Entity {
            identity: self.identity.upgrade()?,
            marker: PhantomData,
        })
    }
    pub fn update<R, C: AppContext>(
        &self,
        cx: &mut C,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Result<R>
    where
        C::Result<R>: ContextResult<R>,
    {
        let entity = self
            .upgrade()
            .ok_or_else(|| anyhow!("entity was released"))?;
        cx.update_entity(&entity, update).into_result()
    }
}

pub trait ContextResult<T> {
    fn into_result(self) -> Result<T>;
}
impl<T> ContextResult<T> for T {
    fn into_result(self) -> Result<T> {
        Ok(self)
    }
}
impl<T> ContextResult<T> for Result<T> {
    fn into_result(self) -> Result<T> {
        self
    }
}

struct EntitySlot {
    value: Box<dyn Any>,
    identity: Weak<EntityId>,
}

pub trait AppContext {
    type Result<T>;
    #[allow(clippy::wrong_self_convention)]
    fn new<T: 'static>(
        &mut self,
        build: impl FnOnce(&mut Context<T>) -> T,
    ) -> Self::Result<Entity<T>>;
    fn update_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Self::Result<R>;
}

pub struct Context<'a, T> {
    app: &'a mut App,
    this: Entity<T>,
}

impl<T> Deref for Context<'_, T> {
    type Target = App;
    fn deref(&self) -> &App {
        self.app
    }
}

impl<T> DerefMut for Context<'_, T> {
    fn deref_mut(&mut self) -> &mut App {
        self.app
    }
}

impl<T: 'static> Context<'_, T> {
    pub fn entity(&self) -> Entity<T> {
        self.this.clone()
    }
    pub fn entity_id(&self) -> EntityId {
        self.this.entity_id()
    }
    pub fn weak_entity(&self) -> WeakEntity<T> {
        self.this.downgrade()
    }

    pub fn notify(&mut self) {
        self.app.notify(self.this.entity_id());
    }

    pub fn listener<E: ?Sized>(
        &self,
        listener: impl Fn(&mut T, &E, &mut Window, &mut Context<T>) + 'static,
    ) -> impl Fn(&E, &mut Window, &mut App) + 'static {
        let view = self.weak_entity();
        move |event, window, cx| {
            if let Some(view) = view.upgrade() {
                view.update(cx, |state, cx| listener(state, event, window, cx));
            }
        }
    }

    pub fn spawn<F, R>(&self, future: F) -> Task<R>
    where
        F: AsyncFnOnce(WeakEntity<T>, &mut AsyncApp) -> R + 'static,
        R: 'static,
    {
        let this = self.weak_entity();
        self.app.spawn(async move |cx| future(this, cx).await)
    }

    pub fn observe<S: 'static>(
        &mut self,
        entity: &Entity<S>,
        callback: impl Fn(&mut T, Entity<S>, &mut Context<T>) + 'static,
    ) -> Subscription {
        let target = self.weak_entity();
        let source = entity.downgrade();
        self.app
            .subscribe_effect(entity.entity_id(), TypeId::of::<()>(), move |_, cx| {
                if let (Some(target), Some(source)) = (target.upgrade(), source.upgrade()) {
                    target.update(cx, |state, cx| callback(state, source, cx));
                }
            })
    }

    pub fn subscribe<S: EventEmitter<E>, E: 'static>(
        &mut self,
        entity: &Entity<S>,
        callback: impl Fn(&mut T, Entity<S>, &E, &mut Context<T>) + 'static,
    ) -> Subscription {
        let target = self.weak_entity();
        let source = entity.downgrade();
        self.app
            .subscribe_effect(entity.entity_id(), TypeId::of::<E>(), move |event, cx| {
                if let (Some(target), Some(source), Some(event)) =
                    (target.upgrade(), source.upgrade(), event.downcast_ref())
                {
                    target.update(cx, |state, cx| callback(state, source, event, cx));
                }
            })
    }

    pub fn emit<E: 'static>(&mut self, event: E)
    where
        T: EventEmitter<E>,
    {
        self.app
            .effects
            .push_back((self.this.entity_id(), Box::new(event)));
    }
}

impl<T: 'static> AppContext for Context<'_, T> {
    type Result<R> = R;
    fn new<S: 'static>(&mut self, build: impl FnOnce(&mut Context<S>) -> S) -> Entity<S> {
        self.app.new(build)
    }
    fn update_entity<S: 'static, R>(
        &mut self,
        entity: &Entity<S>,
        update: impl FnOnce(&mut S, &mut Context<S>) -> R,
    ) -> R {
        entity.update(self.app, update)
    }
}

pub trait EventEmitter<E>: 'static {}

#[must_use]
pub struct Subscription {
    active: Option<Rc<Cell<bool>>>,
}

impl Subscription {
    pub fn detach(mut self) {
        self.active.take();
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(active) = &self.active {
            active.set(false);
        }
    }
}

type EffectListener = Box<dyn Fn(&dyn Any, &mut App)>;
type Effects = HashMap<(EntityId, TypeId), Vec<(Rc<Cell<bool>>, EffectListener)>>;

pub struct App {
    engine: Rc<Engine>,
    owner: Weak<RefCell<Self>>,
    headless: bool,
    quitting: bool,
    next_entity: u64,
    next_focus: u64,
    entities: HashMap<EntityId, EntitySlot>,
    windows: BTreeMap<u64, (Window, AnyView)>,
    dirty: bool,
    pub(crate) bindings: Vec<KeyBinding>,
    foreground: ForegroundExecutor,
    background: BackgroundExecutor,
    listeners: Effects,
    effects: VecDeque<(EntityId, Box<dyn Any>)>,
    notifications: HashSet<EntityId>,
}

impl App {
    fn create(headless: bool) -> Rc<RefCell<Self>> {
        Rc::new_cyclic(|owner| {
            RefCell::new(Self {
                engine: Engine::new(),
                owner: owner.clone(),
                headless,
                quitting: false,
                next_entity: 0,
                next_focus: 0,
                entities: HashMap::new(),
                windows: BTreeMap::new(),
                dirty: false,
                bindings: Vec::new(),
                foreground: ForegroundExecutor::default(),
                background: BackgroundExecutor,
                listeners: HashMap::new(),
                effects: VecDeque::new(),
                notifications: HashSet::new(),
            })
        })
    }

    pub fn open_window<V: Render>(
        &mut self,
        options: WindowOptions,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
    ) -> Result<WindowHandle<V>> {
        ensure!(!self.quitting, "application is quitting");
        let mode = options
            .window_bounds
            .unwrap_or_else(|| WindowBounds::centered(None, size(px(800.0), px(600.0)), self));
        let bounds = mode.get_bounds();
        let title = options
            .titlebar
            .and_then(|title| title.title)
            .unwrap_or_else(|| SharedString::from("BloodUI"));
        let kind = if self.headless {
            0
        } else if matches!(mode, WindowBounds::Fullscreen(_)) {
            2
        } else {
            1
        };
        let host = self
            .engine
            .open(bounds.size.width.0, bounds.size.height.0, 1.0, kind, &title)
            .ok_or_else(|| anyhow!("BloodUI could not open a window"))?;
        let mut window = Window::new(host);
        let root = build(&mut window, self);
        let view = AnyView::from(root.clone());
        window.draw(&view, self)?;
        let id = window.id();
        self.windows.insert(id, (window, view));
        Ok(WindowHandle::new(id, root.downgrade(), self.owner.clone()))
    }

    pub(crate) fn with_window<R>(
        &mut self,
        id: u64,
        update: impl FnOnce(&mut Window, &AnyView, &mut App) -> Result<R>,
    ) -> Result<R> {
        let (mut window, view) = self
            .windows
            .remove(&id)
            .ok_or_else(|| anyhow!("window is closed or already updating"))?;
        let result = catch_unwind(AssertUnwindSafe(|| update(&mut window, &view, self)));
        if !window.closed() {
            self.windows.insert(id, (window, view));
        }
        result.unwrap_or_else(|panic| resume_unwind(panic))
    }

    pub(crate) fn window(&self, id: u64) -> Option<&Window> {
        self.windows.get(&id).map(|(window, _)| window)
    }
    pub(crate) fn primary_viewport(&self) -> Size<Pixels> {
        size(px(1024.0), px(768.0))
    }
    pub fn activate(&self, _ignoring_other_apps: bool) {}
    pub fn quit(&mut self) {
        self.quitting = true;
    }

    pub fn focus_handle(&mut self) -> FocusHandle {
        self.next_focus += 1;
        FocusHandle::new(self.next_focus, self.owner.clone())
    }

    pub fn bind_keys(&mut self, bindings: impl IntoIterator<Item = KeyBinding>) {
        self.bindings.extend(bindings);
    }
    pub fn refresh_windows(&mut self) {
        self.dirty = true;
    }

    pub fn background_executor(&self) -> &BackgroundExecutor {
        &self.background
    }
    pub fn foreground_executor(&self) -> &ForegroundExecutor {
        &self.foreground
    }
    pub fn background_spawn<T: Send + 'static>(
        &self,
        future: impl Future<Output = T> + Send + 'static,
    ) -> Task<T> {
        self.background.spawn(future)
    }

    pub fn to_async(&self) -> AsyncApp {
        AsyncApp {
            owner: self.owner.clone(),
        }
    }
    pub fn spawn<F, R>(&self, future: F) -> Task<R>
    where
        F: AsyncFnOnce(&mut AsyncApp) -> R + 'static,
        R: 'static,
    {
        let mut cx = self.to_async();
        self.foreground.spawn(async move { future(&mut cx).await })
    }

    pub(crate) fn owns(&self, owner: &Weak<RefCell<Self>>) -> bool {
        owner.ptr_eq(&self.owner)
    }

    fn subscribe_effect(
        &mut self,
        id: EntityId,
        kind: TypeId,
        listener: impl Fn(&dyn Any, &mut App) + 'static,
    ) -> Subscription {
        let active = Rc::new(Cell::new(true));
        self.listeners
            .entry((id, kind))
            .or_default()
            .push((active.clone(), Box::new(listener)));
        Subscription {
            active: Some(active),
        }
    }

    pub fn notify(&mut self, id: EntityId) {
        self.dirty = true;
        if self.notifications.insert(id) {
            self.effects.push_back((id, Box::new(Notified)));
        }
    }

    fn flush_effects(&mut self) {
        while let Some((id, event)) = self.effects.pop_front() {
            let kind = if event.is::<Notified>() {
                TypeId::of::<()>()
            } else {
                (*event).type_id()
            };
            let key = (id, kind);
            let mut callbacks = self.listeners.remove(&key).unwrap_or_default();
            callbacks.retain(|(active, _)| active.get());
            for (active, callback) in &callbacks {
                if active.get() {
                    callback(&*event, self);
                }
            }
            self.listeners
                .entry(key)
                .or_default()
                .splice(..0, callbacks);
        }
        self.notifications.clear();
        self.entities
            .retain(|_, slot| slot.identity.strong_count() > 0);
        self.listeners
            .retain(|(id, _), callbacks| self.entities.contains_key(id) && !callbacks.is_empty());
    }

    fn tick(&mut self, wait: u64) -> Result<()> {
        self.flush_effects();
        let ids: Vec<_> = self.windows.keys().copied().collect();
        for (index, &id) in ids.iter().enumerate() {
            if !self.windows.contains_key(&id) {
                continue;
            }
            self.with_window(id, |window, _, app| {
                window.pump(app, if index == 0 { wait } else { 0 })
            })?;
        }
        self.flush_effects();
        let dirty = std::mem::take(&mut self.dirty);
        for id in ids {
            if self.windows.contains_key(&id) {
                self.with_window(id, |window, root, app| {
                    if dirty || window.needs_frame() {
                        window.draw(root, app)?;
                    }
                    Ok(())
                })?;
            }
        }
        Ok(())
    }
}

struct Notified;

impl AppContext for App {
    type Result<T> = T;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        let entity = Entity {
            identity: Rc::new(id),
            marker: PhantomData,
        };
        let value = build(&mut Context {
            app: self,
            this: entity.clone(),
        });
        self.entities.insert(
            id,
            EntitySlot {
                value: Box::new(value),
                identity: Rc::downgrade(&entity.identity),
            },
        );
        entity
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        entity.update(self, update)
    }
}

#[derive(Clone)]
pub struct AsyncApp {
    owner: Weak<RefCell<App>>,
}

impl AsyncApp {
    pub fn update<R>(&self, update: impl FnOnce(&mut App) -> R) -> Result<R> {
        let app = self
            .owner
            .upgrade()
            .ok_or_else(|| anyhow!("application was released"))?;
        let mut app = app.try_borrow_mut()?;
        Ok(update(&mut app))
    }
}

impl AppContext for AsyncApp {
    type Result<T> = Result<T>;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Result<Entity<T>> {
        self.update(|app| app.new(build))
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> Result<R> {
        self.update(|app| entity.update(app, update))
    }
}

pub struct Application(Rc<RefCell<App>>);

impl Default for Application {
    fn default() -> Self {
        Self::new()
    }
}

impl Application {
    pub fn new() -> Self {
        Self(App::create(false))
    }
    pub fn headless() -> Self {
        Self(App::create(true))
    }

    pub fn run(self, launch: impl FnOnce(&mut App) + 'static) {
        launch(&mut self.0.borrow_mut());
        let (headless, foreground) = {
            let app = self.0.borrow();
            (app.headless, app.foreground.clone())
        };
        loop {
            foreground.run_until_parked();
            let mut app = self.0.borrow_mut();
            if app.quitting {
                break;
            }
            app.tick(if headless { 0 } else { 16 })
                .expect("BloodUI frame failed");
            if headless || app.windows.is_empty() {
                break;
            }
        }
    }
}

#[derive(Clone)]
pub struct TestAppContext {
    app: Rc<RefCell<App>>,
}

impl Default for TestAppContext {
    fn default() -> Self {
        Self::new()
    }
}

impl TestAppContext {
    pub fn new() -> Self {
        Self {
            app: App::create(true),
        }
    }
    pub fn update<R>(&self, update: impl FnOnce(&mut App) -> R) -> R {
        let result = update(&mut self.app.borrow_mut());
        self.app.borrow_mut().flush_effects();
        result
    }
    pub fn read<R>(&self, read: impl FnOnce(&App) -> R) -> R {
        read(&self.app.borrow())
    }
    pub fn add_window<V: Render>(
        &mut self,
        build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
    ) -> WindowHandle<V> {
        self.update(|cx| {
            cx.open_window(WindowOptions::default(), |window, app| {
                app.new(|cx| build(window, cx))
            })
        })
        .expect("open headless BloodUI window")
    }
    pub fn run_until_parked(&self) {
        let foreground = self.app.borrow().foreground.clone();
        foreground.run_until_parked();
        self.app
            .borrow_mut()
            .tick(0)
            .expect("BloodUI test frame failed");
    }
}

impl AppContext for TestAppContext {
    type Result<T> = T;
    fn new<T: 'static>(&mut self, build: impl FnOnce(&mut Context<T>) -> T) -> Entity<T> {
        self.update(|app| app.new(build))
    }
    fn update_entity<T: 'static, R>(
        &mut self,
        entity: &Entity<T>,
        update: impl FnOnce(&mut T, &mut Context<T>) -> R,
    ) -> R {
        self.update(|app| entity.update(app, update))
    }
}
