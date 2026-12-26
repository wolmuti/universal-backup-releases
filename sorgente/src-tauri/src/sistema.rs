//! Ciò che cambia da un sistema operativo all'altro: pianificatore, copie shadow, dischi, permessi.
use motore::immagine::{Immagine, Tratto};
use motore::modelli::{DiscoScelto, Lavoro};
use motore::{Esito, Osservatore, lingua::tr, ripristino};
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Ogni quanti minuti l'attività di Windows controlla se c'è un backup da fare.
const OGNI_MINUTI: u32 = 10;

/// Fa parte del percorso dei backup, quindi non deve cambiare. Su macOS il nome di rete dipende dalla rete a cui si è
/// collegati: si usa quello scelto in Impostazioni di Sistema.
pub fn computer() -> String {
    #[cfg(target_os = "macos")]
    {
        static NOME: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        if let Some(n) = NOME.get_or_init(|| esegui(comando("scutil").args(["--get", "ComputerName"])).ok().map(|n| n.trim().to_string()).filter(|n| !n.is_empty())) {
            return n.clone();
        }
    }
    gethostname::gethostname().to_string_lossy().split('.').next().unwrap_or("computer").to_string()
}

pub fn amministratore() -> bool {
    #[cfg(unix)]
    // SAFETY: nessun argomento, non può fallire.
    return unsafe { libc::geteuid() } == 0;
    #[cfg(windows)]
    // SAFETY: nessun argomento.
    return unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() } != 0;
}

/// Comando senza finestra nera su Windows e senza le variabili che l'AppImage aggiunge per sé.
pub fn comando(p: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(target_os = "linux")]
    if std::env::var_os("APPIMAGE").is_some() {
        for v in ["LD_LIBRARY_PATH", "PYTHONPATH", "PYTHONHOME", "GTK_PATH", "GIO_MODULE_DIR", "GDK_PIXBUF_MODULE_FILE"] {
            c.env_remove(v);
        }
    }
    c
}

pub fn esegui(c: &mut Command) -> Esito<String> {
    let nome = c.get_program().to_string_lossy().into_owned();
    let o = c.output().map_err(|e| format!("{nome}: {e}"))?;
    let testo = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if !o.status.success() {
        let e = testo(&o.stderr);
        return Err(format!("{nome}: {}", if e.is_empty() { testo(&o.stdout) } else { e }));
    }
    Ok(testo(&o.stdout))
}

/// Comando scritto dall'utente, eseguito dalla shell del sistema.
pub fn shell(riga: &str) -> Esito<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = comando("cmd");
        c.raw_arg(format!("/S /C \"{riga}\""));
        esegui(&mut c)
    }
    #[cfg(not(windows))]
    esegui(comando("sh").args(["-c", riga]))
}

#[cfg(windows)]
fn powershell(script: &str) -> Esito<String> {
    esegui(comando("powershell").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]))
}

// ---- pianificatore del sistema ----

fn xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Attività di Windows: anche a batteria, senza limite di durata, recuperando gli orari persi.
#[cfg_attr(not(windows), allow(dead_code))]
fn attivita_windows(exe: &Path, amministratore: bool) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>wolmuti</Author><Description>Universal Backup: esegue i backup pianificati</Description></RegistrationInfo>
  <Triggers><TimeTrigger><Repetition><Interval>PT{OGNI_MINUTI}M</Interval></Repetition><StartBoundary>2026-01-01T00:00:00</StartBoundary><Enabled>true</Enabled></TimeTrigger></Triggers>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>{}</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Enabled>true</Enabled></Settings>
  <Actions Context="Author"><Exec><Command>{}</Command><Arguments>--pianificati</Arguments></Exec></Actions>
</Task>"#,
        if amministratore { "HighestAvailable" } else { "LeastPrivilege" },
        xml(&exe.display().to_string())
    )
}

/// Agente di macOS: `sempre` = resta attivo e, se si chiude, riparte.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn agente_macos(nome: &str, exe: &Path, argomento: &str, sempre: bool) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{nome}</string>
<key>ProgramArguments</key><array><string>{}</string><string>{argomento}</string></array>
<key>AssociatedBundleIdentifiers</key><string>com.wolmuti.universalbackup</string>
<key>RunAtLoad</key><true/><key>KeepAlive</key><{sempre}/><key>ThrottleInterval</key><integer>30</integer><key>ExitTimeOut</key><integer>40</integer>
</dict></plist>"#,
        xml(&exe.display().to_string()),
    )
}

/// Percorso tra virgolette per i file di systemd e .desktop.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn virgolette(p: &str) -> String {
    format!("\"{}\"", p.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))
}

/// `dati`: per l'amministratore di sistema (root) la cartella dati si indica, perché l'unità non è legata a un utente.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn unita_systemd(exe: &Path, dati: Option<&Path>) -> String {
    let e = virgolette(&exe.display().to_string());
    let (ambiente, quando) = match dati {
        Some(d) => (format!("Environment={}\n", virgolette(&format!("UNIVERSAL_BACKUP_DATI={}", d.display()))), "multi-user.target"),
        None => (String::new(), "default.target"),
    };
    format!("[Unit]\nDescription=Universal Backup by wolmuti\n\n[Service]\nExecStart={e} --ciclo\n{ambiente}Restart=always\nRestartSec=30\nTimeoutStopSec=40\nNice=10\n\n[Install]\nWantedBy={quando}\n")
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn casa(p: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(p)
}

/// Attiva (o toglie) il servizio, che parte con il computer.
#[cfg(target_os = "linux")]
pub fn servizio(attivo: bool, exe: &Path) -> Esito<()> {
    const UNITA: &str = "universal-backup.service";
    let radice = amministratore();
    let dir = if radice { PathBuf::from("/etc/systemd/system") } else { casa(".config/systemd/user") };
    let ctl = |a: &[&str]| {
        let mut c = comando("systemctl");
        if !radice {
            c.arg("--user");
        }
        esegui(c.args(a))
    };
    // Le prime beta usavano un timer.
    if dir.join("universal-backup.timer").exists() {
        let _ = ctl(&["disable", "--now", "universal-backup.timer"]);
        let _ = std::fs::remove_file(dir.join("universal-backup.timer"));
    }
    if !attivo {
        let _ = ctl(&["disable", "--now", UNITA]);
        let _ = std::fs::remove_file(dir.join(UNITA));
        let _ = ctl(&["daemon-reload"]);
        return Ok(());
    }
    let dati = crate::dati::cartella();
    std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join(UNITA), unita_systemd(exe, radice.then_some(&dati)))).map_err(|e| e.to_string())?;
    if !radice {
        // Tiene attivi i servizi dell'utente dall'accensione. Se il sistema non lo concede, partono all'accesso.
        let _ = esegui(comando("loginctl").arg("enable-linger"));
    }
    ctl(&["daemon-reload"]).and_then(|_| ctl(&["enable", UNITA])).and_then(|_| ctl(&["restart", UNITA])).map(|_| ()).map_err(non_registrato)
}

