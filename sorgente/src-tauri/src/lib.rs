//! Universal Backup by wolmuti: comandi per l'interfaccia e modalità senza finestra per i backup pianificati.
mod aggiorna;
mod avvisi;
mod console;
mod dati;
mod finestra;
mod kit;
mod operazioni;
mod servizi;
mod servizio;
mod sistema;

use dati::Smtp;
use motore::{Esito, archivio::{Archivio, Genere, Indice}, contenuto::{self, Contenuto}, lingua::{self, tr}, modelli::*, ripristino::{self, Conflitto}};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Serialize)]
struct Stato {
    versione: &'static str,
    os: &'static str,
    portatile: bool,
    amministratore: bool,
    condizioni_accettate: bool,
    statistiche_uso: bool,
    statistiche_installazione: bool,
    cartella_dati: String,
    registro: String,
    computer: String,
    /// Servizio per i backup pianificati: "no", "accesso" (solo dopo l'accesso dell'utente) o "attivo".
    servizio: servizio::Stato,
    /// Backup pianificati di cui il servizio non può occuparsi.
    solo_con_accesso: Vec<String>,
    avvio_automatico: bool,
    chiudi_esce: bool,
    /// Falso se macOS non ha ancora concesso l'«Accesso completo al disco».
    accesso_disco: bool,
}

#[derive(Serialize)]
struct Aperto {
    percorso: String,
    nome: String,
    origine: Origine,
    cifrato: bool,
    bloccato: bool,
    punti: Vec<Punto>,
}

// I comandi "async" girano fuori dal filo della finestra, che così non si blocca mai.

#[tauri::command(async)]
fn stato() -> Esito<Stato> {
    let c = dati::config()?;
    Ok(Stato {
        versione: dati::VERSIONE, os: servizi::os(), portatile: dati::portatile(), amministratore: sistema::amministratore(),
        condizioni_accettate: c.condizioni >= dati::VERSIONE_CONDIZIONI, statistiche_uso: c.statistiche_uso, statistiche_installazione: c.statistiche_installazione,
        cartella_dati: dati::cartella().display().to_string(), registro: servizi::percorso_log().display().to_string(), computer: sistema::computer(),
        servizio: servizio::stato(), solo_con_accesso: servizio::esclusi(), avvio_automatico: c.avvio_automatico == Some(true), chiudi_esce: c.chiudi_esce,
        accesso_disco: sistema::accesso_disco(),
    })
}

#[tauri::command(async)]
fn lingua(lingua: String) -> Esito<()> {
    lingua::imposta(&lingua);
    dati::modifica(|c| c.lingua = lingua::corrente().into())
}

#[tauri::command(async)]
fn accetta_condizioni(statistiche_uso: bool) -> Esito<()> {
    dati::modifica(|c| c.condizioni = dati::VERSIONE_CONDIZIONI)?;
    let c = dati::config()?;
    servizi::imposta_statistiche(c.statistiche_installazione, statistiche_uso)?;
    std::thread::spawn(servizi::statistiche);
    Ok(())
}

#[tauri::command(async)]
fn imposta_statistiche(installazione: bool, uso: bool) -> Esito<()> {
    servizi::imposta_statistiche(installazione, uso)
}

#[tauri::command(async)]
fn imposta_servizio(attivo: bool) -> Esito<()> {
    if attivo {
        if dati::portatile() {
            return Err(tr("La versione portatile non ha un servizio: tienila aperta, oppure usa quella da installare", "The portable version has no service: keep it open, or use the installable one"));
        }
        return operazioni::attiva_servizio();
    }
    servizio::disattiva()?;
    dati::modifica(|c| c.pianificatore = Some(false))
}
#[tauri::command(async)]
fn imposta_avvio(attivo: bool) -> Esito<()> {
    sistema::avvio_automatico(attivo, &dati::eseguibile())?;
    dati::modifica(|c| c.avvio_automatico = Some(attivo))
}
#[tauri::command(async)]
fn imposta_chiusura(esce: bool) -> Esito<()> {
    dati::modifica(|c| c.chiudi_esce = esce)
}
#[tauri::command(async)]
fn esci(app: tauri::AppHandle) {
    finestra::esci(&app);
}
/// "Z:\\Backup" diventa "\\\\server\\Backup", che vale anche per il servizio.
#[tauri::command(async)]
fn percorso_rete(percorso: String) -> String {
    sistema::percorso_rete(&percorso)
}

