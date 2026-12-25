//! Email e avvisi sul computer dopo ogni backup.
use crate::{dati::{self, Smtp, VERSIONE}, servizio};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::{authentication::Credentials, client::{Tls, TlsParameters}};
use lettre::{Message, SmtpTransport, Transport};
use motore::{Esito, lingua::tr, modelli::*};
use std::time::Duration;

const MAX_RIGHE: usize = 40;

fn spedisci(s: &Smtp, oggetto: &str, righe: &[String]) -> Esito<()> {
    let indirizzo = |x: &str| x.trim().parse::<Mailbox>().map_err(|_| tr(&format!("Indirizzo email non valido: {x}"), &format!("Invalid email address: {x}")));
    let mut m = Message::builder().from(Mailbox::new(Some("Universal Backup".into()), indirizzo(&s.mittente)?.email)).subject(oggetto);
    for d in s.destinatari.split([',', ';']).filter(|d| !d.trim().is_empty()) {
        m = m.to(indirizzo(d)?);
    }
    let piede = format!("Universal Backup {VERSIONE} BETA · by wolmuti · wolmuti.com");
    let html = |x: &str| x.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let corpo = format!(
        "<div style=\"font-family:sans-serif;color:#13233a;max-width:640px\"><h2 style=\"background:#cfe8ff;color:#0b1f3a;padding:16px 20px;border-radius:14px;font-size:18px\">{}</h2>{}<p style=\"color:#5c6b80;font-size:12px\">{piede}</p></div>",
        html(oggetto),
        righe.iter().map(|r| format!("<p style=\"margin:4px 0\">{}</p>", if r.is_empty() { "&nbsp;".into() } else { html(r) })).collect::<String>()
    );
    let msg = m.multipart(MultiPart::alternative_plain_html(format!("{}\n\n-- \n{piede}", righe.join("\n")), corpo)).map_err(|e| e.to_string())?;

    let server = s.server.trim();
    let tls = || TlsParameters::new(server.into()).map_err(|e| e.to_string());
    let mut t = SmtpTransport::builder_dangerous(server).port(s.porta).timeout(Some(Duration::from_secs(30))).tls(match s.sicurezza.as_str() {
        "tls" => Tls::Wrapper(tls()?),
        "nessuna" => Tls::None,
        // Obbligatorio: se il server non lo offre ci si ferma, invece di mandare la password in chiaro.
        _ => Tls::Required(tls()?),
    });
    if !s.utente.trim().is_empty() {
        let pw = if s.password.is_empty() { dati::segreto("smtp").and_then(|b| String::from_utf8(b).ok()).unwrap_or_default() } else { s.password.clone() };
        t = t.credentials(Credentials::new(s.utente.trim().into(), pw));
    }
    t.build().send(&msg).map(|_| ()).map_err(|e| {
        let mut x = e.to_string();
        let mut c = std::error::Error::source(&e);
        while let Some(y) = c {
            if !x.contains(&y.to_string()) {
                x = format!("{x}: {y}");
            }
            c = y.source();
        }
        tr(&format!("Il server di posta non ha accettato l'invio: {x}"), &format!("The mail server did not accept the message: {x}"))
    })
}

pub fn prova(s: &Smtp) -> Esito<()> {
    spedisci(s, &tr("Prova di Universal Backup", "Universal Backup test"), &[
        tr("Le notifiche email funzionano.", "Email notifications work."),
        tr(&format!("Inviata dal computer {}.", crate::sistema::computer()), &format!("Sent from computer {}.", crate::sistema::computer())),
    ])
}

fn dim(b: u64) -> String {
    let (mut x, mut i) = (b as f64, 0);
    while x >= 1000.0 && i < 4 {
        x /= 1000.0;
        i += 1;
    }
    let n = format!("{x:.*}", if i > 1 { 1 } else { 0 });
    format!("{} {}", if motore::lingua::corrente() == "it" { n.replace('.', ",") } else { n }, ["B", "KB", "MB", "GB", "TB"][i])
}

