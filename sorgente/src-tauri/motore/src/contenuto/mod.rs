//! File e cartelle dentro l'immagine di un disco: si leggono direttamente dal backup, senza montare nulla e senza driver.
pub mod avvio;
mod exfat;
mod ntfs;

use crate::ripristino::{Conflitto, Conteggio, MASSIMO_TROVATI, affianca, sostituisci};
use crate::{ANNULLATO, Esito, Osservatore, archivio::*, lingua::tr, modelli::Voce};
use chrono::{Local, TimeZone};
use std::collections::VecDeque;
use std::fs;
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Separa l'immagine dal percorso al suo interno: "/dev/sda" + SEPARA + "1/Users/Anna" (1 = seconda partizione).
pub const SEPARA: char = '\u{1f}';
/// Blocchi da 4 MB tenuti in memoria.
const IN_MEMORIA: usize = 40;

/// Da dove arrivano i byte: un'immagine dentro un backup oppure un disco vero.
trait Base: Send {
    fn byte(&self) -> u64;
    /// Legge almeno un byte dalla posizione `da`, che è prima della fine.
    fn leggi(&mut self, da: u64, b: &mut [u8]) -> std::io::Result<usize>;
    fn scrivi(&mut self, _da: u64, _b: &[u8]) -> std::io::Result<()> {
        Err(ErrorKind::ReadOnlyFilesystem.into())
    }
}

struct Nucleo {
    lettore: Lettore,
    indice: Arc<Indice>,
    blocchi: Vec<u32>,
    byte: u64,
    recenti: VecDeque<(u32, Arc<Vec<u8>>)>,
}

impl Nucleo {
    fn blocco(&mut self, n: usize) -> Esito<Arc<Vec<u8>>> {
        let i = *self.blocchi.get(n).ok_or_else(|| danneggiato("immagine"))?;
        if let Some(p) = self.recenti.iter().position(|(k, _)| *k == i) {
            let x = self.recenti.remove(p).unwrap();
            self.recenti.push_front(x.clone());
            return Ok(x.1);
        }
        let p = self.indice.pezzi.get(i as usize).ok_or_else(|| danneggiato("immagine"))?;
        let b = Arc::new(self.lettore.leggi(&self.indice, p)?);
        self.recenti.push_front((i, b.clone()));
        self.recenti.truncate(IN_MEMORIA);
        Ok(b)
    }
}

impl Base for Nucleo {
    fn byte(&self) -> u64 {
        self.byte
    }
    fn leggi(&mut self, da: u64, b: &mut [u8]) -> std::io::Result<usize> {
        let blocco = self.blocco((da / BLOCCO as u64) as usize).map_err(Error::other)?;
        let o = (da % BLOCCO as u64) as usize;
        let quanti = b.len().min(blocco.len().saturating_sub(o));
        b[..quanti].copy_from_slice(&blocco[o..o + quanti]);
        Ok(quanti)
    }
}

/// Una parte del disco usata come se fosse un file.
#[derive(Clone)]
struct Finestra {
    nucleo: Arc<Mutex<dyn Base>>,
    inizio: u64,
    byte: u64,
    pos: u64,
}

impl Read for Finestra {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let mut n = self.nucleo.lock().unwrap();
        let fine = self.byte.min(n.byte().saturating_sub(self.inizio));
        if self.pos >= fine || b.is_empty() {
            return Ok(0);
        }
        let lungo = b.len().min((fine - self.pos).min(BLOCCO as u64) as usize);
        let quanti = n.leggi(self.inizio + self.pos, &mut b[..lungo])?;
        self.pos += quanti as u64;
        Ok(quanti)
    }
}

impl Seek for Finestra {
    fn seek(&mut self, s: SeekFrom) -> std::io::Result<u64> {
        let p = match s {
            SeekFrom::Start(p) => Some(p),
            SeekFrom::End(d) => self.byte.checked_add_signed(d),
            SeekFrom::Current(d) => self.pos.checked_add_signed(d),
        };
        self.pos = p.ok_or_else(|| Error::from(ErrorKind::InvalidInput))?;
        Ok(self.pos)
    }
}