#[tauri::command(async)]
fn lavori() -> Esito<Vec<operazioni::LavoroStato>> {
    operazioni::lavori()
}
#[tauri::command(async)]
fn salva_lavoro(lavoro: Lavoro, password: String, password_rete: String) -> Esito<String> {
    operazioni::salva_lavoro(lavoro, &password, &password_rete)
}
#[tauri::command(async)]
fn elimina_lavoro(id: String) -> Esito<()> {
    operazioni::elimina_lavoro(&id)
}
#[tauri::command(async)]
fn avvia_backup(id: String, tipo: Option<Tipo>) -> Esito<()> {
    operazioni::avvia_backup(&id, tipo)
}
#[tauri::command(async)]
fn annulla() -> Esito<()> {
    operazioni::ferma()
}
#[tauri::command(async)]
fn progresso() -> operazioni::Progresso {
    operazioni::progresso()
}
#[tauri::command(async)]
fn cronologia() -> Vec<Esecuzione> {
    dati::cronologia()
}

/// Oltre questo tempo la ricerca dentro un disco si ferma e mostra ciò che ha trovato.
const ATTESA_RICERCA: Duration = Duration::from_secs(20);

/// Archivi aperti nella finestra: la password non si richiede a ogni clic e l'indice non si rilegge ogni volta.
#[derive(Default)]
struct Aperti {
    archivio: Mutex<Option<Archivio>>,
    indice: Mutex<Option<(PathBuf, String, Arc<Indice>)>>,
    /// L'immagine di disco che si sta sfogliando.
    contenuto: Mutex<Option<(PathBuf, String, String, Arc<Contenuto>)>>,
}

impl Aperti {
    fn archivio(&self, percorso: &str) -> Esito<Archivio> {
        let mut g = self.archivio.lock().unwrap();
        if let Some(a) = g.as_ref().filter(|a| a.cartella == PathBuf::from(percorso)) {
            return Ok(a.clone());
        }
        let a = operazioni::apri_per_ripristino(percorso, "")?;
        *g = Some(a.clone());
        Ok(a)
    }
    fn indice(&self, percorso: &str, punto: &str) -> Esito<Arc<Indice>> {
        let a = self.archivio(percorso)?;
        let mut g = self.indice.lock().unwrap();
        if let Some((_, _, i)) = g.as_ref().filter(|(p, q, _)| *p == a.cartella && q == punto) {
            return Ok(i.clone());
        }
        let i = Arc::new(a.leggi_indice(punto)?);
        *g = Some((a.cartella.clone(), punto.into(), i.clone()));
        Ok(i)
    }
    fn contenuto(&self, percorso: &str, punto: &str, elemento: &str) -> Esito<Arc<Contenuto>> {
        let (a, i) = (self.archivio(percorso)?, self.indice(percorso, punto)?);
        let mut g = self.contenuto.lock().unwrap();
        if let Some(x) = g.as_ref().filter(|x| x.0 == a.cartella && x.1 == punto && x.2 == elemento) {
            return Ok(x.3.clone());
        }
        let c = Arc::new(Contenuto::apri(&a, i, elemento)?);
        *g = Some((a.cartella.clone(), punto.into(), elemento.into(), c.clone()));
        Ok(c)
    }
}

