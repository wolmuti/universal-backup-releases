//! Finestra e icona vicino all'ora (Windows), nella barra dei menu (macOS) o nel pannello (Linux).
//! Con la X la finestra si chiude ma il programma resta attivo; si esce dal menu dell'icona o dalle Impostazioni.
use crate::{avvisi, dati, operazioni, servizi, servizio, sistema};
use motore::lingua::{self, tr};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Wry};

const ICONA: &str = "principale";
const FINESTRA: &str = "main";

fn f_mostra() -> PathBuf {
    dati::cartella().join("mostra")
}

/// Un solo programma aperto per volta: se c'è già, gli si chiede di mostrare la finestra.
pub fn unica() -> Option<fs::File> {
    if let Some(f) = servizio::occupa(servizio::FINESTRA, Duration::ZERO) {
        return Some(f);
    }
    #[cfg(windows)]
    // SAFETY: nessun puntatore. Permette all'altro processo di portare la finestra in primo piano.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(u32::MAX);
    }
    let _ = fs::write(f_mostra(), "");
    // Se l'altro si sta chiudendo (aggiornamento, riapertura da amministratore) si prende il suo posto.
    for _ in 0..25 {
        if let Some(f) = servizio::occupa(servizio::FINESTRA, Duration::ZERO) {
            let _ = fs::remove_file(f_mostra());
            return Some(f);
        }
        if !f_mostra().exists() {
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    None
}

/// Su macOS l'icona nel Dock c'è solo con la finestra aperta; quella nella barra dei menu resta sempre.
fn nel_dock(_app: &AppHandle, _si: bool) {
    #[cfg(target_os = "macos")]
    let _ = _app.set_activation_policy(if _si { tauri::ActivationPolicy::Regular } else { tauri::ActivationPolicy::Accessory });
}

pub fn mostra(app: &AppHandle) {
    nel_dock(app, true);
    if let Some(f) = app.get_webview_window(FINESTRA) {
        let _ = f.unminimize().and_then(|_| f.show()).and_then(|_| f.set_focus());
        return;
    }
    let r = app.config().app.windows.first().ok_or("finestra".to_string()).and_then(|c| {
        tauri::WebviewWindowBuilder::from_config(app, c).and_then(|b| b.build()).map_err(|e| e.to_string())
    });
    if let Err(e) = r {
        servizi::log("ERRORE", &e);
    }
}

/// Esce davvero, fermando prima l'operazione che sta eseguendo questo programma (non quelle del servizio).
pub fn esci(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        operazioni::ferma_mia();
        app.exit(0);
    });
}

fn resta_attivo() -> bool {
    !sistema::nella_iso() && !dati::config().is_ok_and(|c| c.chiudi_esce || c.condizioni < dati::VERSIONE_CONDIZIONI)
}

#[cfg(target_os = "linux")]
fn icona_possibile() -> bool {
    // La libreria dell'icona interrompe il programma se manca: si controlla prima.
    [c"libayatana-appindicator3.so.1", c"libappindicator3.so.1", c"libayatana-appindicator3.so", c"libappindicator3.so"].iter().any(|n| {
        // SAFETY: il nome termina con zero.
        !unsafe { libc::dlopen(n.as_ptr(), libc::RTLD_LAZY) }.is_null()
    })
}

/// Vero se il pannello mostra davvero le icone: GNOME, per esempio, richiede un'estensione.
fn icona_visibile() -> bool {
    #[cfg(target_os = "linux")]
    return icona_possibile() && sistema::esegui(sistema::comando("busctl").args(["--user", "status", "org.kde.StatusNotifierWatcher"])).is_ok();
    #[cfg(not(target_os = "linux"))]
    true
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let lavori = dati::config().map(|c| c.lavori).unwrap_or_default();
    let esegui = Submenu::with_id(app, "esegui", tr("Esegui un backup", "Run a backup"), !lavori.is_empty())?;
    for l in &lavori {
        esegui.append(&MenuItem::with_id(app, format!("backup:{}", l.id), &l.nome, true, None::<&str>)?)?;
    }
    Menu::with_items(app, &[
        &MenuItem::with_id(app, "apri", tr("Apri Universal Backup", "Open Universal Backup"), true, None::<&str>)?,
        &esegui,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "esci", tr("Esci", "Quit"), true, None::<&str>)?,
    ])
}

