use std::{
    cell::RefCell,
    future::Future,
    pin::Pin,
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    task::{Context, Poll, Wake, Waker},
    thread,
};

struct Output<T> {
    value: Option<T>,
    waiter: Option<Waker>,
}

struct State<T> {
    output: Mutex<Output<T>>,
    canceled: AtomicBool,
}

impl<T> State<T> {
    fn new() -> Self {
        Self {
            output: Mutex::new(Output {
                value: None,
                waiter: None,
            }),
            canceled: AtomicBool::new(false),
        }
    }

    fn finish(&self, value: T) {
        let waiter = {
            let mut output = self.output.lock().unwrap();
            output.value = Some(value);
            output.waiter.take()
        };
        if let Some(waiter) = waiter {
            waiter.wake();
        }
    }
}

#[must_use]
pub struct Task<T> {
    state: Arc<State<T>>,
    detached: bool,
}

impl<T> Task<T> {
    fn pending() -> Self {
        Self {
            state: Arc::new(State::new()),
            detached: false,
        }
    }
    pub fn ready(value: T) -> Self {
        let task = Self::pending();
        task.state.finish(value);
        task
    }
    pub fn detach(mut self) {
        self.detached = true;
    }
}

impl<T> Future for Task<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut output = self.state.output.lock().unwrap();
        if let Some(value) = output.value.take() {
            return Poll::Ready(value);
        }
        output.waiter = Some(cx.waker().clone());
        Poll::Pending
    }
}

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        if !self.detached {
            self.state.canceled.store(true, Ordering::Release);
        }
    }
}

struct Signal(AtomicBool);

impl Wake for Signal {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.store(true, Ordering::Release);
    }
}

struct Work {
    poll: Pin<Box<dyn Future<Output = ()>>>,
    active: Box<dyn Fn() -> bool>,
    ready: Arc<Signal>,
}

#[derive(Clone, Default)]
pub struct ForegroundExecutor {
    jobs: Rc<RefCell<Vec<Work>>>,
}

impl ForegroundExecutor {
    pub fn spawn<T: 'static>(&self, future: impl Future<Output = T> + 'static) -> Task<T> {
        let task = Task::pending();
        let state = task.state.clone();
        let cancel = state.clone();
        self.jobs.borrow_mut().push(Work {
            poll: Box::pin(async move {
                state.finish(future.await);
            }),
            active: Box::new(move || !cancel.canceled.load(Ordering::Acquire)),
            ready: Arc::new(Signal(AtomicBool::new(true))),
        });
        task
    }

    pub fn run_until_parked(&self) {
        loop {
            let work = std::mem::take(&mut *self.jobs.borrow_mut());
            let mut pending = Vec::new();
            for mut job in work {
                if !(job.active)() {
                    continue;
                }
                if job.ready.0.swap(false, Ordering::AcqRel) {
                    let waker = Waker::from(job.ready.clone());
                    if job
                        .poll
                        .as_mut()
                        .poll(&mut Context::from_waker(&waker))
                        .is_ready()
                    {
                        continue;
                    }
                }
                pending.push(job);
            }
            let mut jobs = self.jobs.borrow_mut();
            jobs.extend(pending);
            if !jobs.iter().any(|job| job.ready.0.load(Ordering::Acquire)) {
                break;
            }
        }
    }
}

struct ThreadSignal(thread::Thread);

impl Wake for ThreadSignal {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

#[derive(Clone, Default)]
pub struct BackgroundExecutor;

impl BackgroundExecutor {
    pub fn spawn<T: Send + 'static>(
        &self,
        future: impl Future<Output = T> + Send + 'static,
    ) -> Task<T> {
        let task = Task::pending();
        let state = task.state.clone();
        thread::spawn(move || {
            let mut future = std::pin::pin!(future);
            let waker = Waker::from(Arc::new(ThreadSignal(thread::current())));
            let mut cx = Context::from_waker(&waker);
            while !state.canceled.load(Ordering::Acquire) {
                if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                    state.finish(value);
                    return;
                }
                thread::park_timeout(std::time::Duration::from_millis(100));
            }
        });
        task
    }

    pub fn block<T>(&self, future: impl Future<Output = T>) -> T {
        let mut future = std::pin::pin!(future);
        let waker = Waker::from(Arc::new(ThreadSignal(thread::current())));
        let mut cx = Context::from_waker(&waker);
        loop {
            if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
                return value;
            }
            thread::park();
        }
    }
}