#[tauri::command(async)]
fn apri_archivio(aperti: tauri::State<Aperti>, percorso: String, password: String) -> Esito<Aperto> {
    let a = operazioni::apri_per_ripristino(&percorso, &password)?;
    let r = Aperto {
        percorso: a.cartella.display().to_string(), nome: a.intestazione.nome.clone(), origine: a.intestazione.origine, cifrato: a.cifrato(),
        bloccato: a.pronto().is_err(), punti: a.punti()?,
    };
    *aperti.archivio.lock().unwrap() = Some(a);
    Ok(r)
}
#[tauri::command(async)]
fn elenca(aperti: tauri::State<Aperti>, percorso: String, punto: String, cartella: String) -> Esito<Vec<Voce>> {
    let i = aperti.indice(&percorso, &punto)?;
    match contenuto::separa(&i, &cartella) {
        Some((disco, dentro)) => aperti.contenuto(&percorso, &punto, disco)?.elenca(dentro),
        None => Ok(ripristino::elenca(&i, &cartella)),
    }
}
#[tauri::command(async)]
fn cerca(aperti: tauri::State<Aperti>, percorso: String, punto: String, cartella: String, testo: String) -> Esito<(Vec<Voce>, bool)> {
    let i = aperti.indice(&percorso, &punto)?;
    if let Some((disco, dentro)) = contenuto::separa(&i, &cartella) {
        return aperti.contenuto(&percorso, &punto, disco)?.cerca(dentro, &testo, ATTESA_RICERCA);
    }
    let dischi: Vec<&str> = i.voci.iter().filter(|e| e.t == Genere::Disco).map(|e| e.p.as_str()).collect();
    if dischi.is_empty() {
        let v = ripristino::cerca(&i, &testo);
        let tutto = v.len() < ripristino::MASSIMO_TROVATI;
        return Ok((v, tutto));
    }
    let (mut voci, mut tutto) = (vec![], true);
    for d in &dischi {
        let (v, t) = aperti.contenuto(&percorso, &punto, d)?.cerca("", &testo, ATTESA_RICERCA / dischi.len() as u32)?;
        voci.extend(v);
        tutto &= t;
    }
    Ok((voci, tutto))
}
#[tauri::command(async)]
fn ripristina(aperti: tauri::State<Aperti>, percorso: String, punto: String, selezione: Vec<String>, destinazione: String, conflitto: Conflitto) -> Esito<()> {
    let id = punto.clone();
    operazioni::avvia_altro(aperti.archivio(&percorso)?, "ripristino", &id, move |a, o| {
        let d = (!destinazione.is_empty()).then(|| PathBuf::from(destinazione));
        if selezione.iter().any(|s| s.contains(contenuto::SEPARA)) {
            let d = d.ok_or_else(|| tr("Scegli in quale cartella ripristinare", "Choose which folder to restore to"))?;
            return contenuto::ripristina(a, &punto, &selezione, &d, conflitto, o);
        }
        ripristino::ripristina(a, &punto, &selezione, d.as_deref(), conflitto, o)
    })
}
#[tauri::command(async)]
fn scrivi_immagine(aperti: tauri::State<Aperti>, percorso: String, punto: String, elemento: String, disco: String) -> Esito<()> {
    let a = aperti.archivio(&percorso)?;
    let d = sistema::dischi(&[&a.cartella])?.into_iter().flat_map(|d| d.partizioni.clone().into_iter().chain([d])).find(|d| d.percorso == disco).ok_or_else(|| tr("Disco non trovato", "Disk not found"))?;
    d.libero()?;
    let id = punto.clone();
    operazioni::avvia_altro(a, "ripristino", &id, move |a, o| {
        let (mut f, spazio) = d.apri_in_scrittura()?;
        let r = ripristino::scrivi_disco(a, &punto, &elemento, &mut f, spazio, o);
        drop(f);
        d.scritto();
        r
    })
}
#[tauri::command(async)]
fn verifica(aperti: tauri::State<Aperti>, percorso: String, punto: String) -> Esito<()> {
    let id = punto.clone();
    operazioni::avvia_altro(aperti.archivio(&percorso)?, "verifica", &id, move |a, o| ripristino::verifica(a, &punto, o))
}

