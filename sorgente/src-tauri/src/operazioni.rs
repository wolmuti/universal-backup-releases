//! Esecuzione di backup, ripristini e verifiche: una alla volta sul computer, dalla finestra o dal pianificatore.
use crate::{avvisi, console, dati, servizi::log, servizio, sistema};
use chrono::Local;
use motore::{ANNULLATO, Esito, Osservatore, archivio::*, backup, lingua::tr, modelli::*, piano, ripristino};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::Duration;

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Progresso {
    pub attivo: bool,
    pub lavoro: String,
    pub nome: String,
    pub operazione: String,
    pub fase: String,
    pub file_corrente: String,
    pub file: u64,
    pub file_totali: u64,
    pub byte: u64,
    pub byte_totali: u64,
    /// Ultimo segno di vita (secondi dal 1970): dopo 15 secondi l'operazione si considera interrotta.
    pub battito: i64,
}

fn f_progresso() -> PathBuf {
    dati::cartella().join("progresso.json")
}
fn f_ferma() -> PathBuf {
    dati::cartella().join("ferma")
}

/// Avanzamento dell'operazione in corso, anche se la sta eseguendo il pianificatore in un altro processo.
pub fn progresso() -> Progresso {
    fs::read(f_progresso()).ok().and_then(|b| serde_json::from_slice::<Progresso>(&b).ok()).filter(|p| Local::now().timestamp() - p.battito < 15).unwrap_or_default()
}

/// C'è un'operazione in corso in questo processo.
static MIA: AtomicBool = AtomicBool::new(false);

/// Ferma l'operazione di questo processo, se c'è, e aspetta che si chiuda (al massimo 20 secondi).
pub fn ferma_mia() {
    for i in 0..100 {
        if !MIA.load(Ordering::Relaxed) {
            return;
        }
        if i == 0 {
            let _ = ferma();
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub fn ferma() -> Esito<()> {
    fs::write(f_ferma(), "").map_err(|e| e.to_string())
}

/// Tiene il blocco e aggiorna il file dell'avanzamento finché l'operazione è in corso.
struct Turno {
    _blocco: fs::File,
    stato: Arc<Mutex<Progresso>>,
    ferma: Arc<AtomicBool>,
    vivo: Arc<AtomicBool>,
    filo: Option<std::thread::JoinHandle<()>>,
}

impl Turno {
    fn prendi(lavoro: &str, nome: &str, operazione: &str) -> Esito<Turno> {
        let b = fs::File::create(dati::cartella().join("operazione.lock")).map_err(|e| e.to_string())?;
        b.try_lock().map_err(|_| tr("C'è già un'operazione in corso: attendi che finisca", "Another operation is already running: wait for it to finish"))?;
        let _ = fs::remove_file(f_ferma());
        let stato = Arc::new(Mutex::new(Progresso { attivo: true, lavoro: lavoro.into(), nome: nome.into(), operazione: operazione.into(), fase: "analisi".into(), ..Default::default() }));
        let (ferma, vivo) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(true)));
        let scrivi = |s: &Mutex<Progresso>| {
            let mut p = s.lock().unwrap().clone();
            p.battito = Local::now().timestamp();
            let _ = scrivi_sicuro(&f_progresso(), &serde_json::to_vec(&p).unwrap());
        };
        scrivi(&stato);
        let (s, f, v) = (stato.clone(), ferma.clone(), vivo.clone());
        let filo = std::thread::spawn(move || {
            while v.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(400));
                scrivi(&s);
                if f_ferma().exists() {
                    f.store(true, Ordering::Relaxed);
                }
            }
        });
        MIA.store(true, Ordering::Relaxed);
        Ok(Turno { _blocco: b, stato, ferma, vivo, filo: Some(filo) })
    }
}

impl Drop for Turno {
    fn drop(&mut self) {
        self.vivo.store(false, Ordering::Relaxed);
        if let Some(f) = self.filo.take() {
            let _ = f.join();
        }
        let _ = fs::remove_file(f_progresso());
        let _ = fs::remove_file(f_ferma());
        MIA.store(false, Ordering::Relaxed);
    }
}

impl Osservatore for Turno {
    fn fase(&self, fase: &str, file_totali: u64, byte_totali: u64) {
        let mut p = self.stato.lock().unwrap();
        (p.fase, p.file_totali, p.byte_totali, p.file, p.byte) = (fase.into(), file_totali, byte_totali, 0, 0);
        p.file_corrente.clear();
    }
    fn avanza(&self, file_corrente: &str, file: u64, byte: u64) {
        let mut p = self.stato.lock().unwrap();
        if p.file_corrente != file_corrente {
            p.file_corrente = file_corrente.into();
        }
        (p.file, p.byte) = (file, byte);
    }
    fn annullato(&self) -> bool {
        self.ferma.load(Ordering::Relaxed)
    }
}

