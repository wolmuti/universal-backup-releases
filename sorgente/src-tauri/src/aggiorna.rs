//! Aggiornamento dall'interno del programma: pacchetto da wolmuti.com, accettato solo con la firma giusta.
//! - installer Windows, app macOS, AppImage: li sostituisce il modulo di aggiornamento di Tauri;
//! - versione portatile per Windows: si sostituisce l'eseguibile;
//! - pacchetti .deb e .rpm: si apre la pagina di download.
use crate::{dati, servizi};
use motore::{Esito, lingua::tr};
use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct Aggiornamento {
    pub versione: String,
    pub pagina: String,
    pub note: String,
    pub automatico: bool,
}

fn automatico() -> bool {
    !cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_some()
}

fn portatile_windows() -> bool {
    cfg!(windows) && dati::portatile()
}

/// Confronto tra versioni: a parità di numero la definitiva batte la beta.
pub fn piu_recente(a: &str, b: &str) -> bool {
    let p = |v: &str| {
        let v = v.trim().trim_start_matches('v').to_string();
        let (n, pre) = v.split_once('-').map(|(n, p)| (n.to_string(), p.to_string())).unwrap_or((v, String::new()));
        let num = |s: &str| s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u64>().ok()).collect::<Vec<_>>();
        let mut n = num(&n);
        n.resize(3, 0);
        (n, pre.is_empty(), num(&pre))
    };
    p(a) > p(b)
}

/// Ultima versione pubblicata, se più recente di questa.
pub fn cerca() -> Esito<Option<Aggiornamento>> {
    let r = servizi::client()?.get(format!("{}/versione", servizi::API)).query(&[("app", servizi::APP)]).send()
        .map_err(|_| tr("Non riesco a collegarmi a wolmuti.com", "Cannot connect to wolmuti.com"))?;
    // Il programma non è ancora in elenco sul sito: nessun aggiornamento.
    if r.status().as_u16() == 404 {
        return Ok(None);
    }
    if !r.status().is_success() {
        return Err(format!("wolmuti.com: HTTP {}", r.status().as_u16()));
    }
    let v: serde_json::Value = r.json().map_err(|e| e.without_url().to_string())?;
    let campo = |n: &str| v[n].as_str().unwrap_or("").to_string();
    let versione = campo("versione");
    if !piu_recente(&versione, dati::VERSIONE) {
        return Ok(None);
    }
    // Solo pagine del sito: il pulsante la apre nel browser.
    let pagina = Some(campo("pagina")).filter(|p| p.starts_with("https://wolmuti.com/")).unwrap_or_else(|| "https://wolmuti.com/".into());
    Ok(Some(Aggiornamento { versione, pagina, note: campo("note"), automatico: automatico() }))
}

pub async fn installa(app: AppHandle) -> Esito<()> {
    if crate::operazioni::progresso().attivo {
        return Err(tr("C'è un'operazione in corso: aggiorna quando è finita", "An operation is running: update when it has finished"));
    }
    crate::sistema::posto_fisso(&dati::eseguibile())?;
    let mut b = app.updater_builder();
    if portatile_windows() {
        // Il sito compone "<target>-<arch>": per la versione portatile "windows-portable-x86_64".
        b = b.target("windows-portable");
    }
    let agg = b.build().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?
        .ok_or_else(|| tr("il pacchetto per questo sistema non è ancora disponibile", "the package for this system is not available yet"))?;
    // download() controlla la firma prima di restituire i dati.
    let dati_nuovi = agg.download(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    if portatile_windows() {
        let nuovo = dati::cartella().join("aggiornamento.exe");
        std::fs::write(&nuovo, dati_nuovi).map_err(|e| e.to_string())?;
        let r = self_replace::self_replace(&nuovo);
        let _ = std::fs::remove_file(&nuovo);
        r.map_err(|e| e.to_string())?;
    } else {
        agg.install(dati_nuovi).map_err(|e| e.to_string())?;
    }
    app.restart();
}

#[cfg(test)]
mod prove {
    use super::piu_recente as p;
    #[test]
    fn versioni() {
        assert!(p("0.2.0", "0.1.0-beta.1") && p("0.1.0", "0.1.0-beta.9") && p("0.1.0-beta.10", "0.1.0-beta.9") && p("v1.0", "0.9.9"));
        assert!(!p("0.1.0-beta.1", "0.1.0-beta.1") && !p("0.1.0-beta.1", "0.1.0") && !p("", "0.1.0"));
    }
}