#[tauri::command(async)]
fn smtp_leggi() -> Esito<Smtp> {
    Ok(dati::config()?.smtp)
}
#[tauri::command(async)]
fn smtp_salva(mut smtp: Smtp) -> Esito<()> {
    let pw = std::mem::take(&mut smtp.password);
    if !pw.is_empty() {
        dati::salva_segreto("smtp", Some(pw.as_bytes()))?;
    } else if smtp.utente.trim().is_empty() {
        dati::salva_segreto("smtp", None)?;
    }
    smtp.password_salvata = dati::segreto("smtp").is_some();
    dati::modifica(|c| c.smtp = smtp)
}
#[tauri::command(async)]
fn smtp_prova(smtp: Smtp) -> Esito<()> {
    avvisi::prova(&smtp)
}

#[tauri::command(async)]
fn crea_kit(id: String, cartella: String) -> Esito<String> {
    kit::crea(&id, &cartella).map(|p| p.display().to_string())
}
#[tauri::command(async)]
fn dischi(destinazione: String) -> Esito<Vec<sistema::Disco>> {
    let d = destinazione.trim();
    if !d.is_empty() {
        return sistema::dischi(&[Path::new(d)]);
    }
    // Senza una destinazione si segnalano i dischi di tutti i backup.
    let lavori = dati::config()?.lavori;
    sistema::dischi(&lavori.iter().map(|l| Path::new(&l.destinazione)).collect::<Vec<_>>())
}
#[tauri::command(async)]
fn clona(da: sistema::Visto, a: sistema::Visto, usb: bool, verifica: bool) -> Esito<()> {
    let (da, a) = sistema::dischi_da_clonare(&da, &a)?;
    operazioni::avvia_clone(da, a, usb, verifica)
}
#[tauri::command(async)]
fn riapri_amministratore(app: tauri::AppHandle) -> Esito<()> {
    sistema::riapri_amministratore()?;
    app.exit(0);
    Ok(())
}
#[tauri::command(async)]
fn immagine_windows(destinazione: String) -> Esito<()> {
    operazioni::avvia_immagine_windows(destinazione)
}

#[tauri::command(async)]
fn feedback_invia(segnalazione: servizi::Segnalazione) -> Esito<u64> {
    servizi::segnala(&segnalazione)
}
#[tauri::command(async)]
fn feedback_testo(segnalazione: servizi::Segnalazione) -> servizi::Testo {
    servizi::componi(&segnalazione)
}
#[tauri::command(async)]
fn salva_testo(percorso: String, testo: String) -> Esito<()> {
    std::fs::write(percorso, testo).map_err(|e| e.to_string())
}
#[tauri::command(async)]
fn registro_leggi() -> String {
    servizi::coda_log()
}

#[tauri::command(async)]
fn cerca_aggiornamento() -> Esito<Option<aggiorna::Aggiornamento>> {
    aggiorna::cerca()
}
#[tauri::command]
async fn installa_aggiornamento(app: tauri::AppHandle) -> Esito<()> {
    aggiorna::installa(app).await
}

fn finestra(nascosto: bool) {
    let Some(_unica) = finestra::unica() else { return };
    let r = tauri::Builder::default()
        .manage(Aperti::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            finestra::prepara(app.handle(), nascosto);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            stato, lingua, accetta_condizioni, imposta_statistiche, imposta_servizio, imposta_avvio, imposta_chiusura, esci, percorso_rete, lavori, salva_lavoro, elimina_lavoro, avvia_backup, annulla, progresso,
            cronologia, apri_archivio, elenca, cerca, ripristina, scrivi_immagine, verifica, smtp_leggi, smtp_salva, smtp_prova, crea_kit, dischi, clona, riapri_amministratore, immagine_windows,
            feedback_invia, feedback_testo, salva_testo, registro_leggi, cerca_aggiornamento, installa_aggiornamento
        ])
        .build(tauri::generate_context!());
    match r {
        Ok(app) => app.run(finestra::evento),
        Err(e) => servizi::log("ERRORE", &e.to_string()),
    }
}