/// <destinazione>/<computer>/<nome>: più computer possono usare lo stesso disco o NAS.
pub fn cartella_archivio(l: &Lavoro) -> PathBuf {
    Path::new(&l.destinazione).join(nome_cartella(&sistema::computer())).join(nome_cartella(&l.nome))
}

fn segreto_archivio(id: &str) -> String {
    format!("archivio:{id}")
}

pub fn segreto_rete(id: &str) -> String {
    format!("rete:{id}")
}

/// Apre l'archivio di un lavoro con la chiave conservata su questo computer.
fn apri(l: &Lavoro) -> Esito<Archivio> {
    let mut a = Archivio::apri(&cartella_archivio(l))?;
    if a.cifrato() {
        a.chiave = dati::segreto(&segreto_archivio(&l.id)).and_then(|k| k.try_into().ok());
        if a.chiave.is_none() {
            return Err(tr("Su questo computer manca la password del backup: apri «Modifica» e scrivila di nuovo", "The backup password is missing on this computer: open “Edit” and type it again"));
        }
    }
    Ok(a)
}

pub fn salva_lavoro(mut l: Lavoro, password: &str, password_rete: &str) -> Esito<String> {
    l.nome = l.nome.trim().into();
    l.destinazione = sistema::percorso_rete(l.destinazione.trim());
    l.rete_utente = l.rete_utente.trim().into();
    if l.nome.is_empty() || (l.origine == Origine::File && l.sorgenti.is_empty()) || !Path::new(&l.destinazione).is_absolute() {
        return Err(tr("Indica nome, cosa salvare e una destinazione valida", "Enter a name, what to back up and a valid destination"));
    }
    motore::scansione::Esclusioni::nuove(&l.esclusioni)?;
    let c = dati::config()?;
    let dir = cartella_archivio(&l);
    if l.id.is_empty() {
        if c.lavori.iter().any(|x| cartella_archivio(x) == dir) {
            return Err(tr("Esiste già un backup con questo nome in questa destinazione", "A backup with this name already exists in this destination"));
        }
        l.id = dati::nuovo_id();
        l.creato = Local::now();
    } else {
        let v = c.lavori.iter().find(|x| x.id == l.id).ok_or_else(|| tr("Backup non trovato", "Backup not found"))?;
        // Nome, destinazione, origine e cifratura identificano l'archivio: non si cambiano dopo.
        (l.nome, l.destinazione, l.origine, l.computer, l.cifrato, l.creato) = (v.nome.clone(), v.destinazione.clone(), v.origine, v.computer, v.cifrato, v.creato);
    }
    if l.origine == Origine::Disco {
        l.dischi = sistema::dischi_da_ricordare(&l, Path::new(&l.destinazione))?;
        l.sorgenti = l.dischi.iter().map(|d| d.nome.clone()).collect();
    }
    let dir = cartella_archivio(&l);
    if !c.lavori.iter().any(|x| x.id == l.id) || !password.is_empty() {
        // Se l'archivio c'è già (computer reinstallato) si riprende da dov'era, con la stessa password.
        let a = if Archivio::esiste(&dir) {
            let mut a = Archivio::apri(&dir)?;
            if a.cifrato() != l.cifrato || a.intestazione.origine != l.origine {
                return Err(tr("In questa destinazione c'è già un backup con lo stesso nome ma impostazioni diverse: scegli un altro nome", "This destination already has a backup with the same name but different settings: choose another name"));
            }
            a.sblocca(password)?;
            a
        } else {
            if l.cifrato && password.chars().count() < 8 {
                return Err(tr("La password deve avere almeno 8 caratteri", "The password must be at least 8 characters long"));
            }
            Archivio::crea(&dir, &l.nome, l.origine, l.cifrato.then_some(password))?
        };
        if let Some(k) = a.chiave {
            dati::salva_segreto(&segreto_archivio(&l.id), Some(&k))?;
        }
    }
    let id = l.id.clone();
    let pianificato = l.pianificazione.attiva;
    if !password_rete.is_empty() || l.rete_utente.is_empty() {
        dati::salva_segreto(&segreto_rete(&l.id), (!l.rete_utente.is_empty()).then_some(password_rete.as_bytes()))?;
    }
    let (servizio, avvio) = dati::modifica(|c| {
        match c.lavori.iter_mut().find(|x| x.id == l.id) {
            Some(x) => *x = l,
            None => c.lavori.push(l),
        }
        let vale = pianificato && !dati::portatile();
        (vale && c.pianificatore != Some(false), vale && c.avvio_automatico.is_none())
    })?;
    if avvio {
        match sistema::avvio_automatico(true, &dati::eseguibile()) {
            Ok(()) => dati::modifica(|c| c.avvio_automatico = Some(true))?,
            Err(e) => log("AVVISO", &e),
        }
    }
    if servizio && let Err(e) = attiva_servizio() {
        // Il backup è salvato e parte comunque con il programma aperto: lo dicono le Impostazioni.
        log("AVVISO", &e);
    }
    Ok(id)
}

