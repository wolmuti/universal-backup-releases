//! Kit di emergenza: programma, scheda del computer e istruzioni, in una cartella da tenere altrove.
use crate::{dati, operazioni, sistema::{comando, computer, esegui}};
use motore::{Esito, archivio::nome_cartella, lingua::tr};
use std::fs;
use std::path::{Path, PathBuf};

/// Comandi che descrivono il computer. Quelli che mancano si saltano.
fn scheda() -> String {
    let voci: &[(&str, &[&str])] = if cfg!(windows) {
        &[
            ("systeminfo", &[]),
            ("ipconfig", &["/all"]),
            ("powershell", &["-NoProfile", "-Command", "Get-Disk | Format-Table -Auto; Get-Partition | Format-Table -Auto; Get-Volume | Format-Table -Auto | Out-String -Width 200"]),
            ("powershell", &["-NoProfile", "-Command", "Get-ItemProperty HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*,HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*,HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* -ErrorAction SilentlyContinue | Where-Object DisplayName | Sort-Object DisplayName | Format-Table DisplayName,DisplayVersion,Publisher -Auto | Out-String -Width 200"]),
        ]
    } else if cfg!(target_os = "macos") {
        &[("sw_vers", &[]), ("system_profiler", &["SPHardwareDataType", "SPStorageDataType"]), ("diskutil", &["list"]), ("ifconfig", &[]), ("ls", &["/Applications"])]
    } else {
        &[("uname", &["-a"]), ("cat", &["/etc/os-release"]), ("lsblk", &["-o", "NAME,SIZE,TYPE,FSTYPE,LABEL,UUID,MOUNTPOINTS"]), ("cat", &["/etc/fstab"]), ("ip", &["address"]), ("dpkg-query", &["-W", "-f", "${Package} ${Version}\n"]), ("rpm", &["-qa"]), ("flatpak", &["list"])]
    };
    let mut s = format!("{}: {}\n{}: {}\n", "Computer", computer(), tr("Data", "Date"), chrono::Local::now().format("%d/%m/%Y %H:%M"));
    for (p, a) in voci {
        if let Ok(o) = esegui(comando(p).args(*a)) {
            s += &format!("\n===== {p} {} =====\n{o}\n", if *p == "powershell" { "" } else { a.first().copied().unwrap_or("") });
        }
    }
    s
}

fn copia_programma(dir: &Path) -> Esito<String> {
    let e = dati::eseguibile();
    if let Some(app) = e.ancestors().find(|a| cfg!(target_os = "macos") && a.extension().is_some_and(|x| x == "app")) {
        esegui(comando("ditto").arg(app).arg(dir.join("Universal Backup.app")))?;
        return Ok("Universal Backup.app".into());
    }
    let nome = if cfg!(windows) { "Universal Backup portable.exe" } else if std::env::var_os("APPIMAGE").is_some() { "Universal Backup portable.AppImage" } else { "universal-backup-portable" };
    fs::copy(&e, dir.join(nome)).map_err(|x| x.to_string())?;
    // Libreria che serve alla finestra su Windows, quando sta accanto al programma.
    if let Some(dll) = e.parent().map(|c| c.join("WebView2Loader.dll")).filter(|d| d.is_file()) {
        fs::copy(dll, dir.join("WebView2Loader.dll")).map_err(|x| x.to_string())?;
    }
    Ok(nome.into())
}

pub fn crea(id: &str, destinazione: &str) -> Esito<PathBuf> {
    let c = dati::config()?;
    let l = c.lavori.iter().find(|l| l.id == id).ok_or_else(|| tr("Backup non trovato", "Backup not found"))?;
    let dir = Path::new(destinazione).join(format!("Universal Backup kit - {}", nome_cartella(&computer())));
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let programma = copia_programma(&dir)?;
    let scrivi = |n: &str, t: String| fs::write(dir.join(n), if cfg!(windows) { format!("\u{feff}{}", t.replace('\n', "\r\n")) } else { t }).map_err(|e| e.to_string());
    scrivi("scheda-computer.txt", scheda())?;
    fs::write(dir.join("backup-configurati.json"), serde_json::to_vec_pretty(&c.lavori).unwrap()).map_err(|e| e.to_string())?;
    let arch = operazioni::cartella_archivio(l);
    let sorgenti = l.sorgenti.join("\n   ");
    let pw_it = if l.cifrato { "Il backup è PROTETTO DA PASSWORD. Per sicurezza la password NON è in questo kit: tienila in un altro posto." } else { "Il backup non è protetto da password." };
    let pw_en = if l.cifrato { "The backup is PASSWORD PROTECTED. For safety the password is NOT in this kit: keep it somewhere else." } else { "The backup is not password protected." };
    scrivi("LEGGIMI-README.txt", format!(
"UNIVERSAL BACKUP (BETA) by wolmuti - KIT DI EMERGENZA / EMERGENCY KIT
Computer: {pc}    {data}

ITALIANO

Backup: {nome}
Si trova in: {arch}
Contiene:
   {sorgenti}
{pw_it}

COME RIPARTIRE
1. Se il computer non parte, reinstalla il sistema operativo, oppure ripristina la sua immagine se ne hai fatta una.
   Windows: avvia dal supporto di installazione, Ripristina il computer, Risoluzione dei problemi, Ripristino immagine del sistema.
   Mac: tieni premuto il tasto di accensione (Mac Intel: Comando-R) e scegli Reinstalla macOS.
   Backup dell'intero computer, di dischi o partizioni: avvia dalla ISO di Universal Backup, apri il backup in Ripristino, spunta il disco e scegli quello nuovo.
   Linux: avvia da chiavetta e reinstalla. In scheda-computer.txt trovi dischi, partizioni e programmi.
2. Collega il disco dei backup, o la cartella di rete.
3. Apri «{programma}» da questa cartella.
4. Vai in Ripristino, premi «Apri da disco» e scegli la cartella del backup.
5. Scegli la data, i file (o tutto il backup) e premi Ripristina.

Programma aggiornato per ogni sistema: https://wolmuti.com    Assistenza: support@wolmuti.com

ENGLISH

Backup: {nome}
Location: {arch}
Contains:
   {sorgenti}
{pw_en}

HOW TO START AGAIN
1. If the computer does not start, reinstall the operating system, or restore its image if you made one.
   Windows: boot from the installation media, Repair your computer, Troubleshoot, System Image Recovery.
   Mac: hold the power button (Intel Macs: Command-R) and choose Reinstall macOS.
   Backup of the entire computer, of disks or partitions: start from the Universal Backup ISO, open the backup in Restore, tick the disk and choose the new one.
   Linux: boot from a USB stick and reinstall. scheda-computer.txt lists disks, partitions and programs.
2. Connect the backup drive, or the network folder.
3. Open \"{programma}\" from this folder.
4. Go to Restore, press \"Open from disk\" and choose the backup folder.
5. Choose the date, the files (or the whole backup) and press Restore.

Latest version for every system: https://wolmuti.com    Support: support@wolmuti.com
", pc = computer(), data = chrono::Local::now().format("%d/%m/%Y"), nome = l.nome, arch = arch.display()))?;
    Ok(dir)
}