fn crea_icona(app: &AppHandle) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    if !icona_possibile() {
        return Ok(());
    }
    let mut b = TrayIconBuilder::with_id(ICONA).tooltip("Universal Backup").menu(&menu(app)?).show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(|app, e| match e.id().as_ref() {
            "apri" => mostra(app),
            "esci" => esci(app),
            id => {
                if let Some(id) = id.strip_prefix("backup:").map(String::from) {
                    std::thread::spawn(move || {
                        if let Err(e) = operazioni::avvia_backup(&id, None) {
                            avvisi::mostra("Universal Backup", &e);
                        }
                    });
                }
            }
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                mostra(t.app_handle());
            }
        });
    if let Some(i) = app.default_window_icon() {
        b = b.icon(i.clone());
    }
    b.build(app).map(|_| ())
}

/// Ciò che serve finché il programma è attivo: richieste di mostrare la finestra, backup pianificati, avvisi, menu aggiornato.
fn sorveglia(app: AppHandle) {
    let mut controllo: Option<Instant> = None;
    let mut visti = chrono::Local::now();
    let mut scritto = (String::new(), String::new());
    std::thread::spawn(servizi::statistiche);
    std::thread::spawn(|| {
        // Un aggiornamento da una versione che usava il timer, o un servizio tolto a mano.
        if !cfg!(windows) && !dati::portatile() && dati::config().is_ok_and(|c| c.pianificatore == Some(true)) && let Err(e) = servizio::attiva() {
            servizi::log("AVVISO", &e);
        }
        loop {
            operazioni::pianificati(false);
            std::thread::sleep(servizio::CONTROLLO);
        }
    });
    loop {
        if fs::remove_file(f_mostra()).is_ok() {
            let a = app.clone();
            let _ = app.run_on_main_thread(move || mostra(&a));
        }
        if controllo.is_none_or(|t| t.elapsed() >= Duration::from_secs(3)) {
            controllo = Some(Instant::now());
            visti = avvisi::mostra_nuovi(visti);
            let p = operazioni::progresso();
            let testo = if p.attivo { format!("Universal Backup · {}", p.nome) } else { "Universal Backup".into() };
            let voci = dati::config().map(|c| c.lavori.iter().map(|l| format!("{}{}", l.id, l.nome)).collect::<String>()).unwrap_or_default() + lingua::corrente();
            if let Some(t) = app.tray_by_id(ICONA) {
                if testo != scritto.0 {
                    let _ = t.set_tooltip(Some(&testo));
                }
                if voci != scritto.1 && let Ok(m) = menu(&app) {
                    let _ = t.set_menu(Some(m));
                }
            }
            scritto = (testo, voci);
        }
        std::thread::sleep(Duration::from_millis(400));
    }
}

fn avvisa_chiusura() {
    if dati::modifica(|c| std::mem::replace(&mut c.avviso_chiusura, true)).unwrap_or(true) {
        return;
    }
    let dove = if !icona_visibile() {
        tr("Per riaprirlo usa di nuovo la sua icona tra i programmi.", "To open it again use its icon among your apps.")
    } else if cfg!(target_os = "macos") {
        tr("Lo trovi nella barra dei menu, in alto.", "Find it in the menu bar, at the top.")
    } else if cfg!(windows) {
        tr("Lo trovi vicino all'ora, in basso a destra. Per chiuderlo: tasto destro, Esci.", "Find it next to the clock, at the bottom right. To close it: right click, Quit.")
    } else {
        tr("Lo trovi tra le icone del pannello.", "Find it among the panel icons.")
    };
    avvisi::mostra(&tr("Universal Backup resta attivo", "Universal Backup stays active"), &dove);
}

/// Tiene aperto il programma dopo la chiusura della finestra.
pub fn evento(app: &AppHandle, e: RunEvent) {
    match e {
        RunEvent::ExitRequested { code: None, api, .. } if resta_attivo() => {
            api.prevent_exit();
            nel_dock(app, false);
            std::thread::spawn(avvisa_chiusura);
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => mostra(app),
        _ => {}
    }
}

/// `nascosto`: solo l'icona, all'accesso dell'utente.
pub fn prepara(app: &AppHandle, nascosto: bool) {
    if !sistema::nella_iso() && let Err(e) = crea_icona(app) {
        servizi::log("AVVISO", &e.to_string());
    }
    if !nascosto || !resta_attivo() {
        mostra(app);
    } else {
        nel_dock(app, false);
    }
    let a = app.clone();
    std::thread::spawn(move || sorveglia(a));
}