/// Attiva il servizio; se su Windows non viene concesso, un'attività pianificata che gira dopo l'accesso.
pub fn attiva_servizio() -> Esito<()> {
    let r = servizio::attiva();
    #[cfg(windows)]
    if r.is_err() && !servizio::attivo() {
        let _ = sistema::pianificatore(true, &dati::eseguibile());
    }
    if r.is_ok() {
        dati::modifica(|c| c.pianificatore = Some(true))?;
    }
    r
}

pub fn elimina_lavoro(id: &str) -> Esito<()> {
    dati::modifica(|c| c.lavori.retain(|l| l.id != id))?;
    dati::salva_segreto(&segreto_rete(id), None)?;
    dati::salva_segreto(&segreto_archivio(id), None)
}

fn esecuzione(l: &str, nome: &str, operazione: &str) -> Esecuzione {
    let ora = Local::now();
    Esecuzione {
        id: dati::nuovo_id(), lavoro: l.into(), nome: nome.into(), operazione: operazione.into(), tipo: String::new(), punto: String::new(), inizio: ora, fine: ora,
        esito: Risultato::Ok, file: 0, file_copiati: 0, byte: 0, byte_scritti: 0, messaggi: vec![],
    }
}

fn chiudi(e: &mut Esecuzione, r: Esito<Vec<String>>) {
    e.fine = Local::now();
    match r {
        Ok(v) => {
            e.esito = if v.is_empty() { Risultato::Ok } else { Risultato::Avvisi };
            e.messaggi = v;
        }
        Err(x) if x == ANNULLATO => e.esito = Risultato::Annullato,
        Err(x) => {
            e.esito = Risultato::Errore;
            e.messaggi = vec![x];
        }
    }
    for m in e.messaggi.iter().take(200) {
        log(if e.esito == Risultato::Errore { "ERRORE" } else { "AVVISO" }, &format!("{} «{}»: {m}", e.operazione, e.nome));
    }
}

/// Esegue un backup e aspetta la fine. `ripetizione`: l'errore è già stato segnalato, non si riscrive.
pub fn backup(id: &str, tipo: Option<Tipo>, ripetizione: bool) -> Esito<Esecuzione> {
    let l = dati::config()?.lavori.into_iter().find(|l| l.id == id).ok_or_else(|| tr("Backup non trovato", "Backup not found"))?;
    let t = Turno::prendi(&l.id, &l.nome, "backup")?;
    Ok(backup_nel_turno(&l, tipo, ripetizione, t))
}

