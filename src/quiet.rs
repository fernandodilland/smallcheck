//! While the cases run, their panics are not printed: there can be thousands, and only the
//! smallest one matters.

use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind, set_hook, take_hook};
use std::sync::Once;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panics {
    Print,
    Ignore,
    Keep,
}

thread_local! {
    static PANICS: Cell<Panics> = const { Cell::new(Panics::Print) };
    static MESSAGE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Ignores the panics of this thread until it is dropped.
pub(crate) struct Quiet(Panics);

impl Quiet {
    pub fn new() -> Self {
        static HOOK: Once = Once::new();
        HOOK.call_once(|| {
            let before = take_hook();
            set_hook(Box::new(move |info| match PANICS.get() {
                Panics::Print => before(info),
                Panics::Ignore => {}
                Panics::Keep => MESSAGE.set(Some(info.to_string())),
            }));
        });
        Self(PANICS.replace(Panics::Ignore))
    }
}

impl Drop for Quiet {
    fn drop(&mut self) {
        PANICS.set(self.0);
    }
}

/// The message of the panic, if there is one.
pub(crate) fn message(run: impl FnOnce()) -> Option<String> {
    let _quiet = Quiet::new();
    PANICS.set(Panics::Keep);
    let payload = catch_unwind(AssertUnwindSafe(run)).err()?;
    // There is none if someone changed the hook after us.
    let message = MESSAGE.take().or_else(|| {
        let text = payload.downcast_ref::<String>().cloned();
        text.or_else(|| payload.downcast_ref::<&str>().map(ToString::to_string))
    });
    Some(message.unwrap_or_else(|| "panicked".to_owned()))
}

/// Whether it panics.
pub(crate) fn fails(run: impl FnOnce()) -> bool {
    let _quiet = Quiet::new();
    catch_unwind(AssertUnwindSafe(run)).is_err()
}
