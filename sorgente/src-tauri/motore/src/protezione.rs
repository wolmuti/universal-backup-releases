//! Backup immutabili: protezione dei file contro modifiche e cancellazioni.
//!
//! Il programma non elimina mai un backup protetto prima della scadenza. In più chiede al sistema di bloccarne i file:
//! sola lettura ovunque; `chattr +i` su Linux (come amministratore), `chflags uchg` su macOS, divieto di scrittura e
//! cancellazione nei permessi NTFS su Windows. Un amministratore può comunque togliere il blocco: contro chi ha il pieno
//! controllo del computer serve un supporto scollegato o un archivio con blocco lato server.
use std::fs;
use std::path::Path;
use std::process::Command;

fn comando(p: &str, a: &[&str], dir: &Path) {
    let mut c = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    if cfg!(windows) { c.arg(dir).args(a) } else { c.args(a).arg(dir) };
    let _ = c.output();
}

#[allow(clippy::permissions_set_readonly_false)]
fn sola_lettura(dir: &Path, si: bool) -> std::io::Result<()> {
    for f in fs::read_dir(dir)? {
        let p = f?.path();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&p, fs::Permissions::from_mode(if si { 0o400 } else { 0o600 }))?;
        }
        #[cfg(not(unix))]
        {
            let mut m = fs::metadata(&p)?.permissions();
            m.set_readonly(si);
            fs::set_permissions(&p, m)?;
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(if si { 0o500 } else { 0o700 }))?;
    }
    Ok(())
}

/// Blocca la cartella di un backup. Restituisce true se anche il sistema operativo impedisce la cancellazione.
pub fn blocca(dir: &Path) -> bool {
    // Alcuni dischi (FAT, certi NAS) non hanno permessi: resta la protezione del programma.
    let _ = sola_lettura(dir, true);
    if cfg!(windows) {
        // S-1-1-0 = Everyone, uguale in tutte le lingue. DE/DC eliminare, WD/AD scrivere, WA/WEA attributi.
        comando("icacls", &["/deny", "*S-1-1-0:(OI)(CI)(DE,DC,WD,AD,WA,WEA)", "/Q"], dir);
    } else if cfg!(target_os = "macos") {
        comando("chflags", &["-R", "uchg"], dir);
    } else {
        comando("chattr", &["-R", "+i"], dir);
    }
    // Conta l'effetto, non la risposta del comando.
    !scrivibile(dir)
}

fn scrivibile(dir: &Path) -> bool {
    let p = dir.join(".prova");
    fs::write(&p, "").is_ok_and(|_| fs::remove_file(p).is_ok())
}

/// Toglie il blocco, solo per eliminare un backup scaduto.
pub fn sblocca(dir: &Path) {
    if cfg!(windows) {
        comando("icacls", &["/remove:d", "*S-1-1-0", "/T", "/C", "/Q"], dir);
    } else if cfg!(target_os = "macos") {
        comando("chflags", &["-R", "nouchg"], dir);
    } else {
        comando("chattr", &["-R", "-i"], dir);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    let _ = sola_lettura(dir, false);
}