/// Il servizio parte già all'accensione del computer.
#[cfg(target_os = "linux")]
pub fn prima_dell_accesso() -> bool {
    let utente = || esegui(comando("id").arg("-un")).unwrap_or_default();
    amministratore() || Path::new("/var/lib/systemd/linger").join(utente()).exists()
}
#[cfg(not(target_os = "linux"))]
pub fn prima_dell_accesso() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn agente(nome: &str, contenuto: Option<String>) -> Esito<()> {
    let p = casa("Library/LaunchAgents").join(format!("{nome}.plist"));
    let _ = esegui(comando("launchctl").arg("unload").arg(&p));
    let Some(c) = contenuto else {
        let _ = std::fs::remove_file(p);
        return Ok(());
    };
    std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, c)).map_err(|e| e.to_string())?;
    esegui(comando("launchctl").arg("load").arg(&p)).map(|_| ()).map_err(non_registrato)
}

#[cfg(target_os = "macos")]
pub fn servizio(attivo: bool, exe: &Path) -> Esito<()> {
    const NOME: &str = "com.wolmuti.universalbackup";
    if attivo {
        posto_fisso(exe)?;
    }
    agente(NOME, attivo.then(|| agente_macos(NOME, exe, "--ciclo", true)))
}

/// Un'app aperta dall'immagine .dmg, o da Download senza averla spostata, gira da una cartella provvisoria:
/// da lì non si può aggiornare né avviare al prossimo accesso.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn posto_fisso(exe: &Path) -> Esito<()> {
    let p = exe.to_string_lossy();
    if cfg!(target_os = "macos") && (p.contains("/AppTranslocation/") || p.starts_with("/Volumes/Universal Backup")) {
        return Err(tr("Sposta prima Universal Backup nella cartella Applicazioni e riaprilo da lì", "First move Universal Backup to the Applications folder and open it from there"));
    }
    Ok(())
}

/// macOS lascia leggere Posta, Messaggi, Safari e altre cartelle solo con l'«Accesso completo al disco».
pub fn accesso_disco() -> bool {
    // Il file dei permessi si apre solo se l'accesso è stato concesso.
    #[cfg(target_os = "macos")]
    return !File::open(casa("Library/Application Support/com.apple.TCC/TCC.db")).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
    #[cfg(not(target_os = "macos"))]
    true
}

/// Apre il programma, solo come icona, quando l'utente accede al computer.
pub fn avvio_automatico(attivo: bool, exe: &Path) -> Esito<()> {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let k = RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run").map_err(|e| e.to_string())?.0;
        if !attivo {
            // Lo stesso nome lo toglie anche la disinstallazione.
            let _ = k.delete_value("Universal Backup");
            return Ok(());
        }
        k.set_value("Universal Backup", &format!("\"{}\" --nascosto", exe.display())).map_err(|e| e.to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| casa(".config"));
        let p = config.join("autostart/universal-backup.desktop");
        if !attivo {
            let _ = std::fs::remove_file(p);
            return Ok(());
        }
        let testo = format!("[Desktop Entry]\nType=Application\nName=Universal Backup\nExec={} --nascosto\nIcon=universal-backup\nX-GNOME-Autostart-enabled=true\n", virgolette(&exe.display().to_string()).replace("$$", "\\$"));
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, testo)).map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        const NOME: &str = "com.wolmuti.universalbackup.icona";
        // Solo il file: caricandolo adesso si aprirebbe un secondo programma.
        let p = casa("Library/LaunchAgents").join(format!("{NOME}.plist"));
        if !attivo {
            let _ = std::fs::remove_file(p);
            return Ok(());
        }
        posto_fisso(exe)?;
        std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, agente_macos(NOME, exe, "--nascosto", false))).map_err(|e| e.to_string())
    }
}

/// Esegue questo stesso programma da amministratore, con la richiesta di Windows, e ne aspetta la fine.
#[cfg(windows)]
pub fn esegui_elevato(argomenti: &[String]) -> Esito<()> {
    use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject}, UI::Shell::*};
    let largo = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // Un percorso di Windows non contiene virgolette; una barra finale davanti a una virgoletta va raddoppiata.
    let riga = argomenti.iter().map(|a| format!("\"{a}{}\"", if a.ends_with('\\') { "\\" } else { "" })).collect::<Vec<_>>().join(" ");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (verbo, file, riga) = (largo("runas"), largo(&exe.to_string_lossy()), largo(&riga));
    // SAFETY: la struttura è azzerata e i testi, terminati da zero, vivono fino alla fine della chiamata.
    unsafe {
        let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
        i.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        (i.lpVerb, i.lpFile, i.lpParameters) = (verbo.as_ptr(), file.as_ptr(), riga.as_ptr());
        if ShellExecuteExW(&mut i) == 0 || i.hProcess.is_null() {
            return Err(tr("Windows non ha concesso i permessi di amministratore", "Windows did not grant administrator rights"));
        }
        let mut codice = 1;
        WaitForSingleObject(i.hProcess, INFINITE);
        GetExitCodeProcess(i.hProcess, &mut codice);
        CloseHandle(i.hProcess);
        if codice != 0 {
            return Err(tr("Windows non ha accettato il servizio: i dettagli sono nel registro del programma", "Windows did not accept the service: details are in the program log"));
        }
    }
    Ok(())
}

/// Una lettera di rete ("Z:\") esiste solo per l'utente che l'ha collegata: il percorso "\\server\cartella" vale per tutti.
pub fn percorso_rete(p: &str) -> String {
    #[cfg(windows)]
    if p.as_bytes().get(1) == Some(&b':') && p.as_bytes()[0].is_ascii_alphabetic() {
        use windows_sys::Win32::NetworkManagement::WNet::WNetGetConnectionW;
        let lettera: Vec<u16> = p[..2].encode_utf16().chain([0]).collect();
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        // SAFETY: `n` è la dimensione reale del buffer.
        if unsafe { WNetGetConnectionW(lettera.as_ptr(), b.as_mut_ptr(), &mut n) } == 0 {
            let u = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(0)]);
            if u.starts_with(r"\\") {
                return format!("{u}{}", p[2..].trim_end_matches('\\'));
            }
        }
    }
    p.into()
}

