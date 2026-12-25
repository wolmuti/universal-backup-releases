//! Formato su disco degli archivi (vedi docs/FORMATO.md).
//!
//! <destinazione>/<nome>/archivio.json          identità, versione del formato, chiave protetta dalla password
//! <destinazione>/<nome>/punti/<id>/punto.json   riassunto leggibile del backup
//! <destinazione>/<nome>/punti/<id>/indice.ubi   elenco dei file (JSON, zstd, cifrato se l'archivio lo è)
//! <destinazione>/<nome>/punti/<id>/dati-NNNNN.ubp   blocchi di dati
//!
//! Un backup in corso sta in <id>.parziale e prende il nome definitivo solo quando è completo.

use crate::{Esito, lingua::tr, modelli::*};
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

pub const VERSIONE_FORMATO: u32 = 1;
/// Dimensione dei blocchi in cui vengono divisi i file.
pub const BLOCCO: usize = 4 * 1024 * 1024;
/// Dimensione massima di un file di dati: resta sotto il limite di 4 GB dei dischi FAT32.
const MAX_PACCHETTO: u64 = 1024 * 1024 * 1024;

/// Per quanto tempo non si eliminano backup dopo una modifica di massa sospetta.
pub const GIORNI_SOSPETTO: i64 = 30;

pub type Chiave = [u8; 32];