fn backup_nel_turno(l: &Lavoro, tipo: Option<Tipo>, ripetizione: bool, t: Turno) -> Esecuzione {
    let mut e = esecuzione(&l.id, &l.nome, "backup");
    log("INFO", &format!("backup «{}» avviato", l.nome));
    let r = (|| {
        #[cfg(windows)]
        if std::env::var_os("UNIVERSAL_BACKUP_SERVIZIO").is_some() && !l.rete_utente.is_empty() && l.destinazione.starts_with(r"\\") {
            let pw = dati::segreto(&segreto_rete(&l.id)).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
            sistema::collega_rete(&l.destinazione, &l.rete_utente, &pw)?;
        }
        let a = apri(l)?;
        let mut avvisi = vec![];
        if !l.prima.trim().is_empty() {
            sistema::shell(&l.prima).map_err(|x| tr(&format!("Il comando da eseguire prima del backup non è riuscito: {x}"), &format!("The command to run before the backup failed: {x}")))?;
        }
        // Da qui il comando finale va eseguito comunque, anche se la preparazione dei dischi non riesce.
        let r = (|| {
            let (immagini, shadow) = match a.intestazione.origine {
                Origine::Disco => sistema::prepara_dischi(l, &a.cartella, &mut avvisi)?,
                Origine::File if l.vss => (vec![], sistema::Shadow::crea(&l.sorgenti, &mut avvisi)),
                Origine::File => Default::default(),
            };
            let mappa = |p: &Path| shadow.mappa(p);
            let da = if a.intestazione.origine == Origine::Disco { backup::Sorgente::Dischi(immagini) } else { backup::Sorgente::File(&mappa) };
            backup::esegui(&a, l, tipo, &sistema::computer(), da, &t)
        })();
        // Il comando finale gira comunque: di solito riaccende ciò che il primo ha fermato.
        if !l.dopo.trim().is_empty() && let Err(x) = sistema::shell(&l.dopo) {
            avvisi.push(tr(&format!("Il comando da eseguire dopo il backup non è riuscito: {x}"), &format!("The command to run after the backup failed: {x}")));
        }
        let r = r?;
        e.tipo = serde_json::to_value(r.punto.tipo).unwrap().as_str().unwrap_or("").into();
        (e.punto, e.file, e.file_copiati, e.byte, e.byte_scritti) = (r.punto.id, r.punto.file, r.file_copiati, r.punto.byte, r.punto.byte_scritti);
        if l.immutabile > 0 && !r.bloccato {
            log("AVVISO", &format!("backup «{}»: il disco o i permessi non consentono il blocco del sistema, resta la protezione del programma", l.nome));
        }
        avvisi.extend(r.avvisi);
        Ok(avvisi)
    })();
    chiudi(&mut e, r);
    if servizio::in_chiusura() && e.esito == Risultato::Annullato {
        // Il computer si spegne: senza traccia nella cronologia il backup riparte alla prossima accensione.
        log("AVVISO", &format!("backup «{}» interrotto dallo spegnimento", l.nome));
        return e;
    }
    if !(ripetizione && e.esito == Risultato::Errore) {
        avvisi::dopo_backup(l, &mut e);
    }
    dati::registra(&e);
    drop(t);
    log("INFO", &format!("backup «{}» terminato: {:?}", l.nome, e.esito));
    if let Err(x) = console::rapporto() {
        log("AVVISO", &x);
    }
    e
}

/// Avvia in un altro filo; gli errori immediati (es. operazione già in corso) tornano subito.
fn in_sottofondo(f: impl FnOnce(Turno) + Send + 'static, lavoro: &str, nome: &str, operazione: &str) -> Esito<()> {
    let t = Turno::prendi(lavoro, nome, operazione)?;
    std::thread::spawn(move || f(t));
    Ok(())
}

/// Richiesta arrivata al servizio dal programma aperto.
pub fn backup_richiesto(r: &servizio::Richiesta) -> Esito<()> {
    let l = dati::config()?.lavori.into_iter().find(|l| l.id == r.id && servizio::spetta(l)).ok_or_else(|| tr("Backup non trovato", "Backup not found"))?;
    let t = Turno::prendi(&l.id, &l.nome, "backup")?;
    backup_nel_turno(&l, r.tipo, false, t);
    Ok(())
}

/// Lo esegue il servizio, se può: così continua anche uscendo dal programma o dal computer.
pub fn avvia_backup(id: &str, tipo: Option<Tipo>) -> Esito<()> {
    let l = dati::config()?.lavori.into_iter().find(|l| l.id == id).ok_or_else(|| tr("Backup non trovato", "Backup not found"))?;
    if servizio::attivo() && servizio::spetta(&l) {
        if progresso().attivo {
            return Err(tr("C'è già un'operazione in corso: attendi che finisca", "Another operation is already running: wait for it to finish"));
        }
        return servizio::richiedi(&servizio::Richiesta { id: l.id, tipo });
    }
    let (i, n) = (l.id.clone(), l.nome.clone());
    in_sottofondo(move |t| { backup_nel_turno(&l, tipo, false, t); }, &i, &n, "backup")
}

/// Ripristino, verifica o scrittura di un'immagine: `f` restituisce il conteggio.
pub fn avvia_altro(a: Archivio, operazione: &'static str, punto: &str, f: impl FnOnce(&Archivio, &dyn Osservatore) -> Esito<ripristino::Conteggio> + Send + 'static) -> Esito<()> {
    a.pronto()?;
    let nome = a.intestazione.nome.clone();
    avvia_conteggio(nome, operazione, punto, move |t| f(&a, t))
}