/// Il servizio di Windows si presenta al NAS con le credenziali scritte nel backup.
#[cfg(windows)]
pub fn collega_rete(percorso: &str, utente: &str, password: &str) -> Esito<()> {
    use windows_sys::Win32::NetworkManagement::WNet::{NETRESOURCEW, RESOURCETYPE_DISK, WNetAddConnection2W};
    let condivisa = percorso.trim_start_matches('\\').split('\\').take(2).collect::<Vec<_>>().join("\\");
    let largo = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (r, u, p) = (largo(&format!(r"\\{condivisa}")), largo(utente), largo(password));
    // SAFETY: i testi terminano con zero e vivono fino alla fine della chiamata.
    let e = unsafe {
        let mut n: NETRESOURCEW = std::mem::zeroed();
        n.dwType = RESOURCETYPE_DISK;
        n.lpRemoteName = r.as_ptr() as *mut u16;
        WNetAddConnection2W(&n, p.as_ptr(), u.as_ptr(), 0)
    };
    // 1219 = già collegato con altre credenziali: se poi non si può scrivere lo dirà il backup.
    if e != 0 && e != 1219 {
        return Err(tr(&format!("Non riesco ad accedere a \\\\{condivisa}: {}", std::io::Error::from_raw_os_error(e as i32)), &format!("Cannot access \\\\{condivisa}: {}", std::io::Error::from_raw_os_error(e as i32))));
    }
    Ok(())
}

/// Sostituto del servizio, se l'utente non concede i permessi: un'attività che gira solo dopo l'accesso.
#[cfg(windows)]
pub fn pianificatore(attivo: bool, exe: &Path) -> Esito<()> {
    const NOME: &str = "Universal Backup by wolmuti";
    if !attivo {
        let _ = esegui(comando("schtasks").args(["/Delete", "/F", "/TN", NOME]));
        return Ok(());
    }
    let f = crate::dati::cartella().join("attivita.xml");
    let mut b = vec![0xff, 0xfe];
    b.extend(attivita_windows(exe, amministratore()).encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&f, b).map_err(|e| e.to_string())?;
    let r = esegui(comando("schtasks").args(["/Create", "/F", "/TN", NOME, "/XML"]).arg(&f));
    let _ = std::fs::remove_file(f);
    r.map(|_| ()).map_err(non_registrato)
}

fn non_registrato(e: String) -> String {
    tr(&format!("Il sistema non ha accettato l'esecuzione automatica: i backup pianificati partiranno solo con il programma aperto ({e})"),
       &format!("The system did not accept automatic execution: scheduled backups will run only while the program is open ({e})"))
}

// ---- copie shadow di Windows, per leggere i file aperti ----

#[derive(Default)]
pub struct Shadow {
    /// (volume "C:\", percorso della copia, identificativo)
    copie: Vec<(String, String, String)>,
}

impl Shadow {
    #[cfg(not(windows))]
    pub fn crea(_: &[String], _: &mut Vec<String>) -> Self {
        Self::default()
    }

    #[cfg(windows)]
    pub fn crea(sorgenti: &[String], avvisi: &mut Vec<String>) -> Self {
        let mut s = Self::default();
        let mut volumi: Vec<String> = sorgenti.iter().filter(|p| p.as_bytes().get(1) == Some(&b':') && p.as_bytes()[0].is_ascii_alphabetic()).map(|p| format!("{}:\\", p[..1].to_uppercase())).collect();
        volumi.sort();
        volumi.dedup();
        for v in volumi {
            let r = powershell(&format!(
                "$ErrorActionPreference='Stop'; $r=Invoke-CimMethod -ClassName Win32_ShadowCopy -MethodName Create -Arguments @{{Volume='{v}'}}; if ($r.ReturnValue -ne 0) {{ throw \"VSS $($r.ReturnValue)\" }}; $s=Get-CimInstance Win32_ShadowCopy | Where-Object ID -eq $r.ShadowID; \"$($s.ID)|$($s.DeviceObject)\""
            ));
            match r.as_deref().map(|r| r.split_once('|')) {
                Ok(Some((id, dev))) if dev.starts_with(r"\\?\") => s.copie.push((v, format!("{}\\", dev.trim()), id.trim().into())),
                x => {
                    let e = x.err().cloned().unwrap_or_default();
                    avvisi.push(tr(&format!("Copia shadow di {v} non riuscita: i file aperti potrebbero mancare ({e})"), &format!("Shadow copy of {v} failed: open files may be missing ({e})")));
                }
            }
        }
        s
    }

    pub fn mappa(&self, p: &Path) -> PathBuf {
        let t = p.to_string_lossy();
        for (v, dev, _) in &self.copie {
            if t.len() >= 3 && t.is_char_boundary(3) && t[..3].eq_ignore_ascii_case(v) {
                return PathBuf::from(format!("{dev}{}", &t[3..]));
            }
        }
        p.into()
    }

    /// Dispositivo della copia di un volume ("C:\\"), da leggere per intero.
    pub fn volume(&self, v: &str) -> Option<PathBuf> {
        self.copie.iter().find(|c| c.0.eq_ignore_ascii_case(v)).map(|c| c.1.trim_end_matches('\\').into())
    }
}

impl Drop for Shadow {
    fn drop(&mut self) {
        #[cfg(windows)]
        for (_, _, id) in &self.copie {
            let _ = powershell(&format!("Get-CimInstance Win32_ShadowCopy | Where-Object ID -eq '{id}' | Remove-CimInstance"));
        }
    }
}

// ---- dischi ----

/// Un disco o una sua partizione.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Disco {
    pub percorso: String,
    /// Resta uguale anche se il disco cambia porta o lettera.
    pub id: String,
    pub nome: String,
    pub byte: u64,
    /// È in uso dal sistema: non si può sovrascrivere. I dischi esterni montati in /media si smontano da soli.
    pub sistema: bool,
    /// Contiene la cartella dei backup.
    pub archivio: bool,
    pub esterno: bool,
    /// Byte di un settore, come lo vede il sistema.
    pub settore: u32,
    pub partizioni: Vec<Disco>,
    /// Punti di montaggio; su Windows le lettere ("C:\").
    #[serde(skip)]
    montaggi: Vec<String>,
    /// Linux: il dispositivo e quelli che contiene (partizioni, volumi cifrati o logici).
    #[serde(skip)]
    nodi: Vec<String>,
    /// Posizione della partizione nel disco.
    #[serde(skip)]
    inizio: u64,
}

