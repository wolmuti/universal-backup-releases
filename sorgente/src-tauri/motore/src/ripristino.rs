//! Consultazione, ripristino granulare e verifica dei backup.
use crate::{ANNULLATO, Esito, Osservatore, archivio::*, lingua::tr, modelli::Voce};
use chrono::{DateTime, Local, TimeZone};
use filetime::FileTime;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, Write};
use std::path::{Component, Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Conflitto {
    /// Tiene il file attuale e affianca quello ripristinato.
    Rinomina,
    Sovrascrivi,
    Salta,
}

#[derive(Default, Debug)]
pub struct Conteggio {
    pub file: u64,
    pub byte: u64,
    pub avvisi: Vec<String>,
}

fn sep(i: &Indice) -> char {
    if i.sistema == "windows" { '\\' } else { '/' }
}

fn sotto(p: &str, cartella: &str, sep: char) -> bool {
    p.strip_prefix(cartella).is_some_and(|r| r.is_empty() || r.starts_with(sep) || cartella.ends_with(sep))
}

fn data(m: (i64, u32)) -> DateTime<Local> {
    Local.timestamp_opt(m.0, m.1.min(999_999_999)).single().unwrap_or_default()
}

fn tipo_immagine(e: &Elemento) -> &'static str {
    match (&e.t, &e.d) {
        (Genere::Disco, Some(d)) if d.parte => "partizione",
        (Genere::Disco, _) => "disco",
        _ => "",
    }
}

/// Contenuto di una cartella; con "" le sorgenti del backup.
pub fn elenca(i: &Indice, cartella: &str) -> Vec<Voce> {
    let s = sep(i);
    let mut v: BTreeMap<String, Voce> = BTreeMap::new();
    if cartella.is_empty() {
        for r in &i.sorgenti {
            if let Some(e) = i.voci.iter().find(|e| &e.p == r) {
                v.insert(r.clone(), Voce { percorso: r.clone(), nome: e.nome_disco().into(), cartella: e.t == Genere::Cartella, byte: 0, modificato: data(e.m), immagine: tipo_immagine(e) });
            }
        }
        for e in &i.voci {
            for x in v.values_mut().filter(|x| sotto(&e.p, &x.percorso, s)) {
                x.byte += e.s;
            }
        }
        return v.into_values().collect();
    }
    let inizio = if cartella.ends_with(s) { cartella.to_string() } else { format!("{cartella}{s}") };
    for e in &i.voci {
        let Some(resto) = e.p.strip_prefix(&inizio).filter(|r| !r.is_empty()) else { continue };
        let nome = resto.split(s).next().unwrap();
        let x = v.entry(nome.into()).or_insert_with(|| Voce { percorso: format!("{inizio}{nome}"), nome: nome.into(), cartella: true, byte: 0, modificato: data(e.m), immagine: "" });
        x.byte += e.s;
        if resto == nome {
            x.cartella = e.t == Genere::Cartella;
            x.modificato = data(e.m);
        }
    }
    let mut v: Vec<Voce> = v.into_values().collect();
    v.sort_by_key(|x| (!x.cartella, x.nome.to_lowercase()));
    v
}

pub const MASSIMO_TROVATI: usize = 300;

/// File il cui nome contiene il testo.
pub fn cerca(i: &Indice, testo: &str) -> Vec<Voce> {
    let t = testo.to_lowercase();
    let s = sep(i);
    i.voci
        .iter()
        .filter_map(|e| {
            let nome = if e.t == Genere::Disco { e.nome_disco() } else { e.p.trim_end_matches(s).rsplit(s).next()? };
            nome.to_lowercase().contains(&t).then(|| Voce { percorso: e.p.clone(), nome: nome.into(), cartella: e.t == Genere::Cartella, byte: e.s, modificato: data(e.m), immagine: tipo_immagine(e) })
        })
        .take(MASSIMO_TROVATI)
        .collect()
}

