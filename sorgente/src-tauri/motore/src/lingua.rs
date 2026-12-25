//! Lingua dei messaggi: italiano o inglese.
use std::sync::atomic::{AtomicBool, Ordering};

static INGLESE: AtomicBool = AtomicBool::new(false);

pub fn imposta(lingua: &str) {
    INGLESE.store(lingua != "it", Ordering::Relaxed);
}

pub fn corrente() -> &'static str {
    if INGLESE.load(Ordering::Relaxed) { "en" } else { "it" }
}

pub fn tr(it: &str, en: &str) -> String {
    if INGLESE.load(Ordering::Relaxed) { en.into() } else { it.into() }
}