fn testo(v: &serde_json::Value) -> String {
    // Le lettere mancanti arrivano da PowerShell come carattere nullo.
    v.as_str().map(String::from).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }).trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string()
}

fn elenco(v: &serde_json::Value) -> impl Iterator<Item = &serde_json::Value> {
    v.as_array().into_iter().flatten()
}

fn unisci(parti: &[&str]) -> String {
    parti.iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

/// Il numero di serie, altrimenti l'identificativo della tabella delle partizioni, altrimenti il percorso.
fn id_disco(serie: &str, tabella: &str, percorso: &str, byte: u64) -> String {
    match (serie, tabella) {
        (s, _) if !s.is_empty() => format!("{s}:{byte}"),
        (_, t) if !t.is_empty() => t.into(),
        _ => percorso.into(),
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn leggi_lsblk(json: &str) -> Vec<Disco> {
    fn visita(v: &serde_json::Value, d: &mut Disco) {
        d.montaggi.extend(elenco(&v["mountpoints"]).filter_map(|m| m.as_str()).map(String::from));
        d.nodi.push(testo(&v["path"]));
        elenco(&v["children"]).for_each(|c| visita(c, d));
    }
    let leggi = |v: &serde_json::Value| {
        let mut d = Disco { percorso: testo(&v["path"]), byte: v["size"].as_u64().unwrap_or(0), ..Default::default() };
        visita(v, &mut d);
        d.sistema = d.montaggi.iter().any(|m| !m.starts_with("/media/") && !m.starts_with("/run/media/"));
        d
    };
    let breve = |p: &str| p.trim_start_matches("/dev/").to_string();
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    elenco(&v["blockdevices"]).filter(|d| d["type"] == "disk" && d["size"].as_u64().unwrap_or(0) > 0 && !["/dev/zram", "/dev/fd"].iter().any(|x| testo(&d["path"]).starts_with(x)))
        .map(|v| {
            let mut d = leggi(v);
            d.id = id_disco(&testo(&v["serial"]), &testo(&v["ptuuid"]), &d.percorso, d.byte);
            d.nome = unisci(&[&breve(&d.percorso), &testo(&v["model"]), &testo(&v["label"])]);
            d.esterno = v["tran"] == "usb" || v["rm"] == true;
            d.settore = v["log-sec"].as_u64().unwrap_or(512) as u32;
            d.partizioni = elenco(&v["children"]).filter(|p| p["type"] == "part").map(|v| {
                let mut p = leggi(v);
                let uuid = [testo(&v["partuuid"]), testo(&v["uuid"])].into_iter().find(|u| !u.is_empty());
                p.id = uuid.unwrap_or_else(|| p.percorso.clone());
                let etichetta = ["label", "partlabel", "fstype"].iter().map(|k| testo(&v[*k])).find(|e| !e.is_empty()).unwrap_or_default();
                p.nome = unisci(&[&breve(&p.percorso), &etichetta]);
                p
            }).collect();
            d
        })
        .collect()
}

#[cfg(windows)]
const ELENCO_DISCHI: &str = "$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; \
$v=@{}; Get-Volume | Where-Object DriveLetter | ForEach-Object { $v[[string]$_.DriveLetter]=$_ }; \
$d=@(Get-Disk | Where-Object { $_.Size -gt 0 -and -not $_.IsOffline } | Sort-Object Number | ForEach-Object { $n=$_.Number; \
$p=@(Get-Partition -DiskNumber $n -ErrorAction SilentlyContinue | ForEach-Object { $l=([string]$_.DriveLetter).Trim([char]0); $w=if($l){$v[$l]}; \
@{numero=$_.PartitionNumber; lettera=$l; etichetta=[string]$w.FileSystemLabel; fs=[string]$w.FileSystem; inizio=$_.Offset; byte=$_.Size; tipo=[string]$_.Type; guid=[string]$_.Guid; sistema=[bool]($_.IsBoot -or $_.IsSystem)} }); \
@{numero=$n; nome=[string]$_.FriendlyName; serie=[string]$_.SerialNumber; tabella=[string]$_.Guid+[string]$_.Signature; byte=$_.Size; settore=$_.LogicalSectorSize; sistema=[bool]($_.IsBoot -or $_.IsSystem); bus=[string]$_.BusType; parti=$p} }); \
ConvertTo-Json -InputObject $d -Depth 4 -Compress";

#[cfg_attr(not(windows), allow(dead_code))]
fn leggi_dischi_windows(json: &str) -> Vec<Disco> {
    let v: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).unwrap_or_default();
    let numero = |v: &serde_json::Value| v.as_u64().unwrap_or(0);
    elenco(&v).map(|d| {
        let n = numero(&d["numero"]);
        let percorso = format!(r"\\.\PhysicalDrive{n}");
        let byte = numero(&d["byte"]);
        let id = id_disco(&testo(&d["serie"]), &testo(&d["tabella"]), &percorso, byte);
        let partizioni: Vec<Disco> = elenco(&d["parti"]).map(|p| {
            let (k, lettera, tipo) = (numero(&p["numero"]), testo(&p["lettera"]), testo(&p["tipo"]));
            let inizio = numero(&p["inizio"]);
            let guid = testo(&p["guid"]);
            let descrizione = match (testo(&p["etichetta"]), tipo.as_str()) {
                (e, _) if !e.is_empty() => e,
                (_, "System") => "EFI".into(),
                (_, "Reserved") => "MSR".into(),
                (_, "Recovery") => tr("Ripristino di Windows", "Windows recovery"),
                _ if lettera.is_empty() => tr(&format!("Partizione {k}"), &format!("Partition {k}")),
                _ => String::new(),
            };
            Disco {
                percorso: format!(r"\\.\Harddisk{n}Partition{k}"),
                id: if guid.is_empty() { format!("{id}/{inizio}") } else { guid },
                nome: unisci(&[&if lettera.is_empty() { String::new() } else { format!("{lettera}:") }, &descrizione]),
                byte: numero(&p["byte"]), sistema: p["sistema"] == true, inizio,
                montaggi: if lettera.is_empty() { vec![] } else { vec![format!("{}:\\", lettera.to_uppercase())] },
                // Le copie shadow esistono solo per questi file system.
                nodi: if ["NTFS", "ReFS"].contains(&testo(&p["fs"]).as_str()) { vec!["vss".into()] } else { vec![] },
                ..Default::default()
            }
        }).collect();
        Disco {
            id, byte, percorso, nome: unisci(&[&tr(&format!("Disco {n}"), &format!("Disk {n}")), &testo(&d["nome"])]),
            sistema: d["sistema"] == true || partizioni.iter().any(|p| p.sistema), esterno: d["bus"] == "USB", settore: d["settore"].as_u64().unwrap_or(512) as u32,
            montaggi: partizioni.iter().flat_map(|p| p.montaggi.clone()).collect(), partizioni, ..Default::default()
        }
    }).collect()
}

/// Dispositivo che contiene una cartella, anche se non esiste ancora. Vuoto se è in rete.
#[cfg(target_os = "linux")]
fn dispositivo(cartella: &Path) -> String {
    let c = cartella.ancestors().find_map(|a| a.canonicalize().ok()).unwrap_or_else(|| "/".into());
    // Con btrfs risponde "/dev/sda2[/@home]".
    esegui(comando("findmnt").args(["-n", "-o", "SOURCE", "-T"]).arg(c)).map(|s| s.lines().last().unwrap_or("").split('[').next().unwrap_or("").to_string()).unwrap_or_default()
}

/// Dischi collegati; `cartelle` sono quelle dei backup, per segnalare i dischi che le contengono.
pub fn dischi(cartelle: &[&Path]) -> Esito<Vec<Disco>> {
    #[cfg(target_os = "linux")]
    {
        // Senza NAME lsblk non annida le partizioni sotto il disco.
        let j = esegui(comando("lsblk").args(["-J", "-b", "-o", "NAME,PATH,MODEL,SERIAL,SIZE,TYPE,TRAN,RM,LABEL,PARTLABEL,FSTYPE,UUID,PARTUUID,PTUUID,MOUNTPOINTS,LOG-SEC"]))?;
        let mut v = leggi_lsblk(&j);
        let nodi: Vec<String> = cartelle.iter().map(|c| dispositivo(c)).filter(|d| !d.is_empty()).collect();
        segna_archivio(&mut v, |x| nodi.iter().any(|d| x.nodi.contains(d)));
        Ok(v)
    }
    #[cfg(windows)]
    {
        let mut v = leggi_dischi_windows(&powershell(ELENCO_DISCHI)?);
        let c: Vec<String> = cartelle.iter().map(|c| c.to_string_lossy().trim_start_matches(r"\\?\").to_uppercase()).collect();
        segna_archivio(&mut v, |x| x.montaggi.iter().any(|m| c.iter().any(|c| c.starts_with(m.trim_end_matches('\\')))));
        Ok(v)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = cartelle;
        Ok(vec![])
    }
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn segna_archivio(v: &mut [Disco], contiene: impl Fn(&Disco) -> bool) {
    for d in v {
        d.archivio = contiene(d);
        d.partizioni.iter_mut().for_each(|p| p.archivio = contiene(p));
    }
}

fn stesso_disco() -> String {
    tr("Il backup si trova su questo stesso disco: scegline un altro", "The backup is on this same disk: choose another one")
}

pub fn nella_iso() -> bool {
    std::env::var_os("UNIVERSAL_BACKUP_ISO").is_some()
}

/// Dischi e partizioni (con il disco a cui appartengono) che un backup deve copiare adesso.
fn scegli_dischi(l: &Lavoro, tutti: Vec<Disco>, iso: bool, avvisi: &mut Vec<String>) -> Esito<Vec<(Disco, Option<Disco>)>> {
    let mancano = |presenti: &dyn Fn(&str) -> bool, avvisi: &mut Vec<String>| {
        for d in l.dischi.iter().filter(|d| !presenti(&d.id)) {
            avvisi.push(tr(&format!("Non copiato: {} (non è collegato)", d.nome), &format!("Not copied: {} (not connected)", d.nome)));
        }
    };
    let scelti: Vec<(Disco, Option<Disco>)> = if l.computer {
        // Nella ISO il disco «di sistema» è la chiavetta da cui si è partiti.
        if !iso && tutti.iter().any(|d| d.archivio && d.sistema) {
            return Err(tr("La destinazione è sul disco del sistema, che va copiato: scegli un disco esterno o una cartella di rete", "The destination is on the system disk, which must be copied: choose an external drive or a network folder"));
        }
        mancano(&|id| tutti.iter().any(|d| d.id == id), avvisi);
        let noto = |d: &Disco| l.dischi.is_empty() || !l.escludi_nuovi || l.dischi.iter().any(|x| x.id == d.id);
        tutti.into_iter().filter(|d| !d.archivio && !(iso && d.sistema) && noto(d)).map(|d| (d, None)).collect()
    } else {
        let ogni: Vec<(Disco, Option<Disco>)> = tutti.into_iter().flat_map(|d| d.partizioni.clone().into_iter().map(|p| (p, Some(d.clone()))).chain([(d.clone(), None)]).collect::<Vec<_>>()).collect();
        mancano(&|id| ogni.iter().any(|(d, _)| d.id == id), avvisi);
        // I backup della prima beta indicavano solo il percorso.
        let scelto = |d: &Disco| if l.dischi.is_empty() { l.sorgenti.contains(&d.percorso) } else { l.dischi.iter().any(|x| x.id == d.id) };
        ogni.into_iter().filter(|(d, _)| scelto(d)).collect()
    };
    if let Some((d, _)) = scelti.iter().find(|(d, _)| d.archivio) {
        return Err(format!("{}: {}", d.nome, stesso_disco()));
    }
    if scelti.is_empty() {
        return Err(avvisi.first().cloned().unwrap_or_else(|| tr("Nessun disco da copiare", "No disk to copy")));
    }
    Ok(scelti)
}

/// Controlla la scelta quando si salva e restituisce i dischi da ricordare.
pub fn dischi_da_ricordare(l: &Lavoro, cartella: &Path) -> Esito<Vec<DiscoScelto>> {
    let scelti = scegli_dischi(l, dischi(&[cartella])?, nella_iso(), &mut vec![])?;
    if !l.dischi.is_empty() {
        return Ok(l.dischi.clone());
    }
    Ok(scelti.into_iter().map(|(d, _)| DiscoScelto { id: d.id, nome: d.nome }).collect())
}

/// Prepara la lettura: nella ISO smonta i dischi, su Windows crea le copie shadow dei loro volumi.
pub fn prepara_dischi(l: &Lavoro, cartella: &Path, avvisi: &mut Vec<String>) -> Esito<(Vec<Immagine>, Shadow)> {
    if cfg!(windows) && !amministratore() {
        return Err(tr("Per copiare i dischi interi apri il programma con «Esegui come amministratore»", "To copy whole disks open the program with “Run as administrator”"));
    }
    let scelti = scegli_dischi(l, dischi(&[cartella])?, nella_iso(), avvisi)?;
    if nella_iso() {
        scelti.iter().try_for_each(|(d, _)| d.smonta())?;
    }
    immagini(&scelti, avvisi)
}

/// Come leggere i dischi scelti: su Windows crea le copie shadow dei loro volumi.
fn immagini(scelti: &[(Disco, Option<Disco>)], avvisi: &mut Vec<String>) -> Esito<(Vec<Immagine>, Shadow)> {
    #[cfg(target_os = "linux")]
    // SAFETY: nessun argomento. Scrive su disco i dati ancora in memoria.
    unsafe {
        libc::sync()
    };
    fn volumi(d: &Disco) -> Vec<&Disco> {
        if d.partizioni.is_empty() { vec![d] } else { d.partizioni.iter().collect() }.into_iter().filter(|p| !p.nodi.is_empty() && !p.montaggi.is_empty()).collect()
    }
    let lettere: Vec<String> = if cfg!(windows) { scelti.iter().flat_map(|(d, _)| volumi(d)).flat_map(|p| p.montaggi.clone()).collect() } else { vec![] };
    let shadow = Shadow::crea(&lettere, avvisi);
    let immagini = scelti.iter().map(|(d, disco)| Immagine {
        percorso: d.percorso.clone(), nome: d.nome.clone(), parte: disco.is_some(), byte: d.byte,
        // Su Windows una partizione si legge dal suo disco; su Linux ha un dispositivo proprio.
        da: disco.as_ref().filter(|_| cfg!(windows)).map_or(&d.percorso, |x| &x.percorso).into(),
        inizio: if cfg!(windows) { d.inizio } else { 0 },
        tratti: volumi(d).into_iter().filter_map(|p| Some(Tratto { inizio: p.inizio - d.inizio, byte: p.byte, da: shadow.volume(p.montaggi.first()?)? })).collect(),
    }).collect();
    Ok((immagini, shadow))
}

impl Disco {
    fn smonta(&self) -> Esito<()> {
        self.montaggi.iter().try_for_each(|m| esegui(comando("umount").arg(m)).map(|_| ()))
    }

    /// Controlla che si possa sovrascrivere. `self` viene da `dischi(&[archivio])`.
    pub fn libero(&self) -> Esito<()> {
        if self.archivio {
            return Err(stesso_disco());
        }
        if self.sistema {
            return Err(tr("Questo disco è in uso: avvia il computer dalla ISO di Universal Backup oppure smonta le sue partizioni", "This disk is in use: start the computer from the Universal Backup ISO or unmount its partitions"));
        }
        Ok(())
    }

    /// Lo apre per riscriverlo da capo, togliendo prima ciò che è montato.
    #[cfg(unix)]
    pub fn apri_in_scrittura(&self) -> Esito<(File, u64)> {
        use std::os::unix::fs::OpenOptionsExt;
        self.libero()?;
        self.smonta()?;
        // O_EXCL (0o200 su Linux): rifiuta un disco montato e impedisce di montarlo durante la scrittura.
        let f = OpenOptions::new().read(true).write(true).custom_flags(if cfg!(target_os = "linux") { 0o200 } else { 0 }).open(&self.percorso).map_err(|e| format!("{}: {e}", self.nome))?;
        Ok((f, self.byte))
    }

    #[cfg(windows)]
    pub fn apri_in_scrittura(&self) -> Esito<(File, u64)> {
        use std::os::windows::io::AsRawHandle;
        self.libero()?;
        if !amministratore() {
            return Err(tr("Apri il programma con «Esegui come amministratore»", "Open the program with “Run as administrator”"));
        }
        let apri = |p: &str| OpenOptions::new().read(true).write(true).open(p).map_err(|e| format!("{}: {e}", self.nome));
        if let Some(n) = self.percorso.strip_prefix(r"\\.\PhysicalDrive") {
            // Windows rifiuta le scritture sui volumi montati: si tolgono prima le partizioni.
            powershell(&format!("$ErrorActionPreference='Stop'; Set-Disk -Number {n} -IsReadOnly $false; if ((Get-Disk -Number {n}).PartitionStyle -ne 'RAW') {{ Clear-Disk -Number {n} -RemoveData -RemoveOEM -Confirm:$false }}"))?;
            return Ok((apri(&self.percorso)?, self.byte));
        }
        let lettera = self.montaggi.first().ok_or_else(|| tr("Assegna prima una lettera a questa partizione, oppure usa la ISO di Universal Backup", "First assign a drive letter to this partition, or use the Universal Backup ISO"))?;
        let f = apri(&format!(r"\\.\{}", lettera.trim_end_matches('\\')))?;
        // FSCTL_LOCK_VOLUME, FSCTL_DISMOUNT_VOLUME, FSCTL_ALLOW_EXTENDED_DASD_IO. Il blocco finisce alla chiusura.
        for codice in [0x0009_0018, 0x0009_0020, 0x0009_0083] {
            let mut n = 0u32;
            // SAFETY: l'handle è valido per tutta la chiamata; questi codici non usano buffer.
            let ok = unsafe { windows_sys::Win32::System::IO::DeviceIoControl(f.as_raw_handle(), codice, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut n, std::ptr::null_mut()) };
            if ok == 0 && codice != 0x0009_0083 {
                return Err(tr("La partizione è in uso: chiudi i programmi e le finestre che la usano", "The partition is in use: close the programs and windows using it"));
            }
        }
        Ok((f, self.byte))
    }

    /// Fa rileggere al sistema le nuove partizioni.
    pub fn scritto(&self) {
        #[cfg(target_os = "linux")]
        let _ = esegui(comando("blockdev").args(["--rereadpt", &self.percorso]));
        #[cfg(windows)]
        if let Some(n) = self.percorso.strip_prefix(r"\\.\PhysicalDrive") {
            let _ = powershell(&format!("Update-Disk -Number {n}"));
        }
    }
}

/// Un disco come l'ha visto l'utente nell'elenco.
#[derive(serde::Deserialize)]
pub struct Visto {
    percorso: String,
    nome: String,
    byte: u64,
}

/// Originale e copia di una clonazione, ricontrollati un momento prima di cominciare.
pub fn dischi_da_clonare(da: &Visto, a: &Visto) -> Esito<(Disco, Disco)> {
    if cfg!(windows) && !amministratore() {
        return Err(tr("Per copiare i dischi interi apri il programma con «Esegui come amministratore»", "To copy whole disks open the program with “Run as administrator”"));
    }
    scegli_clone(dischi(&[])?, da, a, cfg!(windows))
}

fn scegli_clone(tutti: Vec<Disco>, da: &Visto, a: &Visto, in_uso: bool) -> Esito<(Disco, Disco)> {
    // Un percorso come /dev/sdb può passare a un altro disco: qui si cancella, quindi deve essere proprio quello scelto.
    let trova = |v: &Visto| tutti.iter().find(|d| d.percorso == v.percorso && d.nome == v.nome && d.byte == v.byte).cloned()
        .ok_or_else(|| tr(&format!("{}: i dischi collegati sono cambiati, scegli di nuovo", v.nome), &format!("{}: the connected disks have changed, choose again", v.nome)));
    let (da, a) = (trova(da)?, trova(a)?);
    if da.percorso == a.percorso {
        return Err(tr("Scegli due dischi diversi", "Choose two different disks"));
    }
    a.libero()?;
    if da.sistema && !in_uso {
        return Err(tr("Il disco da cui è partito il computer si clona avviandolo dalla ISO di Universal Backup: mentre è in uso cambia e la copia non sarebbe affidabile", "To clone the disk this computer started from, start it from the Universal Backup ISO: while in use it changes and the copy would not be reliable"));
    }
    if da.settore != a.settore {
        return Err(tr(&format!("I due dischi usano settori diversi ({} e {} byte): la copia non sarebbe leggibile", da.settore, a.settore), &format!("The two disks use different sectors ({} and {} bytes): the copy would not be readable", da.settore, a.settore)));
    }
    Ok((da, a))
}

/// Clona un disco su un altro, cancellandone il contenuto.
pub fn clona(da: Disco, a: &Disco, usb: bool, verifica: bool, oss: &dyn Osservatore) -> Esito<ripristino::Conteggio> {
    if !cfg!(windows) {
        da.smonta()?;
    }
    #[cfg(target_os = "linux")]
    // SAFETY: nessun argomento. Scrive su disco i dati ancora in memoria.
    unsafe {
        libc::sync()
    };
    let mut avvisi = vec![];
    let (immagini, shadow) = immagini(&[(da, None)], &mut avvisi)?;
    if let Some(e) = avvisi.pop() {
        // Senza copia shadow Windows cambierebbe durante la copia: la copia potrebbe non partire.
        return Err(e);
    }
    let (f, spazio) = a.apri_in_scrittura()?;
    let r = motore::clone::clona(&immagini[0], f, spazio, &motore::clone::Opzioni { usb, verifica, svuota }, oss);
    drop(shadow);
    a.scritto();
    r
}

#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
fn svuota(f: &File) {
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        // SAFETY: il descrittore è valido; BLKFLSBUF non usa argomenti.
        unsafe { libc::ioctl(f.as_raw_fd(), 0x1261, 0) };
    }
}

/// Riapre il programma con i permessi di amministratore (Windows mostra la sua richiesta).
pub fn riapri_amministratore() -> Esito<()> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        powershell(&format!("$ErrorActionPreference='Stop'; Start-Process -FilePath '{}' -Verb RunAs", exe.display().to_string().replace('\'', "''")))
            .map(|_| ()).map_err(|_| tr("Windows non ha concesso i permessi di amministratore", "Windows did not grant administrator rights"))
    }
    #[cfg(not(windows))]
    Err(tr("Disponibile solo su Windows", "Available on Windows only"))
}

/// Immagine completa di Windows con lo strumento del sistema: si ripristina dall'ambiente di ripristino.
pub fn immagine_windows(destinazione: &str) -> Esito<()> {
    if !cfg!(windows) {
        return Err(tr("Disponibile solo su Windows", "Available on Windows only"));
    }
    if !amministratore() {
        return Err(tr("Apri il programma con «Esegui come amministratore»", "Open the program with “Run as administrator”"));
    }
    // wbadmin vuole un volume ("E:") o una cartella di rete ("\\NAS\backup").
    let dove = if destinazione.starts_with(r"\\") { destinazione.trim_end_matches('\\').to_string() } else { destinazione.chars().take(2).collect() };
    esegui(comando("wbadmin").args(["start", "backup", &format!("-backupTarget:{dove}"), "-allCritical", "-quiet"])).map(|_| ())
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn descrizioni_del_pianificatore() {
        let e = Path::new("/opt/A & B/universal \"x\" 100%");
        assert!(attivita_windows(e, true).contains("<Command>/opt/A &amp; B/universal &quot;x&quot; 100%</Command>"));
        let a = agente_macos("a.b", e, "--ciclo", true);
        assert!(a.contains("<string>/opt/A &amp; B/universal &quot;x&quot; 100%</string><string>--ciclo</string>") && a.contains("<key>KeepAlive</key><true/>"));
        assert!(unita_systemd(e, None).contains("ExecStart=\"/opt/A & B/universal \\\"x\\\" 100%%\" --ciclo\nRestart"));
        assert!(unita_systemd(e, Some(Path::new("/root/a b"))).contains("Environment=\"UNIVERSAL_BACKUP_DATI=/root/a b\"\n"));
    }
    const LSBLK: &str = r#"{"blockdevices":[
        {"path":"/dev/sda","model":"SSD","serial":"S1","size":500,"type":"disk","tran":"sata","rm":false,"mountpoints":[null],"children":[
            {"path":"/dev/sda1","type":"part","size":100,"partuuid":"u1","label":null,"partlabel":"EFI","mountpoints":[null]},
            {"path":"/dev/sda2","type":"part","size":300,"partuuid":"u2","mountpoints":[null],"children":[{"path":"/dev/mapper/cr","type":"crypt","size":300,"mountpoints":["/"]}]}]},
        {"path":"/dev/sdb","model":null,"serial":null,"size":9,"type":"disk","mountpoints":[null]},
        {"path":"/dev/sdc","model":"WD ","serial":"W9","size":800,"type":"disk","tran":"usb","mountpoints":[null],"children":[{"path":"/dev/sdc1","type":"part","size":700,"partuuid":"u3","label":"BACKUP","mountpoints":["/media/BACKUP"]}]},
        {"path":"/dev/loop0","size":9,"type":"loop","mountpoints":["/x"]}]}"#;
    fn lavoro(computer: bool, escludi_nuovi: bool, dischi: &[&str]) -> Lavoro {
        serde_json::from_value(serde_json::json!({
            "id": "l", "nome": "x", "origine": "disco", "sorgenti": ["/dev/sdb"], "destinazione": "/media/BACKUP", "tipo": "full", "full_ogni": 1, "conserva": 0, "cifrato": false,
            "compressione": 0, "verifica": false, "notifica": "mai", "computer": computer, "escludi_nuovi": escludi_nuovi, "dischi": dischi.iter().map(|d| serde_json::json!({"id": d, "nome": d})).collect::<Vec<_>>(),
            "pianificazione": {"attiva": false, "frequenza": "giornaliera", "ora": "21:00", "giorni": [], "giorno_mese": 1, "ogni_ore": 1}
        })).unwrap()
    }
    #[test]
    fn dischi_linux() {
        let d = leggi_lsblk(LSBLK);
        assert_eq!(d.iter().map(|x| (x.id.as_str(), x.nome.as_str(), x.sistema, x.esterno)).collect::<Vec<_>>(), [("S1:500", "sda · SSD", true, false), ("/dev/sdb", "sdb", false, false), ("W9:800", "sdc · WD", false, true)]);
        assert_eq!(d[0].partizioni.iter().map(|x| (x.id.as_str(), x.nome.as_str(), x.sistema)).collect::<Vec<_>>(), [("u1", "sda1 · EFI", false), ("u2", "sda2", true)]);
        assert!(d[0].libero().is_err() && d[1].libero().is_ok() && d[2].libero().is_ok());
    }
    #[test]
    fn scelta_per_clonare() {
        let v = |percorso: &str, nome: &str, byte| Visto { percorso: percorso.into(), nome: nome.into(), byte };
        let (sda, sdb, sdc) = (|| v("/dev/sda", "sda · SSD", 500), || v("/dev/sdb", "sdb", 9), || v("/dev/sdc", "sdc · WD", 800));
        let prova = |da: Visto, a: Visto, in_uso| scegli_clone(leggi_lsblk(LSBLK), &da, &a, in_uso).is_ok();
        assert!(prova(sdc(), sdb(), false) && prova(sdb(), sdc(), false));
        assert!(!prova(sdc(), sda(), true), "mai sopra il disco in uso");
        assert!(!prova(sda(), sdc(), false) && prova(sda(), sdc(), true));
        assert!(!prova(sdc(), sdc(), false));
        assert!(!prova(sdc(), v("/dev/sdb", "sdb · altro", 9), false) && !prova(sdc(), v("/dev/sdb", "sdb", 10), false), "disco cambiato dopo la scelta");
    }
    #[test]
    fn scelta_dei_dischi() {
        let prova = |l: &Lavoro, archivio: &str, iso: bool| {
            let mut d = leggi_lsblk(LSBLK);
            segna_archivio(&mut d, |x| x.nodi.iter().any(|n| n == archivio));
            let mut avvisi = vec![];
            scegli_dischi(l, d, iso, &mut avvisi).map(|v| (v.into_iter().map(|(d, _)| d.percorso).collect::<Vec<_>>().join(" "), avvisi.len()))
        };
        let c = |s: &str, n| Ok((s.to_string(), n));
        // Intero computer: tutto tranne il disco dei backup; quelli collegati dopo solo se richiesto.
        assert_eq!(prova(&lavoro(true, true, &[]), "/dev/sdc1", false), c("/dev/sda /dev/sdb", 0));
        assert_eq!(prova(&lavoro(true, true, &["S1:500"]), "/dev/sdc1", false), c("/dev/sda", 0));
        assert_eq!(prova(&lavoro(true, false, &["S1:500"]), "/dev/sdc1", false), c("/dev/sda /dev/sdb", 0));
        assert_eq!(prova(&lavoro(true, true, &["S1:500", "perso"]), "", false), c("/dev/sda", 1));
        assert!(prova(&lavoro(true, true, &[]), "/dev/mapper/cr", false).is_err(), "backup sul disco di sistema");
        assert_eq!(prova(&lavoro(true, true, &[]), "/dev/sdc1", true), c("/dev/sdb", 0), "nella ISO si salta la chiavetta di avvio");
        // Dischi e partizioni.
        assert_eq!(prova(&lavoro(false, true, &["u1", "W9:800"]), "", false), c("/dev/sda1 /dev/sdc", 0));
        assert!(prova(&lavoro(false, true, &["W9:800"]), "/dev/sdc1", false).is_err(), "mai il disco che contiene il backup");
        assert!(prova(&lavoro(false, true, &["perso"]), "", false).is_err());
        assert_eq!(prova(&lavoro(false, true, &[]), "", false), c("/dev/sdb", 0), "backup della prima beta");
    }
    #[test]
    fn dischi_windows() {
        let d = leggi_dischi_windows(r#"[{"numero":0,"nome":"Samsung SSD","serie":" S4X ","tabella":"{g}0","byte":1000,"sistema":true,"bus":"NVMe","parti":[
            {"numero":1,"lettera":"","etichetta":"","fs":"","inizio":10,"byte":100,"tipo":"System","guid":"{a}","sistema":true},
            {"numero":3,"lettera":"C","etichetta":"","fs":"NTFS","inizio":110,"byte":800,"tipo":"Basic","guid":"{b}","sistema":true}]},
            {"numero":1,"nome":"WD","serie":"","tabella":"","byte":50,"sistema":false,"bus":"USB","parti":[{"numero":1,"lettera":"E","etichetta":"BACKUP","fs":"exFAT","inizio":1,"byte":40,"tipo":"IFS","guid":"","sistema":false}]}]"#);
        assert_eq!((d[0].id.as_str(), d[0].percorso.as_str(), d[0].sistema), ("S4X:1000", r"\\.\PhysicalDrive0", true));
        assert_eq!(d[0].partizioni.iter().map(|p| p.nome.as_str()).collect::<Vec<_>>(), ["EFI", "C:"]);
        assert_eq!(d[0].partizioni[1].montaggi, ["C:\\"]);
        assert_eq!((d[1].esterno, d[1].partizioni[0].nome.as_str(), d[1].partizioni[0].id.as_str()), (true, "E: · BACKUP", r"\\.\PhysicalDrive1/1"));
    }
    #[test]
    fn percorsi_nella_copia_shadow() {
        let s = Shadow { copie: vec![("C:\\".into(), r"\\?\GLOBALROOT\Device\HarddiskVolumeShadowCopy3\".into(), String::new())] };
        assert_eq!(s.mappa(Path::new("c:\\Dati\\a")), PathBuf::from(r"\\?\GLOBALROOT\Device\HarddiskVolumeShadowCopy3\Dati\a"));
        assert_eq!(s.mappa(Path::new("D:\\x")), PathBuf::from("D:\\x"));
        assert_eq!(s.volume("C:\\"), Some(PathBuf::from(r"\\?\GLOBALROOT\Device\HarddiskVolumeShadowCopy3")));
        std::mem::forget(s);
    }
}