/// Percorso originale trasformato in relativo e sicuro: "C:\Dati\a" -> "C/Dati/a". Vale anche tra sistemi diversi.
fn relativo(p: &str, windows: bool) -> PathBuf {
    let parti: Vec<&str> = if windows { p.split(['\\', '/']).collect() } else { p.split('/').collect() };
    let mut out = PathBuf::new();
    for x in parti.into_iter().filter(|x| !x.is_empty() && *x != "." && *x != "..") {
        if cfg!(windows) || windows {
            let x: String = x.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
            out.push(x.strip_suffix('_').filter(|d| d.len() == 1 && out.as_os_str().is_empty()).unwrap_or(&x));
        } else {
            out.push(x);
        }
    }
    out
}

pub(crate) fn affianca(p: &Path) -> PathBuf {
    let base = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let est = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (1..).map(|n| p.with_file_name(if n == 1 { format!("{base} ({}){est}", tr("ripristinato", "restored")) } else { format!("{base} ({} {n}){est}", tr("ripristinato", "restored")) }))
        .find(|q| fs::symlink_metadata(q).is_err())
        .unwrap()
}

/// Ripristina gli elementi scelti (tutto se `selezione` è vuota). `destinazione` None = posizione originale.
pub fn ripristina(arch: &Archivio, id: &str, selezione: &[String], destinazione: Option<&Path>, conflitto: Conflitto, oss: &dyn Osservatore) -> Esito<Conteggio> {
    let indice = arch.leggi_indice(id)?;
    let win = indice.sistema == "windows";
    if destinazione.is_none() && win != cfg!(windows) {
        return Err(tr("Questo backup viene da un altro sistema operativo: scegli una cartella in cui ripristinare", "This backup comes from another operating system: choose a folder to restore to"));
    }
    let s = sep(&indice);
    let scelti: Vec<&Elemento> = indice.voci.iter().filter(|e| selezione.is_empty() || selezione.iter().any(|x| sotto(&e.p, x, s))).collect();
    if scelti.is_empty() {
        return Err(tr("Nessun file da ripristinare", "No files to restore"));
    }
    if destinazione.is_none() && scelti.iter().any(|e| e.t == Genere::Disco) {
        return Err(tr("Per un'immagine scegli una cartella oppure il disco su cui scriverla", "For an image choose a folder or the disk to write it to"));
    }
    let contenuti = || scelti.iter().filter(|e| matches!(e.t, Genere::File | Genere::Disco));
    oss.fase("ripristino", contenuti().count() as u64, contenuti().map(|e| e.s).sum());

    let mut lettore = Lettore::nuovo(arch);
    let mut c = Conteggio::default();
    let mut letti = 0u64;
    let mut cartelle: Vec<(PathBuf, &Elemento)> = Vec::new();
    // Cartelle create o attraversate: servono a non scrivere mai passando da un collegamento ripristinato.
    let mut collegamenti: HashSet<PathBuf> = HashSet::new();
    for e in &scelti {
        if oss.annullato() {
            return Err(ANNULLATO.into());
        }
        let dove = match destinazione {
            Some(d) if e.t == Genere::Disco => {
                let dispositivo = relativo(&e.p, win).file_name().unwrap_or_default().to_string_lossy().into_owned();
                d.join(match &e.d {
                    Some(x) => format!("{} ({dispositivo}).img", nome_cartella(&x.nome)),
                    None => format!("{dispositivo}.img"),
                })
            }
            Some(d) => d.join(relativo(&e.p, win)),
            None => PathBuf::from(&e.p),
        };
        if dove.components().any(|x| x == Component::ParentDir) || dove.ancestors().skip(1).any(|a| collegamenti.contains(a)) {
            c.avvisi.push(danneggiato(&e.p));
            continue;
        }
        oss.avanza(&e.p, c.file, letti);
        let r = match e.t {
            Genere::Cartella => fs::create_dir_all(&dove).map(|_| cartelle.push((dove.clone(), e))).map_err(|x| x.to_string()),
            Genere::Collegamento => collegamento(e, &dove, conflitto).inspect(|_| { collegamenti.insert(dove.clone()); }),
            Genere::File | Genere::Disco => un_file(&indice, e, &dove, conflitto, &mut lettore, oss, c.file, &mut letti).map(|b| {
                c.file += 1;
                c.byte += b;
            }),
        };
        match r {
            Ok(()) => {}
            Err(x) if x == ANNULLATO => return Err(x),
            Err(x) => c.avvisi.push(tr(&format!("Non ripristinato: {} ({x})", e.p), &format!("Not restored: {} ({x})", e.p))),
        }
    }
    // Permessi e date delle cartelle alla fine, dalla più profonda: scriverci dentro li cambierebbe.
    for (p, e) in cartelle.iter().rev() {
        attributi(p, e);
    }
    Ok(c)
}

