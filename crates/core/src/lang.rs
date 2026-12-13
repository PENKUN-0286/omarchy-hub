//! Interface language for the few messages the core builds itself (set by the app).

use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

/// `"en"` selects English; anything else is Japanese.
pub fn set(code: &str) {
    ENGLISH.store(code == "en", Ordering::Relaxed);
}

pub fn is_en() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}
