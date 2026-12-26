//! Motore di Universal Backup. Non dipende dall'interfaccia: lo usano la finestra, i backup pianificati
//! e, in futuro, l'agente collegato alla console centrale.

pub mod archivio;
pub mod backup;
pub mod clone;
pub mod contenuto;
pub mod immagine;
pub mod lingua;
pub mod modelli;
pub mod piano;
pub mod protezione;
pub mod ripristino;
pub mod scansione;

use std::sync::atomic::{AtomicBool, Ordering};

pub type Esito<T> = Result<T, String>;

/// Come il motore comunica avanzamento e avvisi a chi lo usa, e come chi lo usa può fermarlo.
pub trait Osservatore {
    fn fase(&self, _fase: &str, _file_totali: u64, _byte_totali: u64) {}
    fn avanza(&self, _file_corrente: &str, _file: u64, _byte: u64) {}
    fn annullato(&self) -> bool {
        false
    }
}

/// Osservatore minimo, per i test e per l'uso da riga di comando.
#[derive(Default)]
pub struct Silenzioso {
    pub ferma: AtomicBool,
}

impl Osservatore for Silenzioso {
    fn annullato(&self) -> bool {
        self.ferma.load(Ordering::Relaxed)
    }
}

/// Messaggio con cui terminano le operazioni interrotte dall'utente.
pub const ANNULLATO: &str = "__annullato__";