fn attributi(p: &Path, e: &Elemento) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, chown};
        if let Some((u, g)) = e.prop {
            // Riesce solo come amministratore; altrimenti il file resta dell'utente attuale.
            let _ = chown(p, Some(u), Some(g));
        }
        if let Some(m) = e.modo {
            let _ = fs::set_permissions(p, fs::Permissions::from_mode(m));
        }
    }
    let _ = filetime::set_file_mtime(p, FileTime::from_unix_time(e.m.0, e.m.1));
}

fn collegamento(e: &Elemento, dove: &Path, conflitto: Conflitto) -> Esito<()> {
    let meta = e.l.as_deref().ok_or_else(|| danneggiato(&e.p))?;
    if let Some(d) = dove.parent() {
        fs::create_dir_all(d).map_err(|x| x.to_string())?;
    }
    if fs::symlink_metadata(dove).is_ok() {
        if conflitto != Conflitto::Sovrascrivi || fs::read_link(dove).is_ok_and(|l| l == Path::new(meta)) {
            return Ok(());
        }
        fs::remove_file(dove).map_err(|x| x.to_string())?;
    }
    #[cfg(unix)]
    return std::os::unix::fs::symlink(meta, dove).map_err(|x| x.to_string());
    #[cfg(windows)]
    {
        let bersaglio = dove.parent().unwrap_or(Path::new("")).join(meta);
        return if bersaglio.is_dir() { std::os::windows::fs::symlink_dir(meta, dove) } else { std::os::windows::fs::symlink_file(meta, dove) }.map_err(|x| x.to_string());
    }
}

#[allow(clippy::too_many_arguments)]
fn un_file(indice: &Indice, e: &Elemento, dove: &Path, conflitto: Conflitto, lettore: &mut Lettore, oss: &dyn Osservatore, fatti: u64, letti: &mut u64) -> Esito<u64> {
    let mut finale = dove.to_path_buf();
    if let Ok(m) = fs::symlink_metadata(dove) {
        let uguale = m.is_file() && m.len() == e.s && crate::scansione::data_modifica(&m) == e.m;
        if uguale || conflitto == Conflitto::Salta {
            *letti += e.s;
            return Ok(0);
        }
        if conflitto == Conflitto::Rinomina {
            finale = affianca(dove);
        }
    }
    sostituisci(&finale, |f| scrivi_pezzi(indice, e, f, lettore, oss, fatti, letti), |tmp| attributi(tmp, e)).map(|_| e.s)
}

/// Scrive un file a fianco e lo rinomina alla fine: quello attuale resta intatto se qualcosa va storto.
pub(crate) fn sostituisci(finale: &Path, scrivi: impl FnOnce(&mut File) -> Esito<()>, rifinisci: impl FnOnce(&Path)) -> Esito<()> {
    let cartella = finale.parent().ok_or("percorso")?;
    fs::create_dir_all(cartella).map_err(|x| x.to_string())?;
    let tmp = cartella.join(format!(".ub-{:016x}.tmp", rand::random::<u64>()));
    let r = (|| {
        let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|x| x.to_string())?;
        scrivi(&mut f)?;
        f.sync_data().map_err(|x| x.to_string())?;
        drop(f);
        rifinisci(&tmp);
        fs::rename(&tmp, finale).map_err(|x| x.to_string())
    })();
    if r.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    r
}

