//! Servizio sempre attivo: esegue i backup pianificati anche se nessuno ha effettuato l'accesso.
//!
//! - Windows: un servizio di sistema tiene in vita un processo `--ciclo` per ogni cartella dati registrata. Gira con i
//!   permessi del sistema, quindi esegue solo i backup che un amministratore ha autorizzato nella forma esatta in cui sono
//!   stati salvati (impronta in HKEY_LOCAL_MACHINE); gli altri li esegue il programma, con i permessi dell'utente.
//! - Linux: unità systemd dell'utente, avviata all'accensione ("linger").
//! - macOS: agente dell'utente, attivo dopo l'accesso.
use crate::{console, dati, operazioni, servizi::log, sistema};
use motore::{Esito, modelli::*};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const SERVIZIO: &str = "servizio.lock";
pub const FINESTRA: &str = "finestra.lock";
/// Ogni quanto si controlla se c'è un backup da fare.
pub const CONTROLLO: Duration = Duration::from_secs(20);

static CHIUSURA: AtomicBool = AtomicBool::new(false);

/// Tiene il blocco finché il file resta aperto: così gli altri processi sanno che questo è attivo.
pub fn occupa(nome: &str, attesa: Duration) -> Option<File> {
    let fine = Instant::now() + attesa;
    let f = File::create(dati::cartella().join(nome)).ok()?;
    while f.try_lock().is_err() {
        if Instant::now() >= fine {
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Some(f)
}

pub fn vivo(nome: &str) -> bool {
    File::open(dati::cartella().join(nome)).is_ok_and(|f| matches!(f.try_lock_shared(), Err(fs::TryLockError::WouldBlock)))
}

/// Il servizio è attivo in questo momento.
pub fn attivo() -> bool {
    vivo(SERVIZIO)
}

/// Il servizio si sta spegnendo: il backup interrotto riparte alla prossima accensione.
pub fn in_chiusura() -> bool {
    CHIUSURA.load(Ordering::Relaxed)
}

/// Tutto ciò che decide cosa viene letto, dove si scrive e quali comandi partono.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn impronta(l: &Lavoro) -> String {
    let v = serde_json::json!([l.id, l.nome, l.origine, l.sorgenti, l.dischi, l.computer, l.escludi_nuovi, l.destinazione, l.rete_utente, l.vss, l.prima, l.dopo]);
    blake3::hash(v.to_string().as_bytes()).to_hex().to_string()
}

/// Vero se questo backup lo esegue il servizio e non il programma aperto.
pub fn spetta(l: &Lavoro) -> bool {
    #[cfg(windows)]
    return win::autorizzato(l);
    #[cfg(not(windows))]
    {
        let _ = l;
        true
    }
}

/// Backup di cui il servizio può occuparsi: sulle cartelle di rete gli servono utente e password.
#[cfg(windows)]
fn adatto(l: &Lavoro) -> bool {
    let rete = |p: &str| p.starts_with(r"\\") || sistema::percorso_rete(p) != p;
    let sorgenti_locali = l.origine == Origine::Disco || !l.sorgenti.iter().any(|s| rete(s));
    sorgenti_locali && (!rete(&l.destinazione) || (l.destinazione.starts_with(r"\\") && !l.rete_utente.is_empty() && dati::segreto(&operazioni::segreto_rete(&l.id)).is_some()))
}

#[derive(Serialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Stato {
    No,
    /// Attivo solo dopo l'accesso dell'utente.
    Accesso,
    Attivo,
}

pub fn stato() -> Stato {
    match attivo() {
        false => Stato::No,
        true if cfg!(windows) || (cfg!(target_os = "linux") && sistema::prima_dell_accesso()) => Stato::Attivo,
        true => Stato::Accesso,
    }
}

/// Nomi dei backup pianificati che partono solo quando qualcuno ha effettuato l'accesso.
pub fn esclusi() -> Vec<String> {
    let c = dati::config().unwrap_or_default();
    c.lavori.iter().filter(|l| l.pianificazione.attiva && !spetta(l)).map(|l| l.nome.clone()).collect()
}