impl Write for Finestra {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = b.len().min(self.byte.saturating_sub(self.pos) as usize);
        self.nucleo.lock().unwrap().scrivi(self.inizio + self.pos, &b[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Finestra {
    fn leggi_a(&mut self, da: u64, b: &mut [u8]) -> Esito<()> {
        self.pos = da;
        self.read_exact(b).map_err(|e| e.to_string())
    }
    fn scrivi_a(&mut self, da: u64, b: &[u8]) -> Esito<()> {
        self.pos = da;
        self.write_all(b).map_err(|e| e.to_string())
    }
}

impl ext4_view::Ext4Read for Finestra {
    fn read(&mut self, da: u64, b: &mut [u8]) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(self.leggi_a(da, b)?)
    }
}

fn u16_a(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
fn u32_a(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_a(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tipo {
    Ntfs,
    Ext,
    Fat,
    Exfat,
    BitLocker,
    Luks,
    Altro(&'static str),
    Sconosciuto,
}

struct Parte {
    inizio: u64,
    byte: u64,
    tipo: Tipo,
    nome: String,
}

/// Dove si trova un file nel suo volume.
#[derive(Clone)]
enum Rif {
    Ntfs(u64),
    Percorso(String),
    Exfat { cluster: u32, contiguo: bool, valido: u64 },
}

#[derive(Clone)]
struct Nodo {
    nome: String,
    cartella: bool,
    byte: u64,
    m: (i64, u32),
    /// Collegamento simbolico o giunzione: non si attraversa. Vuoto se la destinazione non è nota.
    collegamento: Option<String>,
    #[cfg_attr(not(unix), allow(dead_code))]
    modo: Option<u32>,
    rif: Rif,
}

type Scrivi<'a> = &'a mut dyn FnMut(&[u8]) -> Esito<()>;

enum Volume {
    Ntfs(ntfs::Volume),
    Ext(ext4_view::Ext4),
    Fat(DiscoFat),
    Exfat(exfat::Volume),
}

fn riconosci(f: &mut Finestra) -> Tipo {
    let mut b = vec![0u8; 0x10100];
    let n = f.byte.min(b.len() as u64) as usize;
    if n < 4096 || f.leggi_a(0, &mut b[..n]).is_err() {
        return Tipo::Sconosciuto;
    }
    match () {
        _ if &b[3..11] == b"NTFS    " => Tipo::Ntfs,
        _ if &b[3..11] == b"EXFAT   " => Tipo::Exfat,
        _ if &b[3..11] == b"-FVE-FS-" => Tipo::BitLocker,
        _ if &b[..6] == b"LUKS\xba\xbe" => Tipo::Luks,
        _ if &b[1080..1082] == b"\x53\xef" => Tipo::Ext,
        _ if &b[0x10040..0x10048] == b"_BHRfS_M" => Tipo::Altro("btrfs"),
        _ if &b[..4] == b"XFSB" => Tipo::Altro("XFS"),
        _ if &b[512..520] == b"LABELONE" => Tipo::Altro("LVM"),
        _ if b[510..512] == [0x55, 0xaa] && (&b[0x36..0x39] == b"FAT" || &b[0x52..0x55] == b"FAT") => Tipo::Fat,
        _ => Tipo::Sconosciuto,
    }
}

/// Partizioni di un disco (GPT o MBR): inizio e dimensione in byte.
fn tabella(f: &mut Finestra) -> Vec<(u64, u64)> {
    let mut v = Vec::new();
    // La dimensione dei settori non è scritta da nessuna parte: si cerca l'intestazione GPT.
    for s in [512u64, 4096] {
        let mut h = [0u8; 92];
        if f.leggi_a(s, &mut h).is_err() || &h[..8] != b"EFI PART" {
            continue;
        }
        let (dove, quante, lunga) = (u64_a(&h, 72), u32_a(&h, 80).min(1024), u32_a(&h, 84).clamp(128, 4096) as usize);
        for i in 0..quante as u64 {
            let mut e = vec![0u8; lunga];
            if f.leggi_a(dove.saturating_mul(s).saturating_add(i * lunga as u64), &mut e).is_err() {
                break;
            }
            let (a, z) = (u64_a(&e, 32), u64_a(&e, 40));
            if e[..16] != [0; 16] && a > 0 && z >= a {
                v.push((a.saturating_mul(s), (z - a + 1).saturating_mul(s)));
            }
        }
        return v;
    }
    let mut b = [0u8; 512];
    if f.leggi_a(0, &mut b).is_err() || b[510..] != [0x55, 0xaa] {
        return v;
    }
    let voci = |b: &[u8; 512]| (0..4).map(|i| &b[446 + i * 16..462 + i * 16]).map(|e| (e[4], u32_a(e, 8) as u64 * 512, u32_a(e, 12) as u64 * 512)).filter(|e| e.0 != 0 && e.2 != 0).collect::<Vec<_>>();
    for (tipo, inizio, byte) in voci(&b) {
        if ![0x05, 0x0f, 0x85].contains(&tipo) {
            v.push((inizio, byte));
            continue;
        }
        // Partizione estesa: una catena di tabelle, ciascuna con una partizione logica.
        let mut qui = inizio;
        for _ in 0..128 {
            let mut e = [0u8; 512];
            if f.leggi_a(qui, &mut e).is_err() || e[510..] != [0x55, 0xaa] {
                break;
            }
            let mut prossima = None;
            for (t, a, n) in voci(&e) {
                if [0x05, 0x0f, 0x85].contains(&t) { prossima = Some(inizio + a) } else { v.push((qui + a, n)) }
            }
            match prossima {
                Some(p) => qui = p,
                None => break,
            }
        }
    }
    v
}

fn nome_valido(n: &str) -> bool {
    !n.is_empty() && n != "." && n != ".." && !n.contains(['/', '\0'])
}

impl Volume {
    fn apri(tipo: Tipo, f: Finestra) -> Esito<Self> {
        let altrimenti = tr("Si può comunque ripristinare l'intero disco o la partizione", "You can still restore the whole disk or partition");
        Ok(match tipo {
            Tipo::Ntfs => Self::Ntfs(ntfs::Volume::apri(f)?),
            Tipo::Ext => Self::Ext(ext4_view::Ext4::load(Box::new(f)).map_err(|e| e.to_string())?),
            Tipo::Fat => Self::Fat(fatfs::FileSystem::new(f, fatfs::FsOptions::new().oem_cp_converter(&Cp850)).map_err(|e| e.to_string())?),
            Tipo::Exfat => Self::Exfat(exfat::Volume::apri(f)?),
            Tipo::BitLocker | Tipo::Luks => return Err(tr(
                &format!("Questa partizione era cifrata quando è stata copiata: i singoli file non si possono leggere. {altrimenti}"),
                &format!("This partition was encrypted when it was copied: single files cannot be read. {altrimenti}"))),
            Tipo::Altro(n) => return Err(tr(&format!("Il formato {n} non si può sfogliare. {altrimenti}"), &format!("The {n} format cannot be browsed. {altrimenti}"))),
            Tipo::Sconosciuto => return Err(tr(&format!("Questa partizione non contiene file leggibili. {altrimenti}"), &format!("This partition has no readable files. {altrimenti}"))),
        })
    }

    fn radice(&self) -> Nodo {
        let rif = match self {
            Self::Ntfs(_) => Rif::Ntfs(5),
            Self::Exfat(v) => v.radice(),
            _ => Rif::Percorso(String::new()),
        };
        Nodo { nome: String::new(), cartella: true, byte: 0, m: (0, 0), collegamento: None, modo: None, rif }
    }

    fn figli(&mut self, n: &Nodo) -> Esito<Vec<Nodo>> {
        let mut v = match (self, &n.rif) {
            (Self::Ntfs(v), Rif::Ntfs(r)) => v.figli(*r)?,
            (Self::Exfat(v), r) => v.figli(r)?,
            (Self::Ext(v), Rif::Percorso(p)) => figli_ext(v, p)?,
            (Self::Fat(v), Rif::Percorso(p)) => figli_fat(v, p)?,
            _ => return Err(danneggiato(&n.nome)),
        };
        v.retain(|x| nome_valido(&x.nome));
        Ok(v)
    }

    fn leggi(&mut self, n: &Nodo, scrivi: Scrivi) -> Esito<()> {
        match (self, &n.rif) {
            (Self::Ntfs(v), Rif::Ntfs(r)) => v.leggi(*r, scrivi),
            (Self::Exfat(v), r) => v.leggi(r, n.byte, scrivi),
            (Self::Ext(v), Rif::Percorso(p)) => {
                let mut f = v.open(p.as_str()).map_err(|e| e.to_string())?;
                let mut b = vec![0; 1 << 20];
                loop {
                    match f.read_bytes(&mut b).map_err(|e| e.to_string())? {
                        0 => return Ok(()),
                        x => scrivi(&b[..x])?,
                    }
                }
            }
            (Self::Fat(v), Rif::Percorso(p)) => {
                let mut f = v.root_dir().open_file(p).map_err(|e| e.to_string())?;
                let mut b = vec![0; 1 << 20];
                loop {
                    match f.read(&mut b).map_err(|e| e.to_string())? {
                        0 => return Ok(()),
                        x => scrivi(&b[..x])?,
                    }
                }
            }
            _ => Err(danneggiato(&n.nome)),
        }
    }
}

fn figli_ext(v: &ext4_view::Ext4, p: &str) -> Esito<Vec<Nodo>> {
    let base = if p.is_empty() { "/" } else { p };
    let mut out = Vec::new();
    for e in v.read_dir(base).map_err(|e| e.to_string())? {
        let e = e.map_err(|e| e.to_string())?;
        // I nomi che non sono testo valido non si possono mostrare né scegliere.
        let Ok(nome) = e.file_name().as_str().map(String::from) else { continue };
        if !nome_valido(&nome) {
            continue;
        }
        let qui = format!("{p}/{nome}");
        let Ok(m) = v.symlink_metadata(qui.as_str()) else { continue };
        let t = m.file_type();
        if !(t.is_dir() || t.is_regular_file() || t.is_symlink()) {
            continue;
        }
        out.push(Nodo {
            cartella: t.is_dir(), byte: if t.is_regular_file() { m.len() } else { 0 }, m: (m.modified().seconds(), m.modified().nanoseconds()),
            collegamento: t.is_symlink().then(|| v.read_link(qui.as_str()).ok().and_then(|l| l.to_str().map(String::from).ok()).unwrap_or_default()),
            modo: Some(m.mode() as u32 & 0o777), nome, rif: Rif::Percorso(qui),
        });
    }
    Ok(out)
}

/// I nomi brevi con lettere accentate usano la vecchia codifica dell'Europa occidentale, la stessa di Windows in italiano.
#[derive(Debug)]
struct Cp850;
const CP850: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐└┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";

impl fatfs::OemCpConverter for Cp850 {
    fn decode(&self, b: u8) -> char {
        if b < 128 { b as char } else { CP850.chars().nth(b as usize - 128).unwrap_or('\u{fffd}') }
    }
    fn encode(&self, c: char) -> Option<u8> {
        if c.is_ascii() { Some(c as u8) } else { CP850.chars().position(|x| x == c).map(|p| p as u8 + 128) }
    }
}
type DiscoFat = fatfs::FileSystem<Finestra>;

/// Data e ora locali, come le scrivono FAT ed exFAT.
fn data_locale(anno: i32, mese: u32, giorno: u32, ora: u32, min: u32, sec: u32) -> (i64, u32) {
    (Local.with_ymd_and_hms(anno, mese, giorno, ora, min, sec).earliest().map_or(0, |d| d.timestamp()), 0)
}

fn figli_fat(v: &DiscoFat, p: &str) -> Esito<Vec<Nodo>> {
    let r = v.root_dir();
    let d = if p.is_empty() { r } else { r.open_dir(p).map_err(|e| e.to_string())? };
    d.iter()
        .map(|e| {
            let e = e.map_err(|e| e.to_string())?;
            let (nome, m) = (e.file_name(), e.modified());
            Ok(Nodo {
                cartella: e.is_dir(), byte: e.len(), collegamento: None, modo: None, rif: Rif::Percorso(if p.is_empty() { nome.clone() } else { format!("{p}/{nome}") }), nome,
                m: data_locale(m.date.year as i32, m.date.month as u32, m.date.day as u32, m.time.hour as u32, m.time.min as u32, m.time.sec as u32),
            })
        })
        .collect()
}

/// Un'immagine aperta per sfogliarla.
pub struct Contenuto {
    nucleo: Arc<Mutex<dyn Base>>,
    elemento: String,
    parti: Vec<Parte>,
}

/// Divide "1/Users/Anna" in partizione e nomi.
fn dividi(p: &str) -> Esito<(usize, Vec<&str>)> {
    let mut x = p.split('/').filter(|x| !x.is_empty());
    let n = x.next().and_then(|n| n.parse().ok()).ok_or_else(|| danneggiato(p))?;
    Ok((n, x.collect()))
}

impl Contenuto {
    pub fn apri(arch: &Archivio, indice: Arc<Indice>, elemento: &str) -> Esito<Self> {
        let e = indice.voci.iter().find(|e| e.t == Genere::Disco && e.p == elemento).ok_or_else(|| tr("Disco non trovato nel backup", "Disk not found in the backup"))?;
        let (blocchi, byte) = (e.c.clone(), e.s);
        let nucleo: Arc<Mutex<dyn Base>> = Arc::new(Mutex::new(Nucleo { lettore: Lettore::nuovo(arch), indice, blocchi, byte, recenti: VecDeque::new() }));
        let mut tutto = Finestra { nucleo: nucleo.clone(), inizio: 0, byte, pos: 0 };
        // Una partizione, o un disco senza tabella delle partizioni, comincia subito con i suoi file.
        let intero = riconosci(&mut tutto);
        let posti = if intero != Tipo::Sconosciuto { vec![(0, byte)] } else { tabella(&mut tutto) };
        let mut c = Self { nucleo, elemento: elemento.into(), parti: vec![] };
        for (n, (inizio, lungo)) in posti.into_iter().enumerate() {
            let tipo = riconosci(&mut c.finestra(inizio, lungo));
            let etichetta = c.etichetta(tipo, inizio, lungo).unwrap_or_default();
            let formato = match tipo {
                Tipo::Ntfs => "NTFS", Tipo::Ext => "ext4", Tipo::Fat => "FAT", Tipo::Exfat => "exFAT", Tipo::BitLocker => "BitLocker", Tipo::Luks => "LUKS", Tipo::Altro(x) => x, Tipo::Sconosciuto => "",
            };
            let numero = tr(&format!("Partizione {}", n + 1), &format!("Partition {}", n + 1));
            let nome = [numero.as_str(), etichetta.trim(), formato].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
            c.parti.push(Parte { inizio, byte: lungo, tipo, nome });
        }
        Ok(c)
    }

    fn finestra(&self, inizio: u64, byte: u64) -> Finestra {
        Finestra { nucleo: self.nucleo.clone(), inizio, byte, pos: 0 }
    }

    fn etichetta(&self, tipo: Tipo, inizio: u64, byte: u64) -> Option<String> {
        match Volume::apri(tipo, self.finestra(inizio, byte)).ok()? {
            Volume::Ntfs(mut v) => v.etichetta(),
            Volume::Ext(v) => v.label().to_str().ok().map(String::from),
            Volume::Fat(v) => Some(v.volume_label()).filter(|l| l != "NO NAME"),
            Volume::Exfat(mut v) => v.etichetta(),
        }
    }

    fn volume(&self, n: usize) -> Esito<Volume> {
        let p = self.parti.get(n).ok_or_else(|| danneggiato(&self.elemento))?;
        Volume::apri(p.tipo, self.finestra(p.inizio, p.byte)).map_err(|e| format!("{}: {e}", p.nome))
    }

    fn trova(v: &mut Volume, nomi: &[&str]) -> Esito<Nodo> {
        let mut qui = v.radice();
        for n in nomi {
            qui = v.figli(&qui)?.into_iter().find(|x| x.nome == **n).ok_or_else(|| tr(&format!("«{n}» non trovato"), &format!("“{n}” not found")))?;
        }
        Ok(qui)
    }

    fn voce(&self, dentro: String, n: &Nodo) -> Voce {
        Voce {
            percorso: format!("{}{SEPARA}{dentro}", self.elemento), nome: n.nome.clone(), cartella: n.cartella && n.collegamento.is_none(), byte: n.byte,
            modificato: Local.timestamp_opt(n.m.0, 0).single().unwrap_or_default(), immagine: "",
        }
    }

    /// Partizioni, se `dentro` è vuoto; altrimenti il contenuto di una cartella.
    pub fn elenca(&self, dentro: &str) -> Esito<Vec<Voce>> {
        if dentro.is_empty() && matches!(&self.parti[..], [p] if p.inizio == 0) {
            return self.elenca("0");
        }
        if dentro.is_empty() {
            return Ok(self.parti.iter().enumerate().map(|(i, p)| Voce {
                percorso: format!("{}{SEPARA}{i}", self.elemento), nome: p.nome.clone(), cartella: true, byte: p.byte, modificato: Default::default(), immagine: "",
            }).collect());
        }
        let (n, nomi) = dividi(dentro)?;
        let mut v = self.volume(n)?;
        let d = Self::trova(&mut v, &nomi)?;
        let mut f = v.figli(&d)?;
        f.sort_by_cached_key(|x| (!x.cartella, x.nome.to_lowercase()));
        Ok(f.iter().map(|x| self.voce(format!("{dentro}/{}", x.nome), x)).collect())
    }

    /// Cerca nella cartella aperta e in quelle sotto, per il tempo dato: il secondo valore dice se ha guardato tutto.
    pub fn cerca(&self, dentro: &str, testo: &str, tempo: Duration) -> Esito<(Vec<Voce>, bool)> {
        let (testo, fine) = (testo.to_lowercase(), Instant::now() + tempo);
        let mut trovati = Vec::new();
        let partenze: Vec<String> = if dentro.is_empty() { (0..self.parti.len()).map(|i| i.to_string()).collect() } else { vec![dentro.into()] };
        for p in &partenze {
            let (n, nomi) = dividi(p)?;
            let mut v = match self.volume(n) {
                Ok(v) => v,
                Err(_) if dentro.is_empty() => continue,
                Err(e) => return Err(e),
            };
            // In ampiezza: prima ciò che è più vicino.
            let mut coda = VecDeque::from([(p.clone(), Self::trova(&mut v, &nomi)?)]);
            while let Some((dove, d)) = coda.pop_front() {
                if Instant::now() > fine {
                    return Ok((trovati, false));
                }
                for x in v.figli(&d).unwrap_or_default() {
                    let qui = format!("{dove}/{}", x.nome);
                    if x.nome.to_lowercase().contains(&testo) {
                        trovati.push(self.voce(qui.clone(), &x));
                        if trovati.len() >= MASSIMO_TROVATI {
                            return Ok((trovati, false));
                        }
                    }
                    if x.cartella && x.collegamento.is_none() {
                        coda.push_back((qui, x));
                    }
                }
            }
        }
        Ok((trovati, true))
    }

    /// Copia gli elementi scelti in una cartella del computer.
    pub fn ripristina(&self, scelti: &[&str], destinazione: &Path, conflitto: Conflitto, oss: &dyn Osservatore, c: &mut Conteggio) -> Esito<()> {
        oss.fase("analisi", 0, 0);
        let mut lavori: Vec<(Volume, Vec<(PathBuf, Nodo)>)> = Vec::new();
        let mut collegamenti = 0u32;
        for s in scelti {
            let (n, nomi) = dividi(s)?;
            let mut v = self.volume(n)?;
            let mut primo = Self::trova(&mut v, &nomi)?;
            if nomi.is_empty() {
                primo.nome = self.parti[n].nome.clone();
            }
            let mut elenco = Vec::new();
            let mut pila = vec![(destinazione.join(nome_cartella(&primo.nome)), primo)];
            while let Some((dove, x)) = pila.pop() {
                if oss.annullato() {
                    return Err(ANNULLATO.into());
                }
                if x.cartella && x.collegamento.is_none() {
                    match v.figli(&x) {
                        Ok(f) => pila.extend(f.into_iter().map(|y| (dove.join(nome_cartella(&y.nome)), y))),
                        Err(e) => c.avvisi.push(non_ripristinato(&dove, &e)),
                    }
                }
                elenco.push((dove, x));
            }
            lavori.push((v, elenco));
        }
        let file = || lavori.iter().flat_map(|l| &l.1).filter(|(_, x)| !x.cartella);
        oss.fase("ripristino", file().count() as u64, file().map(|(_, x)| x.byte).sum());
        let mut letti = 0;
        for (v, elenco) in &mut lavori {
            for (dove, x) in elenco.iter() {
                if oss.annullato() {
                    return Err(ANNULLATO.into());
                }
                if x.collegamento.is_some() {
                    collegamenti += 1;
                    continue;
                }
                if x.cartella {
                    if let Err(e) = fs::create_dir_all(dove) {
                        c.avvisi.push(non_ripristinato(dove, &e.to_string()));
                    }
                    continue;
                }
                oss.avanza(&dove.display().to_string(), c.file, letti);
                match self.un_file(v, x, dove, conflitto, oss, c.file, letti) {
                    Ok(b) => (c.file, c.byte) = (c.file + 1, c.byte + b),
                    Err(e) if e == ANNULLATO => return Err(e),
                    Err(e) => c.avvisi.push(non_ripristinato(dove, &e)),
                }
                letti += x.byte;
            }
            // Le date delle cartelle alla fine, dalla più profonda.
            for (dove, x) in elenco.iter().rev().filter(|(_, x)| x.cartella && x.collegamento.is_none() && x.m.0 != 0) {
                let _ = filetime::set_file_mtime(dove, filetime::FileTime::from_unix_time(x.m.0, x.m.1));
            }
        }
        if collegamenti > 0 {
            c.avvisi.push(tr(&format!("Collegamenti non ripristinati: {collegamenti}"), &format!("Links not restored: {collegamenti}")));
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn un_file(&self, v: &mut Volume, x: &Nodo, dove: &Path, conflitto: Conflitto, oss: &dyn Osservatore, fatti: u64, letti: u64) -> Esito<u64> {
        let mut finale = dove.to_path_buf();
        if fs::symlink_metadata(dove).is_ok() {
            match conflitto {
                Conflitto::Salta => return Ok(0),
                Conflitto::Rinomina => finale = affianca(dove),
                Conflitto::Sovrascrivi => {}
            }
        }
        let mut tot = 0;
        sostituisci(&finale, |f| {
            let nome = finale.display().to_string();
            v.leggi(x, &mut |b| {
                if oss.annullato() {
                    return Err(ANNULLATO.into());
                }
                tot += b.len() as u64;
                oss.avanza(&nome, fatti, letti + tot);
                f.write_all(b).map_err(|e| e.to_string())
            })
        }, |tmp| {
            #[cfg(unix)]
            if let Some(m) = x.modo {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(tmp, fs::Permissions::from_mode(m));
            }
            if x.m.0 != 0 {
                let _ = filetime::set_file_mtime(tmp, filetime::FileTime::from_unix_time(x.m.0, x.m.1));
            }
        })?;
        Ok(tot)
    }
}

fn non_ripristinato(p: &Path, e: &str) -> String {
    tr(&format!("Non ripristinato: {} ({e})", p.display()), &format!("Not restored: {} ({e})", p.display()))
}

/// Se il percorso porta dentro l'immagine di un disco: l'immagine e il percorso al suo interno ("" = l'immagine stessa).
pub fn separa<'a>(i: &Indice, percorso: &'a str) -> Option<(&'a str, &'a str)> {
    percorso.split_once(SEPARA).or_else(|| i.voci.iter().any(|e| e.t == Genere::Disco && e.p == percorso).then_some((percorso, "")))
}

/// Ripristina file e cartelle scelti dentro una o più immagini dello stesso backup.
pub fn ripristina(arch: &Archivio, id: &str, selezione: &[String], destinazione: &Path, conflitto: Conflitto, oss: &dyn Osservatore) -> Esito<Conteggio> {
    let indice = Arc::new(arch.leggi_indice(id)?);
    let mut per_disco: Vec<(&str, Vec<&str>)> = Vec::new();
    for s in selezione {
        let (e, d) = s.split_once(SEPARA).ok_or_else(|| tr("Scegli dischi interi oppure singoli file, non entrambi", "Choose either whole disks or single files, not both"))?;
        match per_disco.iter_mut().find(|x| x.0 == e) {
            Some(x) => x.1.push(d),
            None => per_disco.push((e, vec![d])),
        }
    }
    let mut c = Conteggio::default();
    for (e, scelti) in per_disco {
        // Se è scelta anche la cartella che lo contiene, il file non si copia due volte.
        let scelti: Vec<&str> = scelti.iter().filter(|s| !scelti.iter().any(|t| s.strip_prefix(t).is_some_and(|r| r.starts_with('/')))).copied().collect();
        Contenuto::apri(arch, indice.clone(), e)?.ripristina(&scelti, destinazione, conflitto, oss, &mut c)?;
    }
    Ok(c)
}
