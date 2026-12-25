//! Lettura di dischi e partizioni interi, anche combinando il disco con le copie shadow dei suoi volumi.
use crate::{Esito, archivio::*, lingua::tr, scansione::Trovato};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Seek, SeekFrom};
use std::path::PathBuf;

/// Un volume del disco da leggere altrove (la sua copia shadow). `inizio` è relativo all'immagine.
pub struct Tratto {
    pub inizio: u64,
    pub byte: u64,
    pub da: PathBuf,
}

pub struct Immagine {
    /// Identifica l'immagine nel backup, es. "/dev/sda".
    pub percorso: String,
    pub nome: String,
    /// È una singola partizione.
    pub parte: bool,
    pub byte: u64,
    /// Dispositivo da leggere e posizione in cui comincia l'immagine.
    pub da: PathBuf,
    pub inizio: u64,
    pub tratti: Vec<Tratto>,
}

/// Blocchi da 4 MB illeggibili di fila oltre i quali il disco si considera scollegato.
const MASSIMO_DI_FILA: u32 = 8;
/// La copia shadow può finire poco prima della partizione: solo questa coda si legge dal disco.
const CODA: u64 = 1024 * 1024;

impl Immagine {
    pub(crate) fn trovato(&self) -> Trovato {
        let d = Some(Box::new(DatiDisco { nome: self.nome.clone(), parte: self.parte }));
        let m = (chrono::Local::now().timestamp(), 0);
        Trovato { elemento: Elemento { p: self.percorso.clone(), t: Genere::Disco, s: self.byte, m, modo: None, prop: None, l: None, d, c: vec![] }, leggi_da: self.da.clone() }
    }
}

impl Elemento {
    pub fn nome_disco(&self) -> &str {
        self.d.as_ref().map_or(&self.p, |d| &d.nome)
    }
}

pub(crate) struct LettoreDisco {
    disco: File,
    inizio: u64,
    byte: u64,
    /// (inizio, fine, volume), in ordine.
    tratti: Vec<(u64, u64, File)>,
    pos: u64,
    di_fila: u32,
    /// Byte che il disco non è riuscito a leggere, sostituiti con zeri.
    pub illeggibili: u64,
}

fn leggi_a(f: &mut File, da: u64, b: &mut [u8]) -> Result<usize> {
    f.seek(SeekFrom::Start(da))?;
    let mut n = 0;
    while n < b.len() {
        match f.read(&mut b[n..]) {
            Ok(0) => break,
            Ok(x) => n += x,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}

impl LettoreDisco {
    pub fn apri(i: &Immagine) -> Esito<Self> {
        let apri = |p: &PathBuf| File::open(p).map_err(|e| {
            let admin = if e.kind() == ErrorKind::PermissionDenied { tr(". Servono i permessi di amministratore", ". Administrator rights are required") } else { String::new() };
            tr(&format!("Non riesco a leggere {}: {e}{admin}", i.nome), &format!("Cannot read {}: {e}{admin}", i.nome))
        });
        let mut tratti = i.tratti.iter().map(|t| Ok((t.inizio, t.inizio + t.byte, apri(&t.da)?))).collect::<Esito<Vec<_>>>()?;
        tratti.sort_by_key(|t| t.0);
        Ok(Self { disco: apri(&i.da)?, inizio: i.inizio, byte: i.byte, tratti, pos: 0, di_fila: 0, illeggibili: 0 })
    }

    /// Riempie il buffer con i prossimi byte; 0 alla fine.
    pub fn leggi(&mut self, buf: &mut [u8]) -> Result<usize> {
        let n = (self.byte - self.pos).min(buf.len() as u64) as usize;
        let mut fatto = 0;
        while fatto < n {
            let qui = self.pos + fatto as u64;
            let resto = (n - fatto) as u64;
            // Il tratto in cui siamo, oppure il disco fino all'inizio del prossimo.
            let i = self.tratti.iter().position(|t| t.1 > qui);
            match i.map(|i| &mut self.tratti[i]).filter(|t| t.0 <= qui) {
                Some((da, a, f)) => {
                    let quanti = (*a - qui).min(resto) as usize;
                    let (da, a) = (*da, *a);
                    let b = &mut buf[fatto..fatto + quanti];
                    let letti = match leggi_a(f, qui - da, b) {
                        Ok(x) => x,
                        // In fondo al volume alcuni sistemi danno errore invece di leggere meno.
                        Err(_) if a - qui <= CODA + quanti as u64 => leggi_fin_dove_si_puo(f, qui - da, b),
                        Err(e) => return Err(e),
                    };
                    if letti < quanti {
                        if a - (qui + letti as u64) > CODA {
                            return Err(Error::new(ErrorKind::UnexpectedEof, tr("la copia shadow si è interrotta", "the shadow copy was interrupted")));
                        }
                        self.dal_disco(qui + letti as u64, &mut buf[fatto + letti..fatto + quanti])?;
                    }
                    fatto += quanti;
                }
                None => {
                    let fine = i.map_or(resto, |i| (self.tratti[i].0 - qui).min(resto)) as usize;
                    self.dal_disco(qui, &mut buf[fatto..fatto + fine])?;
                    fatto += fine;
                }
            }
        }
        self.pos += n as u64;
        Ok(n)
    }

    fn dal_disco(&mut self, da: u64, b: &mut [u8]) -> Result<()> {
        let rotti = a_pezzi(&mut self.disco, self.inizio + da, b)?;
        self.illeggibili += rotti;
        self.di_fila = if rotti == b.len() as u64 { self.di_fila + 1 } else { 0 };
        if self.di_fila > MASSIMO_DI_FILA {
            return Err(Error::other(tr("il disco non risponde più", "the disk stopped responding")));
        }
        Ok(())
    }
}

/// Legge settore per settore finché ci riesce.
fn leggi_fin_dove_si_puo(f: &mut File, da: u64, b: &mut [u8]) -> usize {
    let mut n = 0;
    while n < b.len() {
        let fine = (n + 4096).min(b.len());
        match leggi_a(f, da + n as u64, &mut b[n..fine]) {
            Ok(x) if x == fine - n => n = fine,
            _ => break,
        }
    }
    n
}

/// Attorno a un settore guasto legge pezzi sempre più piccoli e mette zeri solo dove serve. Restituisce i byte persi.
fn a_pezzi(f: &mut File, da: u64, b: &mut [u8]) -> Result<u64> {
    match leggi_a(f, da, b) {
        Ok(n) if n == b.len() => return Ok(0),
        Ok(_) => return Err(Error::new(ErrorKind::UnexpectedEof, tr("il disco è più piccolo del previsto", "the disk is smaller than expected"))),
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err(e),
        Err(_) if b.len() <= 4096 => {
            b.fill(0);
            return Ok(b.len() as u64);
        }
        Err(_) => {}
    }
    let passo = (b.len() / 16).next_multiple_of(4096);
    b.chunks_mut(passo).enumerate().map(|(i, c)| a_pezzi(f, da + (i * passo) as u64, c)).sum()
}
