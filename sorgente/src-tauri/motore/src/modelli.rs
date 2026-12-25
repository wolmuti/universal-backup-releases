//! Dati scambiati con l'interfaccia (e, in futuro, con la console). I nomi dei campi fanno parte del formato.
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Full,
    Incrementale,
    Differenziale,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Origine {
    #[default]
    File,
    Disco,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Frequenza {
    Oraria,
    Giornaliera,
    Settimanale,
    Mensile,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Notifica {
    Sempre,
    Problemi,
    Mai,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Risultato {
    Ok,
    Avvisi,
    Errore,
    Annullato,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pianificazione {
    pub attiva: bool,
    pub frequenza: Frequenza,
    /// "HH:MM"
    pub ora: String,
    /// 1 = lunedì … 7 = domenica
    pub giorni: Vec<u32>,
    pub giorno_mese: u32,
    pub ogni_ore: u32,
    /// Se maggiore di zero vale al posto delle ore.
    #[serde(default)]
    pub ogni_minuti: u32,
}

impl Pianificazione {
    /// Secondi tra un backup e l'altro, per quelli a intervalli.
    pub fn passo(&self) -> i64 {
        if self.ogni_minuti > 0 { self.ogni_minuti.clamp(5, 1439) as i64 * 60 } else { self.ogni_ore.clamp(1, 23) as i64 * 3600 }
    }
}

fn si() -> bool {
    true
}

/// `id` riconosce il disco anche se cambia porta o lettera.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct DiscoScelto {
    pub id: String,
    pub nome: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Lavoro {
    pub id: String,
    pub nome: String,
    #[serde(default)]
    pub origine: Origine,
    /// Cartelle e file; per i dischi, i loro nomi (solo da mostrare).
    pub sorgenti: Vec<String>,
    /// Con origine Disco: i dischi o le partizioni scelti. Con `computer`, i dischi presenti alla creazione.
    #[serde(default)]
    pub dischi: Vec<DiscoScelto>,
    /// Tutti i dischi del computer.
    #[serde(default)]
    pub computer: bool,
    /// Con `computer`: ignora i dischi collegati dopo la creazione.
    #[serde(default = "si")]
    pub escludi_nuovi: bool,
    #[serde(default)]
    pub esclusioni: Vec<String>,
    pub destinazione: String,
    /// Utente del NAS o della cartella di rete, per il servizio di Windows. La password sta tra i segreti.
    #[serde(default)]
    pub rete_utente: String,
    pub tipo: Tipo,
    pub full_ogni: u32,
    pub conserva: u32,
    pub cifrato: bool,
    /// Per quanti giorni ogni backup non può essere modificato né eliminato. 0 = nessuna protezione.
    #[serde(default)]
    pub immutabile: u32,
    pub compressione: u8,
    pub verifica: bool,
    #[serde(default)]
    pub vss: bool,
    #[serde(default)]
    pub prima: String,
    #[serde(default)]
    pub dopo: String,
    pub notifica: Notifica,
    pub pianificazione: Pianificazione,
    /// Quando è stato creato: i backup pianificati partono dal primo orario successivo.
    #[serde(default = "Local::now")]
    pub creato: DateTime<Local>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Esecuzione {
    pub id: String,
    pub lavoro: String,
    pub nome: String,
    /// "backup" | "ripristino" | "verifica"
    pub operazione: String,
    /// Tipo di backup effettivamente eseguito; vuoto per le altre operazioni.
    pub tipo: String,
    pub punto: String,
    pub inizio: DateTime<Local>,
    pub fine: DateTime<Local>,
    pub esito: Risultato,
    pub file: u64,
    pub file_copiati: u64,
    pub byte: u64,
    pub byte_scritti: u64,
    pub messaggi: Vec<String>,
}

/// Un punto di ripristino, cioè un backup completato.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Punto {
    pub id: String,
    pub tipo: Tipo,
    pub data: DateTime<Local>,
    pub file: u64,
    pub byte: u64,
    pub byte_scritti: u64,
    pub dipende: Vec<String>,
    pub computer: String,
    /// Troppi file cambiati tutti insieme: possibile ransomware. Sospende la pulizia per qualche settimana.
    #[serde(default)]
    pub sospetto: bool,
    /// Fino a quando il backup è immutabile.
    #[serde(default)]
    pub protetto_fino: Option<DateTime<Local>>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Voce {
    pub percorso: String,
    pub nome: String,
    pub cartella: bool,
    pub byte: u64,
    pub modificato: DateTime<Local>,
    /// "disco" o "partizione" se è un'immagine, altrimenti vuoto.
    pub immagine: &'static str,
}
