//! Quando deve partire un backup pianificato.
use crate::modelli::*;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone};

fn ora(p: &Pianificazione) -> NaiveTime {
    NaiveTime::parse_from_str(&p.ora, "%H:%M").unwrap_or_default()
}

fn istante(g: NaiveDate, o: NaiveTime) -> DateTime<Local> {
    // Con l'ora legale un orario può non esistere (si passa all'ora dopo) o ripetersi (vale il primo).
    let n = g.and_time(o);
    Local.from_local_datetime(&n).earliest().or_else(|| Local.from_local_datetime(&(n + Duration::hours(1))).earliest()).unwrap_or_else(Local::now)
}

fn giorno_valido(p: &Pianificazione, g: NaiveDate) -> bool {
    match p.frequenza {
        Frequenza::Settimanale => p.giorni.contains(&g.weekday().number_from_monday()),
        Frequenza::Mensile => g.day() == p.giorno_mese.clamp(1, 28),
        _ => true,
    }
}

/// Ultimo orario previsto non successivo ad `adesso`.
pub fn precedente(p: &Pianificazione, creato: DateTime<Local>, adesso: DateTime<Local>) -> Option<DateTime<Local>> {
    if !p.attiva {
        return None;
    }
    if p.frequenza == Frequenza::Oraria {
        let passo = p.passo();
        let n = (adesso - creato).num_seconds().div_euclid(passo);
        return (n >= 1).then(|| creato + Duration::seconds(n * passo));
    }
    let oggi = adesso.date_naive();
    (0..32).map(|i| oggi - Duration::days(i)).filter(|g| giorno_valido(p, *g)).map(|g| istante(g, ora(p))).find(|t| *t <= adesso).filter(|t| *t > creato)
}

/// Primo orario previsto dopo `adesso`.
pub fn prossimo(p: &Pianificazione, creato: DateTime<Local>, adesso: DateTime<Local>) -> Option<DateTime<Local>> {
    if !p.attiva {
        return None;
    }
    if p.frequenza == Frequenza::Oraria {
        let passo = p.passo();
        let n = (adesso - creato).num_seconds().div_euclid(passo).max(0);
        return Some(creato + Duration::seconds((n + 1) * passo));
    }
    let oggi = adesso.date_naive();
    (0..32).map(|i| oggi + Duration::days(i)).filter(|g| giorno_valido(p, *g)).map(|g| istante(g, ora(p))).find(|t| *t > adesso)
}

/// Cosa fare adesso per un lavoro, guardando i tentativi già fatti.
#[derive(PartialEq, Eq, Debug)]
pub enum Azione {
    Niente,
    /// `ripetizione`: un tentativo per lo stesso orario è già fallito (e già segnalato).
    Esegui { ripetizione: bool },
}

const TENTATIVI: usize = 3;

pub fn azione(l: &Lavoro, storia: &[Esecuzione], adesso: DateTime<Local>) -> Azione {
    let Some(previsto) = precedente(&l.pianificazione, l.creato, adesso) else { return Azione::Niente };
    let miei = || storia.iter().filter(|e| e.lavoro == l.id && e.operazione == "backup");
    // Ogni pochi minuti: dopo un errore si aspetta comunque un'ora, e lo si segnala una volta al giorno.
    if l.pianificazione.frequenza == Frequenza::Oraria
        && l.pianificazione.passo() < 3600
        && let Some(u) = miei().max_by_key(|e| e.inizio).filter(|e| e.esito == Risultato::Errore)
    {
        let attesa = adesso - u.inizio < Duration::hours(1);
        return if attesa { Azione::Niente } else { Azione::Esegui { ripetizione: u.inizio.date_naive() == adesso.date_naive() } };
    }
    let fatti: Vec<&Esecuzione> = miei().filter(|e| e.inizio >= previsto).collect();
    match fatti.iter().map(|e| e.inizio).max() {
        None => Azione::Esegui { ripetizione: false },
        Some(_) if fatti.iter().any(|e| e.esito != Risultato::Errore) || fatti.len() >= TENTATIVI => Azione::Niente,
        // Es. disco esterno scollegato: si riprova dopo un'ora.
        Some(u) if adesso - u >= Duration::hours(1) => Azione::Esegui { ripetizione: true },
        Some(_) => Azione::Niente,
    }
}

/// Vero se l'ultimo backup previsto non è riuscito, o non è partito entro due ore.
pub fn in_ritardo(l: &Lavoro, storia: &[Esecuzione], adesso: DateTime<Local>) -> bool {
    precedente(&l.pianificazione, l.creato, adesso).is_some_and(|p| {
        adesso - p > Duration::hours(2)
            && !storia.iter().any(|e| e.lavoro == l.id && e.operazione == "backup" && e.inizio >= p && matches!(e.esito, Risultato::Ok | Risultato::Avvisi))
    })
}
