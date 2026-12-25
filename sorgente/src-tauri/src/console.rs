//! Predisposizione alla futura console centrale (vedi docs/CONSOLE.md).
//! È sempre il computer a chiamare la console: non apre porte e senza configurazione non invia nulla.
use crate::{dati, operazioni, servizi, sistema};
use motore::Esito;
use serde_json::{Value, json};

pub const PROTOCOLLO: u32 = 1;

/// Stato di questo computer: nessun elenco di file, percorso o segreto.
pub fn stato() -> Esito<Value> {
    let c = dati::config()?;
    let lavori: Vec<Value> = operazioni::lavori()?
        .into_iter()
        .map(|l| {
            let u = l.ultimo.map(|u| json!({ "id": u.id, "esito": u.esito, "tipo": u.tipo, "inizio": u.inizio, "fine": u.fine, "file": u.file, "byte": u.byte, "byte_scritti": u.byte_scritti, "avvisi": u.messaggi.len() }));
            json!({ "id": l.lavoro.id, "nome": l.lavoro.nome, "tipo": l.lavoro.tipo, "prossimo": l.prossimo, "in_ritardo": l.in_ritardo, "ultimo": u })
        })
        .collect();
    Ok(json!({
        "protocollo": PROTOCOLLO,
        "agente": { "id": c.id_agente, "computer": sistema::computer(), "sistema": servizi::os(), "architettura": std::env::consts::ARCH, "versione": dati::VERSIONE },
        "inviato": chrono::Local::now(),
        "lavori": lavori,
    }))
}

fn indirizzo_valido(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://127.0.0.1:") || url.starts_with("http://localhost:")
}

/// Invia lo stato, se una console è configurata.
pub fn rapporto() -> Esito<()> {
    let Some(c) = dati::config()?.console else { return Ok(()) };
    if !indirizzo_valido(&c.url) {
        return Err("console: serve un indirizzo https".into());
    }
    let r = servizi::client()?.post(format!("{}/api/agente/v1/rapporto", c.url.trim_end_matches('/'))).bearer_auth(&c.gettone).json(&stato()?).send().map_err(|e| format!("console: {}", e.without_url()))?;
    if r.status().is_success() { Ok(()) } else { Err(format!("console: HTTP {}", r.status().as_u16())) }
}