fn testo(e: &Esecuzione, prossimo: Option<String>) -> (String, Vec<String>) {
    let esito = match e.esito {
        Risultato::Ok => tr("riuscito", "successful"),
        Risultato::Avvisi => tr("riuscito con avvisi", "completed with warnings"),
        Risultato::Errore => tr("NON RIUSCITO", "FAILED"),
        Risultato::Annullato => tr("annullato", "cancelled"),
    };
    let tipo = match e.tipo.as_str() {
        "full" => tr("completo", "full"),
        "incrementale" => tr("incrementale", "incremental"),
        "differenziale" => tr("differenziale", "differential"),
        _ => String::new(),
    };
    let pc = crate::sistema::computer();
    let mut r = vec![
        format!("Computer: {pc}"),
        format!("Backup: {} {}", e.nome, if tipo.is_empty() { String::new() } else { format!("({tipo})") }),
        format!("{}: {esito}", tr("Esito", "Result")),
        format!("{}: {}", tr("Inizio", "Start"), e.inizio.format("%d/%m/%Y %H:%M")),
        format!("{}: {}", tr("Fine", "End"), e.fine.format("%d/%m/%Y %H:%M")),
    ];
    if matches!(e.esito, Risultato::Ok | Risultato::Avvisi) && e.file > 0 {
        r.push(tr(&format!("File: {} in totale ({}), {} copiati, {} scritti", e.file, dim(e.byte), e.file_copiati, dim(e.byte_scritti)),
                  &format!("Files: {} in total ({}), {} copied, {} written", e.file, dim(e.byte), e.file_copiati, dim(e.byte_scritti))));
    }
    if let Some(p) = prossimo {
        r.push(format!("{}: {p}", tr("Prossimo backup", "Next backup")));
    }
    if !e.messaggi.is_empty() {
        r.push(String::new());
        r.extend(e.messaggi.iter().take(MAX_RIGHE).cloned());
        if e.messaggi.len() > MAX_RIGHE {
            r.push(tr(&format!("… e altri {} avvisi: vedi la Cronologia.", e.messaggi.len() - MAX_RIGHE), &format!("… and {} more warnings: see History.", e.messaggi.len() - MAX_RIGHE)));
        }
    }
    (format!("[{pc}] Backup {} {esito}", e.nome), r)
}

/// Avviso a comparsa sul computer.
pub fn mostra(titolo: &str, corpo: &str) {
    // Senza, macOS attribuisce l'avviso al Finder.
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application("com.wolmuti.universalbackup");
    let _ = notify_rust::Notification::new().appname("Universal Backup").summary(titolo).body(corpo).show();
}

/// Il programma aperto mostra l'esito dei backup finiti dopo `da`, chiunque li abbia eseguiti. Restituisce il nuovo limite.
pub fn mostra_nuovi(da: chrono::DateTime<chrono::Local>) -> chrono::DateTime<chrono::Local> {
    let Ok(c) = dati::config() else { return da };
    let mut fino = da;
    let storia = dati::cronologia();
    for (i, e) in storia.iter().enumerate().filter(|(_, e)| e.fine > da) {
        fino = fino.max(e.fine);
        // Lo stesso errore, ritentato, si mostra una volta al giorno.
        let prima = storia[i + 1..].iter().find(|x| x.lavoro == e.lavoro && x.operazione == e.operazione);
        if e.esito == Risultato::Errore && prima.is_some_and(|p| p.esito == Risultato::Errore && p.inizio.date_naive() == e.inizio.date_naive()) {
            continue;
        }
        let voluto = c.lavori.iter().find(|l| l.id == e.lavoro).is_some_and(|l| va_segnalato(l, e));
        if voluto && e.operazione == "backup" && c.smtp.notifica_desktop {
            mostra(&testo(e, None).0, e.messaggi.first().map(String::as_str).unwrap_or(""));
        }
    }
    fino
}

fn va_segnalato(l: &Lavoro, e: &Esecuzione) -> bool {
    let problema = matches!(e.esito, Risultato::Errore | Risultato::Avvisi);
    l.notifica != Notifica::Mai && e.esito != Risultato::Annullato && (l.notifica == Notifica::Sempre || problema)
}

/// Avvisa secondo le preferenze del lavoro. Un'email non partita si annota nella cronologia, non cambia l'esito.
pub fn dopo_backup(l: &Lavoro, e: &mut Esecuzione) {
    if !va_segnalato(l, e) {
        return;
    }
    let Ok(c) = dati::config() else { return };
    let prossimo = motore::piano::prossimo(&l.pianificazione, l.creato, chrono::Local::now()).map(|p| p.format("%d/%m/%Y %H:%M").to_string());
    let (oggetto, righe) = testo(e, prossimo);
    // Se il programma è aperto se ne occupa lui (`mostra_nuovi`); il servizio di Windows non può mostrare nulla a schermo.
    if c.smtp.notifica_desktop && !servizio::vivo(servizio::FINESTRA) && std::env::var_os("UNIVERSAL_BACKUP_SERVIZIO").is_none() {
        mostra(&oggetto, e.messaggi.first().map(String::as_str).unwrap_or(""));
    }
    if c.smtp.attivo && let Err(x) = spedisci(&c.smtp, &oggetto, &righe) {
        crate::servizi::log("ERRORE", &x);
        e.messaggi.push(x);
    }
}