#[derive(Serialize, Deserialize, Clone)]
pub struct Protezione {
    pub sale: String,
    pub memoria_kib: u32,
    pub passaggi: u32,
    pub paralleli: u32,
    /// Chiave dell'archivio, cifrata con la chiave derivata dalla password.
    pub chiave: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Intestazione {
    pub programma: String,
    pub formato: u32,
    pub nome: String,
    #[serde(default)]
    pub origine: Origine,
    pub protezione: Option<Protezione>,
}

#[derive(Clone)]
pub struct Archivio {
    pub cartella: PathBuf,
    pub intestazione: Intestazione,
    pub chiave: Option<Chiave>,
}

/// Dove si trova un blocco di dati.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pezzo {
    /// Impronta BLAKE3 del contenuto originale.
    pub h: String,
    /// Posizione del punto in `Indice::punti`.
    pub p: u32,
    pub k: u32,
    pub o: u64,
    pub n: u32,
    pub r: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Genere {
    #[serde(rename = "f")]
    File,
    #[serde(rename = "d")]
    Cartella,
    #[serde(rename = "l")]
    Collegamento,
    #[serde(rename = "b")]
    Disco,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DatiDisco {
    pub nome: String,
    pub parte: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Elemento {
    pub p: String,
    pub t: Genere,
    #[serde(default)]
    pub s: u64,
    /// Data di modifica: secondi e nanosecondi dal 1970.
    #[serde(default)]
    pub m: (i64, u32),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modo: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prop: Option<(u32, u32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub l: Option<String>,
    /// Solo per i dischi: come riconoscerlo e se è una singola partizione.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub d: Option<Box<DatiDisco>>,
    /// Blocchi del file, come posizioni in `Indice::pezzi`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub c: Vec<u32>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Indice {
    /// "windows" oppure "unix": serve a interpretare i percorsi.
    pub sistema: String,
    pub sorgenti: Vec<String>,
    pub punti: Vec<String>,
    pub pezzi: Vec<Pezzo>,
    pub voci: Vec<Elemento>,
}

pub fn nome_cartella(nome: &str) -> String {
    let s: String = nome.trim().chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let s = s.trim_matches(['.', ' ']).to_string();
    if s.is_empty() { "backup".into() } else { s }
}

fn deriva(password: &str, p: &Protezione) -> Esito<Chiave> {
    let sale = B64.decode(&p.sale).map_err(|e| e.to_string())?;
    // I parametri arrivano da un file: limiti ragionevoli per non esaurire la memoria.
    if p.memoria_kib > 1024 * 1024 || p.passaggi > 20 || p.paralleli > 16 {
        return Err(danneggiato("archivio.json"));
    }
    let par = argon2::Params::new(p.memoria_kib, p.passaggi, p.paralleli, Some(32)).map_err(|e| e.to_string())?;
    let mut k = [0u8; 32];
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, par)
        .hash_password_into(password.as_bytes(), &sale, &mut k)
        .map_err(|e| e.to_string())?;
    Ok(k)
}

pub fn cifra(chiave: &Chiave, dati: &[u8], contesto: &[u8]) -> Esito<Vec<u8>> {
    let nonce: [u8; 12] = rand::random();
    let c = Aes256Gcm::new(chiave.into());
    let mut out = nonce.to_vec();
    out.extend(c.encrypt(Nonce::from_slice(&nonce), Payload { msg: dati, aad: contesto }).map_err(|_| "aes".to_string())?);
    Ok(out)
}

pub fn decifra(chiave: &Chiave, dati: &[u8], contesto: &[u8]) -> Option<Vec<u8>> {
    if dati.len() < 28 {
        return None;
    }
    let (nonce, ct) = dati.split_at(12);
    Aes256Gcm::new(chiave.into()).decrypt(Nonce::from_slice(nonce), Payload { msg: ct, aad: contesto }).ok()
}

pub fn danneggiato(cosa: &str) -> String {
    tr(&format!("Dati del backup danneggiati o illeggibili ({cosa})"), &format!("Backup data damaged or unreadable ({cosa})"))
}

/// Scrive un file in modo che, anche se manca la corrente, resti o la versione vecchia o quella nuova.
pub fn scrivi_sicuro(p: &Path, dati: &[u8]) -> std::io::Result<()> {
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut f = File::create(&tmp)?;
    f.write_all(dati)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, p)
}

impl Archivio {
    pub fn esiste(cartella: &Path) -> bool {
        cartella.join("archivio.json").is_file()
    }

    pub fn crea(cartella: &Path, nome: &str, origine: Origine, password: Option<&str>) -> Esito<Archivio> {
        fs::create_dir_all(cartella.join("punti"))
            .map_err(|e| tr(&format!("Non riesco a scrivere in {}: {e}", cartella.display()), &format!("Cannot write to {}: {e}", cartella.display())))?;
        let mut chiave = None;
        let mut protezione = None;
        if let Some(pw) = password {
            let k: Chiave = rand::random();
            let sale: [u8; 16] = rand::random();
            let mut p = Protezione { sale: B64.encode(sale), memoria_kib: 64 * 1024, passaggi: 3, paralleli: 1, chiave: String::new() };
            p.chiave = B64.encode(cifra(&deriva(pw, &p)?, &k, b"chiave")?);
            chiave = Some(k);
            protezione = Some(p);
        }
        let intestazione = Intestazione { programma: "Universal Backup by wolmuti".into(), formato: VERSIONE_FORMATO, nome: nome.into(), origine, protezione };
        scrivi_sicuro(&cartella.join("archivio.json"), &serde_json::to_vec_pretty(&intestazione).unwrap()).map_err(|e| e.to_string())?;
        Ok(Archivio { cartella: cartella.into(), intestazione, chiave })
    }

    /// Apre un archivio; se è protetto la chiave manca finché non si chiama `sblocca` o `con_chiave`.
    pub fn apri(cartella: &Path) -> Esito<Archivio> {
        let b = fs::read(cartella.join("archivio.json")).map_err(|_| {
            tr(&format!("In {} non c'è un backup di Universal Backup, oppure il disco non è collegato", cartella.display()),
               &format!("There is no Universal Backup archive in {}, or the drive is not connected", cartella.display()))
        })?;
        let intestazione: Intestazione = serde_json::from_slice(&b).map_err(|_| danneggiato("archivio.json"))?;
        if intestazione.formato > VERSIONE_FORMATO {
            return Err(tr("Questo backup è stato fatto con una versione più recente del programma: aggiorna Universal Backup", "This backup was made with a newer version of the program: update Universal Backup"));
        }
        Ok(Archivio { cartella: cartella.into(), intestazione, chiave: None })
    }

    pub fn cifrato(&self) -> bool {
        self.intestazione.protezione.is_some()
    }

    pub fn sblocca(&mut self, password: &str) -> Esito<()> {
        let Some(p) = &self.intestazione.protezione else { return Ok(()) };
        let c = B64.decode(&p.chiave).map_err(|_| danneggiato("archivio.json"))?;
        let k = decifra(&deriva(password, p)?, &c, b"chiave").ok_or_else(|| tr("Password errata", "Wrong password"))?;
        self.chiave = Some(k.try_into().map_err(|_| danneggiato("archivio.json"))?);
        Ok(())
    }

    pub fn pronto(&self) -> Esito<()> {
        if self.cifrato() && self.chiave.is_none() {
            return Err(tr("Serve la password del backup", "The backup password is required"));
        }
        Ok(())
    }

    pub fn dir_punto(&self, id: &str) -> PathBuf {
        self.cartella.join("punti").join(id)
    }

    /// Backup completati, dal più recente.
    pub fn punti(&self) -> Esito<Vec<Punto>> {
        let mut v = Vec::new();
        let dir = self.cartella.join("punti");
        for e in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            if e.path().extension().is_some_and(|x| x == "parziale") {
                continue;
            }
            // Un punto.json illeggibile non deve nascondere gli altri backup.
            if let Some(p) = fs::read(e.path().join("punto.json")).ok().and_then(|b| serde_json::from_slice::<Punto>(&b).ok())
                && e.file_name().to_string_lossy() == p.id
            {
                v.push(p);
            }
        }
        v.sort_by(|a: &Punto, b| b.id.cmp(&a.id));
        Ok(v)
    }

    pub fn leggi_indice(&self, id: &str) -> Esito<Indice> {
        self.pronto()?;
        if id.is_empty() || id.contains(['/', '\\', '.']) {
            return Err(danneggiato(id));
        }
        let mut b = fs::read(self.dir_punto(id).join("indice.ubi")).map_err(|e| format!("{id}: {e}"))?;
        if let Some(k) = &self.chiave {
            b = decifra(k, &b, id.as_bytes()).ok_or_else(|| danneggiato(id))?;
        }
        let json = zstd::decode_all(&b[..]).map_err(|_| danneggiato(id))?;
        serde_json::from_slice(&json).map_err(|_| danneggiato(id))
    }

    pub fn scrivi_indice(&self, dir: &Path, id: &str, indice: &Indice) -> Esito<u64> {
        let mut b = zstd::encode_all(&serde_json::to_vec(indice).map_err(|e| e.to_string())?[..], 3).map_err(|e| e.to_string())?;
        if let Some(k) = &self.chiave {
            b = cifra(k, &b, id.as_bytes())?;
        }
        scrivi_sicuro(&dir.join("indice.ubi"), &b).map_err(|e| e.to_string())?;
        Ok(b.len() as u64)
    }

    /// Elimina i backup rimasti a metà (computer spento, disco scollegato).
    pub fn pulisci_parziali(&self) {
        if let Ok(d) = fs::read_dir(self.cartella.join("punti")) {
            for e in d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "parziale")) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }

    /// Tiene gli ultimi `conserva` completi con i backup che ne dipendono; elimina il resto. 0 = tieni tutto.
    pub fn pulizia(&self, conserva: u32) -> Esito<u32> {
        if conserva == 0 {
            return Ok(0);
        }
        let punti = self.punti()?;
        if punti.iter().any(|p| p.sospetto && chrono::Local::now() - p.data < chrono::Duration::days(GIORNI_SOSPETTO)) {
            return Ok(0);
        }
        let Some(taglio) = punti.iter().filter(|p| p.tipo == Tipo::Full).nth(conserva as usize - 1).map(|p| p.id.clone()) else { return Ok(0) };
        // Mai toccare un punto da cui dipende qualcosa che resta.
        let ora = chrono::Local::now();
        let resta = |p: &Punto| p.id >= taglio || p.protetto_fino.is_some_and(|f| f > ora);
        let servono: std::collections::HashSet<&String> = punti.iter().filter(|p| resta(p)).flat_map(|p| &p.dipende).collect();
        let mut n = 0;
        for p in punti.iter().filter(|p| !resta(p) && !servono.contains(&p.id)) {
            // Prima si toglie dall'elenco con una rinomina, poi si cancella.
            let dir = self.dir_punto(&p.id);
            if p.protetto_fino.is_some() {
                crate::protezione::sblocca(&dir);
            }
            let via = self.cartella.join("punti").join(format!("{}.parziale", p.id));
            fs::rename(&dir, &via).map_err(|e| e.to_string())?;
            fs::remove_dir_all(&via).map_err(|e| e.to_string())?;
            n += 1;
        }
        Ok(n)
    }
}

/// Scrive i blocchi nei file di dati del backup in corso.
pub struct Scrittore<'a> {
    arch: &'a Archivio,
    dir: PathBuf,
    livello: i32,
    file: Option<File>,
    numero: u32,
    posizione: u64,
    pub scritti: u64,
}

impl<'a> Scrittore<'a> {
    pub fn nuovo(arch: &'a Archivio, dir: &Path, compressione: u8) -> Self {
        let livello = match compressione { 0 => 0, 1 => 1, _ => 12 };
        Self { arch, dir: dir.into(), livello, file: None, numero: 0, posizione: 0, scritti: 0 }
    }