/// Attiva il servizio, o aggiorna i backup che può eseguire. Su Windows chiede il permesso di amministratore, ma solo se serve.
pub fn attiva() -> Esito<()> {
    #[cfg(windows)]
    {
        dati::risigilla()?;
        let c = dati::config()?;
        let nuovi: Vec<&Lavoro> = c.lavori.iter().filter(|l| l.pianificazione.attiva && adatto(l) && !win::autorizzato(l)).collect();
        if !attivo() || !nuovi.is_empty() {
            let mut a = vec!["--servizio-installa".to_string(), dati::cartella().display().to_string()];
            a.extend(nuovi.iter().map(|l| format!("{}={}", l.id, impronta(l))));
            sistema::esegui_elevato(&a)?;
        }
    }
    #[cfg(not(windows))]
    if !attivo() {
        sistema::servizio(true, &dati::eseguibile())?;
    }
    // Il processo parte subito dopo: si aspetta di vederlo vivo.
    let fine = Instant::now() + Duration::from_secs(15);
    while !attivo() {
        if Instant::now() > fine {
            return Err(motore::lingua::tr("Il servizio è registrato ma non è partito: riavvia il computer", "The service is registered but did not start: restart the computer"));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Ok(())
}

pub fn disattiva() -> Esito<()> {
    #[cfg(windows)]
    {
        if win::registrata() {
            sistema::esegui_elevato(&["--servizio-togli".into(), dati::cartella().display().to_string()])?;
        }
        sistema::pianificatore(false, &dati::eseguibile())
    }
    #[cfg(not(windows))]
    sistema::servizio(false, &dati::eseguibile())
}

// ---- il processo che esegue i backup ----

#[derive(Serialize, Deserialize)]
pub struct Richiesta {
    pub id: String,
    pub tipo: Option<Tipo>,
}

fn f_richiesta() -> std::path::PathBuf {
    dati::cartella().join("richiesta.json")
}

/// Chiede al servizio di eseguire subito un backup.
pub fn richiedi(r: &Richiesta) -> Esito<()> {
    motore::archivio::scrivi_sicuro(&f_richiesta(), &serde_json::to_vec(r).unwrap()).map_err(|e| e.to_string())
}

#[cfg(unix)]
extern "C" fn segnale(_: i32) {
    CHIUSURA.store(true, Ordering::Relaxed);
}

/// Il servizio si riavvia da solo quando il programma viene aggiornato.
fn versione_su_disco() -> Option<(u64, std::time::SystemTime)> {
    let m = fs::metadata(dati::eseguibile()).ok()?;
    Some((m.len(), m.modified().ok()?))
}

pub fn ciclo() -> i32 {
    static BLOCCO: OnceLock<File> = OnceLock::new();
    let Some(b) = occupa(SERVIZIO, Duration::from_secs(10)) else { return 0 };
    let _ = BLOCCO.set(b);
    #[cfg(unix)]
    // SAFETY: il gestore scrive soltanto una variabile atomica.
    unsafe {
        let f: extern "C" fn(i32) = segnale;
        libc::signal(libc::SIGTERM, f as libc::sighandler_t);
        libc::signal(libc::SIGINT, f as libc::sighandler_t);
    }
    // Su Windows il servizio chiude questo canale quando deve spegnersi (o se si interrompe).
    #[cfg(windows)]
    std::thread::spawn(|| {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        CHIUSURA.store(true, Ordering::Relaxed);
    });
    std::thread::spawn(|| {
        while !in_chiusura() {
            std::thread::sleep(Duration::from_millis(300));
        }
        operazioni::ferma_mia();
    });
    log("INFO", "servizio avviato");
    let nato = versione_su_disco();
    let (mut controllo, mut rapporto): (Option<Instant>, Option<Instant>) = (None, None);
    while !in_chiusura() && versione_su_disco() == nato {
        if let Ok(b) = fs::read(f_richiesta()) {
            let _ = fs::remove_file(f_richiesta());
            if let Ok(r) = serde_json::from_slice::<Richiesta>(&b) {
                if let Err(e) = operazioni::backup_richiesto(&r) {
                    log("ERRORE", &e);
                }
            }
        }
        if controllo.is_none_or(|t| t.elapsed() >= CONTROLLO) {
            operazioni::pianificati(true);
            controllo = Some(Instant::now());
        }
        if rapporto.is_none_or(|t| t.elapsed() >= Duration::from_secs(600)) {
            if let Err(e) = console::rapporto() {
                log("AVVISO", &e);
            }
            rapporto = Some(Instant::now());
        }
        for _ in 0..5 {
            if !in_chiusura() {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    log("INFO", "servizio fermato");
    0
}

#[cfg(windows)]
pub use win::{arresta, installa, ospita, ripristina, togli};

#[cfg(windows)]
mod win {
    use super::*;
    use motore::lingua::tr;
    use std::collections::HashMap;
    use std::ffi::{OsStr, OsString};
    use std::process::{Child, Stdio};
    use std::sync::mpsc;
    use windows_service::service::*;
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
    use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
    use winreg::{RegKey, enums::*};

    const NOME: &str = "UniversalBackup";
    /// Scrivibile solo dagli amministratori, leggibile da tutti.
    const CHIAVE: &str = r"SOFTWARE\wolmuti\Universal Backup\Servizio";

    fn leggi(sotto: &str) -> Option<RegKey> {
        RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(format!(r"{CHIAVE}\{sotto}")).ok()
    }
    fn scrivi(sotto: &str) -> Esito<RegKey> {
        RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey(format!(r"{CHIAVE}\{sotto}")).map(|x| x.0).map_err(|e| e.to_string())
    }
    fn cartelle() -> Vec<String> {
        leggi("Cartelle").map(|k| k.enum_values().flatten().map(|v| v.0).collect()).unwrap_or_default()
    }

    pub fn registrata() -> bool {
        cartelle().iter().any(|c| *c == dati::cartella().display().to_string())
    }
    pub fn autorizzato(l: &Lavoro) -> bool {
        leggi("Autorizzati").and_then(|k| k.get_value::<String, _>(&l.id).ok()).is_some_and(|i| i == impronta(l))
    }

    fn testo(e: windows_service::Error) -> String {
        match e {
            windows_service::Error::Winapi(e) => e.to_string(),
            e => e.to_string(),
        }
    }

    /// Da amministratore: registra la cartella dati e i backup autorizzati, poi crea e avvia il servizio.
    pub fn installa(cartella: &str, autorizzati: &[String]) -> Esito<()> {
        scrivi("Cartelle")?.set_value(cartella, &"").map_err(|e| e.to_string())?;
        let k = scrivi("Autorizzati")?;
        for a in autorizzati {
            let (id, i) = a.split_once('=').ok_or("argomenti")?;
            k.set_value(id, &i).map_err(|e| e.to_string())?;
        }
        // Sostituito dal servizio.
        let _ = sistema::pianificatore(false, &dati::eseguibile());
        ripristina()
    }

    /// Crea e avvia il servizio se c'è almeno una cartella registrata. Lo chiama anche l'installer dopo un aggiornamento.
    pub fn ripristina() -> Esito<()> {
        if cartelle().is_empty() {
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // Un programma eseguito dal sistema deve stare dove solo un amministratore può modificarlo.
        let protetta = std::env::var_os("ProgramFiles").is_some_and(|p| exe.starts_with(p));
        if !protetta {
            return Err(tr("Per usare il servizio installa Universal Backup con il file di installazione", "To use the service install Universal Backup with the installer"));
        }
        let m = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE).map_err(testo)?;
        let info = ServiceInfo {
            name: NOME.into(), display_name: "Universal Backup by wolmuti".into(), service_type: ServiceType::OWN_PROCESS, start_type: ServiceStartType::AutoStart,
            error_control: ServiceErrorControl::Normal, executable_path: exe, launch_arguments: vec![OsString::from("--servizio")], dependencies: vec![], account_name: None, account_password: None,
        };
        let accesso = ServiceAccess::QUERY_STATUS | ServiceAccess::START | ServiceAccess::CHANGE_CONFIG;
        let s = match m.open_service(NOME, accesso) {
            Ok(s) => {
                s.change_config(&info).map_err(testo)?;
                s
            }
            Err(_) => m.create_service(&info, accesso).map_err(testo)?,
        };
        let _ = s.set_description(tr("Esegue i backup pianificati di Universal Backup, anche senza accesso al computer.", "Runs the scheduled backups of Universal Backup, even when nobody is signed in."));
        let riavvia = |s| ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(s) };
        let _ = s.update_failure_actions(ServiceFailureActions { reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(86400)), reboot_msg: None, command: None, actions: Some(vec![riavvia(30), riavvia(120), riavvia(600)]) });
        if s.query_status().map_err(testo)?.current_state == ServiceState::Stopped {
            s.start::<&OsStr>(&[]).map_err(testo)?;
        }
        Ok(())
    }

    /// Ferma il servizio e aspetta che abbia chiuso anche il backup in corso: l'installer può poi sostituire il programma.
    pub fn arresta() -> Esito<()> {
        let m = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(testo)?;
        let Ok(s) = m.open_service(NOME, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS) else { return Ok(()) };
        let _ = s.stop();
        for _ in 0..200 {
            if s.query_status().map_err(testo)?.current_state == ServiceState::Stopped {
                // Il processo finisce un istante dopo averlo dichiarato.
                std::thread::sleep(Duration::from_millis(500));
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Err("servizio ancora attivo".into())
    }

    /// Da amministratore: toglie la cartella dati e, se era l'ultima, anche il servizio.
    pub fn togli(cartella: &str) -> Esito<()> {
        let _ = scrivi("Cartelle")?.delete_value(cartella);
        if !cartelle().is_empty() {
            return Ok(());
        }
        let m = ServiceManager::local_computer(None::<&str>, ServiceManagerAccess::CONNECT).map_err(testo)?;
        let Ok(s) = m.open_service(NOME, ServiceAccess::STOP | ServiceAccess::DELETE | ServiceAccess::QUERY_STATUS) else { return Ok(()) };
        let _ = s.stop();
        s.delete().map_err(testo)
    }

    windows_service::define_windows_service!(avvio, principale);

    /// Punto di ingresso quando è Windows ad avviare il servizio.
    pub fn ospita() -> i32 {
        match windows_service::service_dispatcher::start(NOME, avvio) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{}", testo(e));
                1
            }
        }
    }

    fn principale(_: Vec<OsString>) {
        let (ferma, fermato) = mpsc::channel();
        let Ok(h) = service_control_handler::register(NOME, move |c| match c {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = ferma.send(());
                ServiceControlHandlerResult::NoError
            }
            ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
            _ => ServiceControlHandlerResult::NotImplemented,
        }) else { return };
        let stato = |s: ServiceState| {
            let _ = h.set_service_status(ServiceStatus {
                service_type: ServiceType::OWN_PROCESS, current_state: s, controls_accepted: if s == ServiceState::Running { ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN } else { ServiceControlAccept::empty() },
                exit_code: ServiceExitCode::Win32(0), checkpoint: 0, wait_hint: Duration::from_secs(30), process_id: None,
            });
        };
        stato(ServiceState::Running);
        let mut figli: HashMap<String, (Child, Instant)> = HashMap::new();
        loop {
            let ora = cartelle();
            // Una cartella tolta dall'elenco: chiudendo il canale il suo processo finisce da solo.
            figli.retain(|c, _| ora.contains(c));
            for c in ora {
                let finito = figli.get_mut(&c).is_none_or(|(f, da)| f.try_wait().is_ok_and(|x| x.is_some()) && da.elapsed() > Duration::from_secs(30));
                if finito && std::path::Path::new(&c).join("impostazioni.json").is_file()
                    && let Ok(exe) = std::env::current_exe()
                    && let Ok(f) = sistema::comando(&exe.to_string_lossy()).arg("--ciclo").env("UNIVERSAL_BACKUP_DATI", &c).env("UNIVERSAL_BACKUP_SERVIZIO", "1")
                        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()
                {
                    figli.insert(c, (f, Instant::now()));
                }
            }
            if !matches!(fermato.recv_timeout(Duration::from_secs(2)), Err(mpsc::RecvTimeoutError::Timeout)) {
                break;
            }
        }
        stato(ServiceState::StopPending);
        for (f, _) in figli.values_mut() {
            drop(f.stdin.take());
        }
        let fine = Instant::now() + Duration::from_secs(25);
        for (f, _) in figli.values_mut() {
            while matches!(f.try_wait(), Ok(None)) {
                if Instant::now() > fine {
                    let _ = f.kill();
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        stato(ServiceState::Stopped);
    }
}
