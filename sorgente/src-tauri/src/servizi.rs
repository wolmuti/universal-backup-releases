//! Servizi di wolmuti.com (gli stessi di Gestionale Base: modulo WordPress «Software wolmuti»), registro degli errori e segnalazioni.
//! Nomi, percorsi e contenuto dei file salvati non vengono mai inviati, salvo il registro allegato dall'utente a una segnalazione.
use crate::dati::{self, VERSIONE};
use motore::{Esito, lingua::{corrente, tr}};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

pub const APP: &str = "universal-backup";
/// Si può cambiare in compilazione, per le prove, con la variabile d'ambiente WOLMUTI_API.
pub const API: &str = match option_env!("WOLMUTI_API") { Some(u) => u, None => "https://wolmuti.com/wp-json/wolmuti/v1" };
const MAX_LOG: u64 = 1024 * 1024;
const CODA_LOG: usize = 60 * 1024;

pub fn percorso_log() -> PathBuf {
    dati::cartella().join("universal-backup.log")
}

pub fn log(livello: &str, testo: &str) {
    let p = percorso_log();
    if fs::metadata(&p).is_ok_and(|m| m.len() > MAX_LOG) {
        let _ = fs::rename(&p, p.with_extension("log.1"));
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&p) {
        let riga: String = testo.replace('\n', " | ").chars().take(4000).collect();
        let _ = writeln!(f, "{} [{livello}] {riga}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

pub fn coda_log() -> String {
    let b = fs::read(percorso_log()).unwrap_or_default();
    let da = b.len().saturating_sub(CODA_LOG);
    let s = String::from_utf8_lossy(&b[da..]).into_owned();
    if da > 0 { s.split_once('\n').map(|(_, r)| r.to_string()).unwrap_or(s) } else { s }
}

pub fn os() -> &'static str {
    match std::env::consts::OS { "windows" => "windows", "macos" => "macos", _ => "linux" }
}

/// Paese dalle impostazioni internazionali del computer, non dall'indirizzo IP.
fn paese() -> String {
    sys_locale::get_locale().and_then(|l| l.split(['-', '_']).nth(1).map(str::to_uppercase)).filter(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic())).unwrap_or_default()
}

pub fn client() -> Esito<reqwest::blocking::Client> {
    reqwest::blocking::Client::builder().timeout(Duration::from_secs(20)).user_agent(format!("UniversalBackup/{VERSIONE}")).build().map_err(|e| e.to_string())
}

fn invia(percorso: &str, corpo: &Value) -> Esito<Value> {
    let r = client()?.post(format!("{API}{percorso}")).json(corpo).send().map_err(|e| e.without_url().to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    Ok(r.json().unwrap_or(Value::Null))
}

fn dati_installazione(evento: &str, precedente: &str) -> Value {
    json!({ "app": APP, "evento": evento, "versione": VERSIONE, "versione_precedente": precedente, "os": os(), "arch": std::env::consts::ARCH, "lingua": corrente(), "paese": paese() })
}

/// Messaggio anonimo per ogni installazione o aggiornamento e, solo con il consenso, statistica giornaliera.
pub fn statistiche() {
    let Ok(c) = dati::config() else { return };
    if c.condizioni < dati::VERSIONE_CONDIZIONI {
        return;
    }
    if c.ultima_versione != VERSIONE {
        let evento = if c.ultima_versione.is_empty() { "installazione" } else { "aggiornamento" };
        if !c.statistiche_installazione || invia("/installazione", &dati_installazione(evento, &c.ultima_versione)).is_ok() {
            let _ = dati::modifica(|c| c.ultima_versione = VERSIONE.into());
        }
    }
    let oggi = chrono::Local::now().format("%Y-%m-%d").to_string();
    if c.statistiche_uso && !c.id_uso.is_empty() && c.ultimo_ping != oggi {
        let d = json!({ "app": APP, "id": c.id_uso, "versione": VERSIONE, "os": os(), "arch": std::env::consts::ARCH, "paese": paese(), "modalita": if dati::portatile() { "portatile" } else { "" } });
        if invia("/ping", &d).is_ok() {
            let _ = dati::modifica(|c| c.ultimo_ping = oggi);
        }
    }
}

pub fn imposta_statistiche(installazione: bool, uso: bool) -> Esito<()> {
    let vecchio = dati::modifica(|c| {
        c.statistiche_installazione = installazione;
        c.statistiche_uso = uso;
        if uso && c.id_uso.is_empty() {
            c.id_uso = dati::nuovo_id();
        }
        if uso { String::new() } else { std::mem::take(&mut c.id_uso) }
    })?;
    if !vecchio.is_empty() {
        std::thread::spawn(move || client().ok()?.delete(format!("{API}/ping")).query(&[("id", vecchio)]).send().ok());
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Segnalazione {
    /// "problema" | "feedback" | "idea"
    pub tipo: String,
    pub messaggio: String,
    #[serde(default)]
    pub nome: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub includi_log: bool,
}

#[derive(Serialize)]
pub struct Testo {
    pub oggetto: String,
    pub testo: String,
}

pub fn componi(s: &Segnalazione) -> Testo {
    let log = if s.includi_log { format!("\n\n----- LOG -----\n{}", coda_log()) } else { String::new() };
    Testo {
        oggetto: format!("[Universal Backup {VERSIONE} BETA] {}", s.tipo),
        testo: format!(
            "Tipo: {}\nNome: {}\nEmail di risposta: {}\nVersione: {VERSIONE} (beta{})\nSistema: {} {}\nLingua: {}\n\n{}{log}",
            s.tipo, s.nome, s.email, if dati::portatile() { ", portatile" } else { "" }, os(), std::env::consts::ARCH, corrente(), s.messaggio.trim()
        ),
    }
}

/// Invia la segnalazione a support@wolmuti.com passando dal sito; restituisce il suo numero.
pub fn segnala(s: &Segnalazione) -> Esito<u64> {
    if s.messaggio.trim().len() < 5 {
        return Err(tr("Scrivi almeno qualche parola.", "Please write a few words."));
    }
    let t = componi(s);
    let r = invia("/feedback", &json!({
        "app": APP, "versione": VERSIONE, "os": os(), "arch": std::env::consts::ARCH, "lingua": corrente(), "tipo": s.tipo, "nome": s.nome,
        "email": s.email, "messaggio": s.messaggio.trim(), "oggetto": t.oggetto, "testo": t.testo,
    }))
    .map_err(|e| tr(&format!("Invio non riuscito ({e}). Usa il tuo programma di posta oppure salva su file."), &format!("Sending failed ({e}). Use your email program or save to a file.")))?;
    log("INFO", &format!("Segnalazione inviata ({})", s.tipo));
    Ok(r["id"].as_u64().unwrap_or(0))
}