    pub fn aggiungi(&mut self, dati: &[u8], impronta: &blake3::Hash, punto: u32) -> Esito<Pezzo> {
        // Primo byte: 1 = compresso, 0 = così com'è (se comprimere non conviene).
        let mut b = Vec::with_capacity(dati.len() / 2);
        b.push(1u8);
        if self.livello > 0 {
            b.extend(zstd::bulk::compress(dati, self.livello).map_err(|e| e.to_string())?);
        }
        if self.livello == 0 || b.len() > dati.len() {
            b.clear();
            b.push(0);
            b.extend_from_slice(dati);
        }
        if let Some(k) = &self.arch.chiave {
            b = cifra(k, &b, impronta.as_bytes())?;
        }
        if self.file.is_none() || self.posizione + b.len() as u64 > MAX_PACCHETTO {
            self.chiudi()?;
            self.numero += 1;
            self.posizione = 0;
            self.file = Some(File::create(self.dir.join(format!("dati-{:05}.ubp", self.numero))).map_err(errore_scrittura)?);
        }
        self.file.as_mut().unwrap().write_all(&b).map_err(errore_scrittura)?;
        let p = Pezzo { h: impronta.to_hex().to_string(), p: punto, k: self.numero, o: self.posizione, n: b.len() as u32, r: dati.len() as u32 };
        self.posizione += b.len() as u64;
        self.scritti += b.len() as u64;
        Ok(p)
    }

    pub fn chiudi(&mut self) -> Esito<()> {
        if let Some(f) = self.file.take() {
            f.sync_all().map_err(errore_scrittura)?;
        }
        Ok(())
    }
}

fn errore_scrittura(e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::StorageFull {
        return tr("Spazio esaurito nella destinazione", "The destination is full");
    }
    tr(&format!("Scrittura nella destinazione non riuscita: {e}"), &format!("Writing to the destination failed: {e}"))
}

/// Legge i blocchi, controllando sempre che il contenuto corrisponda all'impronta.
pub struct Lettore {
    arch: Archivio,
    /// Cartelle dei punti ancora con il nome provvisorio (per la verifica subito dopo il backup).
    pub provvisorio: Option<(String, PathBuf)>,
    aperti: HashMap<(String, u32), File>,
}

impl Lettore {
    pub fn nuovo(arch: &Archivio) -> Self {
        Self { arch: arch.clone(), provvisorio: None, aperti: HashMap::new() }
    }

    pub fn leggi(&mut self, indice: &Indice, pezzo: &Pezzo) -> Esito<Vec<u8>> {
        let id = indice.punti.get(pezzo.p as usize).filter(|i| !i.contains(['/', '\\', '.'])).ok_or_else(|| danneggiato("indice"))?;
        let nome = format!("{id}/dati-{:05}.ubp", pezzo.k);
        if pezzo.n as usize > BLOCCO + 1024 || pezzo.r as usize > BLOCCO {
            return Err(danneggiato(&nome));
        }
        let chiave = (id.clone(), pezzo.k);
        if !self.aperti.contains_key(&chiave) {
            if self.aperti.len() > 32 {
                self.aperti.clear();
            }
            let dir = match &self.provvisorio {
                Some((i, d)) if i == id => d.clone(),
                _ => self.arch.dir_punto(id),
            };
            let f = File::open(dir.join(format!("dati-{:05}.ubp", pezzo.k)))
                .map_err(|e| tr(&format!("Manca una parte del backup ({nome}): {e}"), &format!("Part of the backup is missing ({nome}): {e}")))?;
            self.aperti.insert(chiave.clone(), f);
        }
        let f = self.aperti.get_mut(&chiave).unwrap();
        let mut b = vec![0; pezzo.n as usize];
        f.seek(SeekFrom::Start(pezzo.o)).and_then(|_| f.read_exact(&mut b)).map_err(|_| danneggiato(&nome))?;
        let h = blake3::Hash::from_hex(&pezzo.h).map_err(|_| danneggiato(&nome))?;
        if let Some(k) = &self.arch.chiave {
            b = decifra(k, &b, h.as_bytes()).ok_or_else(|| danneggiato(&nome))?;
        }
        let dati = match b.first() {
            Some(1) => zstd::bulk::decompress(&b[1..], pezzo.r as usize).map_err(|_| danneggiato(&nome))?,
            Some(0) => b.split_off(1),
            _ => return Err(danneggiato(&nome)),
        };
        if blake3::hash(&dati) != h {
            return Err(danneggiato(&nome));
        }
        Ok(dati)
    }
}