/// Esito di un comando che Windows esegue da amministratore, senza finestra.
#[cfg(windows)]
fn da_amministratore(r: Esito<()>) -> i32 {
    if let Err(e) = &r {
        servizi::log("ERRORE", &format!("servizio: {e}"));
    }
    r.is_err() as i32
}

const AIUTO: &str = "Universal Backup by wolmuti

  universal-backup                              apre la finestra / opens the window
  universal-backup --ciclo                      resta attivo ed esegue i backup pianificati / stays active and runs the scheduled backups
  universal-backup --pianificati                esegue quelli previsti a quest'ora ed esce / runs the ones that are due and exits
  universal-backup --esegui NOME [TIPO]         esegue un backup (full, incrementale, differenziale) / runs one backup
  universal-backup --versione                   versione / version";

/// Punto di ingresso: finestra, oppure comando senza finestra. Restituisce il codice di uscita.
pub fn avvia() -> i32 {
    let prima = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        servizi::log("PANICO", &i.to_string());
        prima(i);
    }));
    if let Ok(c) = dati::config() {
        lingua::imposta(&c.lingua);
    }
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(String::as_str) {
        Some("--pianificati") => {
            operazioni::pianificati(false);
            if let Err(e) = console::rapporto() {
                servizi::log("AVVISO", &e);
            }
            0
        }
        Some("--ciclo") => servizio::ciclo(),
        #[cfg(windows)]
        Some("--servizio") => servizio::ospita(),
        #[cfg(windows)]
        Some("--servizio-installa") => da_amministratore(a.get(1).ok_or(AIUTO.to_string()).and_then(|c| servizio::installa(c, &a[2..]))),
        #[cfg(windows)]
        Some("--servizio-togli") => da_amministratore(a.get(1).ok_or(AIUTO.to_string()).and_then(|c| servizio::togli(c))),
        #[cfg(windows)]
        Some("--servizio-ferma") => da_amministratore(servizio::arresta()),
        #[cfg(windows)]
        Some("--servizio-ripristina") => da_amministratore(servizio::ripristina()),
        Some("--esegui") => {
            let r = (|| {
                let c = dati::config()?;
                if c.condizioni < dati::VERSIONE_CONDIZIONI {
                    return Err(tr("Apri prima il programma e accetta le condizioni d'uso", "Open the program first and accept the terms of use"));
                }
                let nome = a.get(1).cloned().unwrap_or_default();
                let l = c.lavori.iter().find(|l| l.nome == nome || l.id == nome).ok_or_else(|| tr("Backup non trovato", "Backup not found"))?;
                let tipo = a.get(2).map(|t| serde_json::from_value(serde_json::json!(t))).transpose().map_err(|_| AIUTO.to_string())?;
                operazioni::backup(&l.id, tipo, false)
            })();
            match r {
                Ok(e) => {
                    println!("{}", serde_json::to_string_pretty(&e).unwrap());
                    matches!(e.esito, Risultato::Errore | Risultato::Annullato) as i32
                }
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            }
        }
        Some("--versione" | "--version") => {
            println!("{}", dati::VERSIONE);
            0
        }
        Some("--nascosto") => {
            finestra(true);
            0
        }
        // macOS può aggiungere un proprio argomento all'avvio.
        Some(x) if !x.starts_with("-psn") => {
            println!("{AIUTO}");
            if x == "--help" || x == "--aiuto" { 0 } else { 2 }
        }
        _ => {
            finestra(false);
            0
        }
    }
}