pub fn avvia_clone(da: sistema::Disco, a: sistema::Disco, usb: bool, verifica: bool) -> Esito<()> {
    avvia_conteggio(format!("{} → {}", da.nome, a.nome), "clonazione", "", move |t| sistema::clona(da, &a, usb, verifica, t))
}

fn avvia_conteggio(nome: String, operazione: &'static str, punto: &str, f: impl FnOnce(&dyn Osservatore) -> Esito<ripristino::Conteggio> + Send + 'static) -> Esito<()> {
    let mut e = esecuzione("", &nome, operazione);
    e.punto = punto.into();
    in_sottofondo(move |t| {
        log("INFO", &format!("inizio {} «{}»", e.operazione, e.nome));
        let r = f(&t).map(|c| {
            (e.file, e.file_copiati, e.byte, e.byte_scritti) = (c.file, c.file, c.byte, if e.operazione == "verifica" { 0 } else { c.byte });
            c.avvisi
        });
        chiudi(&mut e, r);
        dati::registra(&e);
    }, "", &nome, operazione)
}

pub fn avvia_immagine_windows(destinazione: String) -> Esito<()> {
    if !sistema::amministratore() {
        return sistema::immagine_windows(&destinazione);
    }
    let nome = tr("Immagine di Windows", "Windows image");
    let mut e = esecuzione("", &nome, "backup");
    in_sottofondo(move |t| {
        t.fase("copia", 0, 0);
        let r = sistema::immagine_windows(&destinazione).map(|_| vec![]);
        chiudi(&mut e, r);
        dati::registra(&e);
    }, "", &nome, "backup")
}

/// Esegue i backup previsti a quest'ora: quelli del servizio, oppure quelli di cui il servizio non si occupa.
pub fn pianificati(dal_servizio: bool) {
    let Ok(c) = dati::config() else { return };
    if c.condizioni < dati::VERSIONE_CONDIZIONI {
        return;
    }
    let attivo = dal_servizio || servizio::attivo();
    for l in &c.lavori {
        if servizio::in_chiusura() {
            return;
        }
        if (attivo && servizio::spetta(l)) != dal_servizio {
            continue;
        }
        // La cronologia si rilegge ogni volta: un altro processo può aver appena finito.
        if let piano::Azione::Esegui { ripetizione } = piano::azione(l, &dati::cronologia(), Local::now())
            && let Ok(t) = Turno::prendi(&l.id, &l.nome, "backup")
        {
            if piano::azione(l, &dati::cronologia(), Local::now()) != piano::Azione::Niente {
                backup_nel_turno(l, None, ripetizione, t);
            }
        }
    }
}

#[derive(Serialize)]
pub struct LavoroStato {
    pub lavoro: Lavoro,
    pub archivio: String,
    pub ultimo: Option<Esecuzione>,
    pub prossimo: Option<chrono::DateTime<Local>>,
    pub in_ritardo: bool,
}

pub fn lavori() -> Esito<Vec<LavoroStato>> {
    let storia = dati::cronologia();
    let ora = Local::now();
    Ok(dati::config()?.lavori.into_iter().map(|l| LavoroStato {
        archivio: cartella_archivio(&l).display().to_string(),
        ultimo: storia.iter().find(|e| e.lavoro == l.id && e.operazione == "backup").cloned(),
        prossimo: piano::prossimo(&l.pianificazione, l.creato, ora),
        in_ritardo: piano::in_ritardo(&l, &storia, ora),
        lavoro: l,
    }).collect())
}

/// Apre un archivio qualsiasi per il ripristino: con la password, oppure con la chiave salvata se è di questo computer.
pub fn apri_per_ripristino(percorso: &str, password: &str) -> Esito<Archivio> {
    let mut p = PathBuf::from(percorso);
    // Se l'utente sceglie la cartella "punti" o quella di un singolo backup, si risale all'archivio.
    for a in PathBuf::from(percorso).ancestors().take(3) {
        if Archivio::esiste(a) {
            p = a.into();
            break;
        }
    }
    let mut a = Archivio::apri(&p)?;
    if a.cifrato() {
        if !password.is_empty() {
            a.sblocca(password)?;
        } else if let Some(l) = dati::config()?.lavori.iter().find(|l| cartella_archivio(l) == p) {
            a.chiave = dati::segreto(&segreto_archivio(&l.id)).and_then(|k| k.try_into().ok());
        }
    }
    Ok(a)
}