fn scrivi_pezzi(indice: &Indice, e: &Elemento, f: &mut File, lettore: &mut Lettore, oss: &dyn Osservatore, fatti: u64, letti: &mut u64) -> Esito<()> {
    let mut tot = 0u64;
    for i in &e.c {
        if oss.annullato() {
            return Err(ANNULLATO.into());
        }
        let p = indice.pezzi.get(*i as usize).ok_or_else(|| danneggiato(&e.p))?;
        let b = lettore.leggi(indice, p)?;
        f.write_all(&b).map_err(|x| x.to_string())?;
        tot += b.len() as u64;
        *letti += b.len() as u64;
        oss.avanza(&e.p, fatti, *letti);
    }
    if tot != e.s {
        return Err(danneggiato(&e.p));
    }
    Ok(())
}

/// Scrive un'immagine su un disco o una partizione già aperti, cancellandone il contenuto. `elemento` "" = la prima.
pub fn scrivi_disco(arch: &Archivio, id: &str, elemento: &str, f: &mut File, spazio: u64, oss: &dyn Osservatore) -> Esito<Conteggio> {
    let indice = arch.leggi_indice(id)?;
    let e = indice.voci.iter().find(|e| e.t == Genere::Disco && (elemento.is_empty() || e.p == elemento)).ok_or_else(|| tr("Questo backup non contiene l'immagine di un disco", "This backup does not contain a disk image"))?;
    if spazio < e.s {
        return Err(tr("Il disco scelto è più piccolo di quello salvato", "The chosen disk is smaller than the saved one"));
    }
    oss.fase("ripristino", 1, e.s);
    let mut lettore = Lettore::nuovo(arch);
    let pezzo = |i: u32| indice.pezzi.get(i as usize).ok_or_else(|| danneggiato(&e.p));
    // Il primo blocco (tabella delle partizioni, avvio) va per ultimo: se ci si ferma a metà il disco non sembra valido.
    let Some((primo, altri)) = e.c.split_first() else { return Err(danneggiato(&e.p)) };
    let inizio = lettore.leggi(&indice, pezzo(*primo)?)?;
    let scrivi = |f: &mut File, b: &[u8]| f.write_all(b).map_err(|x| x.to_string());
    f.rewind().map_err(|x| x.to_string())?;
    scrivi(f, &vec![0; inizio.len()])?;
    let mut tot = inizio.len() as u64;
    for i in altri {
        if oss.annullato() {
            return Err(ANNULLATO.into());
        }
        let b = lettore.leggi(&indice, pezzo(*i)?)?;
        scrivi(f, &b)?;
        tot += b.len() as u64;
        oss.avanza(e.nome_disco(), 0, tot);
    }
    if tot != e.s {
        return Err(danneggiato(&e.p));
    }
    f.rewind().map_err(|x| x.to_string())?;
    scrivi(f, &inizio)?;
    f.sync_all().map_err(|x| x.to_string())?;
    Ok(Conteggio { file: 1, byte: e.s, avvisi: vec![] })
}

/// Rilegge tutti i dati necessari a un punto e ne controlla le impronte.
pub fn verifica(arch: &Archivio, id: &str, oss: &dyn Osservatore) -> Esito<Conteggio> {
    let indice = arch.leggi_indice(id)?;
    oss.fase("verifica", indice.pezzi.len() as u64, indice.pezzi.iter().map(|p| p.r as u64).sum());
    let mut l = Lettore::nuovo(arch);
    let mut rotti = HashSet::new();
    let mut c = Conteggio::default();
    for (i, p) in indice.pezzi.iter().enumerate() {
        if oss.annullato() {
            return Err(ANNULLATO.into());
        }
        if l.leggi(&indice, p).is_err() {
            rotti.insert(i as u32);
        }
        c.byte += p.r as u64;
        oss.avanza("", i as u64 + 1, c.byte);
    }
    for e in &indice.voci {
        if matches!(e.t, Genere::File | Genere::Disco) {
            c.file += 1;
            if e.c.iter().any(|i| rotti.contains(i) || *i as usize >= indice.pezzi.len()) {
                c.avvisi.push(tr(&format!("File danneggiato nel backup: {}", e.p), &format!("File damaged in the backup: {}", e.p)));
            }
        }
    }
    Ok(c)
}
