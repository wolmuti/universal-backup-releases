//! File system di Windows. L'elenco delle cartelle lo legge la libreria `ntfs`; il contenuto dei file si legge qui,
//! perché servono anche i file compressi e la parte non ancora scritta dei file (che vale zero).
use super::{Finestra, Nodo, Rif, Scrivi, u16_a, u32_a, u64_a};
use crate::{Esito, archivio::danneggiato, lingua::tr};
use ntfs::attribute_value::NtfsAttributeValue;
use ntfs::structured_values::{NtfsFileAttributeFlags, NtfsFileNamespace};
use ntfs::{Ntfs, NtfsAttribute, NtfsAttributeFlags, NtfsAttributeType, NtfsReadSeek};

const COLLEGAMENTO: u32 = 0xa000_000c;
const GIUNZIONE: u32 = 0xa000_0003;
const COMPATTO: u32 = 0x8000_0017;
const DEDUPLICATO: u32 = 0x8000_0013;

pub struct Volume {
    ntfs: Ntfs,
    f: Finestra,
}

fn testo(e: ntfs::NtfsError) -> String {
    e.to_string()
}

/// Un pezzo del file: posizione nel volume (None = zeri) e lunghezza.
type Tratto = (Option<u64>, u64);

enum Dati {
    Dentro(Vec<u8>),
    Fuori { tratti: Vec<Tratto>, byte: u64, scritti: u64, unita: Option<u64> },
}

impl Volume {
    pub fn apri(mut f: Finestra) -> Esito<Self> {
        let ntfs = Ntfs::new(&mut f).map_err(testo)?;
        Ok(Self { ntfs, f })
    }

    pub fn etichetta(&mut self) -> Option<String> {
        self.ntfs.volume_name(&mut self.f)?.ok().map(|n| n.name().to_string_lossy())
    }

    pub fn figli(&mut self, record: u64) -> Esito<Vec<Nodo>> {
        let d = self.ntfs.file(&mut self.f, record).map_err(testo)?;
        let indice = d.directory_index(&mut self.f).map_err(testo)?;
        let mut voci = indice.entries();
        let mut v = Vec::new();
        while let Some(e) = voci.next(&mut self.f) {
            let e = e.map_err(testo)?;
            let Some(n) = e.key().transpose().map_err(testo)? else { continue };
            let r = e.file_reference().file_record_number();
            // Nomi brevi 8.3 e file interni del volume ($MFT, $Bitmap…).
            if n.namespace() == NtfsFileNamespace::Dos || (record == 5 && r < 24) {
                continue;
            }
            let t = n.modification_time().nt_timestamp();
            v.push(Nodo {
                nome: n.name().to_string_lossy(), cartella: n.is_directory(), byte: if n.is_directory() { 0 } else { n.data_size() },
                m: ((t / 10_000_000) as i64 - 11_644_473_600, (t % 10_000_000 * 100) as u32),
                collegamento: n.file_attributes().contains(NtfsFileAttributeFlags::REPARSE_POINT).then(String::new), modo: None, rif: Rif::Ntfs(r),
            });
        }
        // Anche i file di OneDrive e quelli compattati usano questo contrassegno: solo il tipo dice se è un collegamento.
        for n in v.iter_mut().filter(|n| n.collegamento.is_some()) {
            if let Rif::Ntfs(r) = n.rif
                && !matches!(self.contrassegno(r), Ok(Some(COLLEGAMENTO | GIUNZIONE)))
            {
                n.collegamento = None;
            }
        }
        Ok(v)
    }

    /// Tipo del "reparse point" di un file.
    fn contrassegno(&mut self, record: u64) -> Esito<Option<u32>> {
        let file = self.ntfs.file(&mut self.f, record).map_err(testo)?;
        for a in file.attributes_raw() {
            let a = a.map_err(testo)?;
            if a.ty().is_ok_and(|t| t == NtfsAttributeType::ReparsePoint) {
                let mut b = [0; 4];
                a.value(&mut self.f).map_err(testo)?.read_exact(&mut self.f, &mut b).map_err(testo)?;
                return Ok(Some(u32_a(&b, 0)));
            }
        }
        Ok(None)
    }

    fn aggiungi(f: &mut Finestra, a: &NtfsAttribute, dati: &mut Option<Dati>) -> Esito<()> {
        if a.flags().contains(NtfsAttributeFlags::ENCRYPTED) {
            return Err(tr("è cifrato da Windows (EFS)", "it is encrypted by Windows (EFS)"));
        }
        match a.value(f).map_err(testo)? {
            NtfsAttributeValue::Resident(r) => *dati = Some(Dati::Dentro(r.data().to_vec())),
            NtfsAttributeValue::NonResident(r) => {
                let nuovi = r.data_runs().map(|x| x.map(|x| (x.data_position().value().map(|p| p.get()), x.allocated_size())).map_err(testo)).collect::<Esito<Vec<Tratto>>>()?;
                match dati {
                    Some(Dati::Fuori { tratti, .. }) => tratti.extend(nuovi),
                    _ => {
                        // Campi dell'intestazione che la libreria non espone: unità di compressione e byte davvero scritti.
                        let p = a.position().value().ok_or("NTFS")?.get();
                        let mut h = [0u8; 0x40];
                        f.leggi_a(p, &mut h)?;
                        let scritti = u64_a(&h, 0x38) & 0xffff_ffff_ffff;
                        let unita = (a.flags().contains(NtfsAttributeFlags::COMPRESSED) && h[0x22] > 0).then(|| 1u64 << h[0x22].min(8));
                        *dati = Some(Dati::Fuori { tratti: nuovi, byte: a.value_length(), scritti, unita });
                    }
                }
            }
            NtfsAttributeValue::AttributeListNonResident(_) => return Err(danneggiato("NTFS")),
        }
        Ok(())
    }

    fn dati(&mut self, record: u64) -> Esito<Dati> {
        let file = self.ntfs.file(&mut self.f, record).map_err(testo)?;
        let mut dati = None;
        let mio = |a: &NtfsAttribute| a.ty().is_ok_and(|t| t == NtfsAttributeType::Data) && a.name_length() == 0;
        let mut elenco = None;
        for a in file.attributes_raw() {
            let a = a.map_err(testo)?;
            if a.ty().is_ok_and(|t| t == NtfsAttributeType::AttributeList) {
                let mut b = vec![0; a.value_length().min(1 << 24) as usize];
                a.value(&mut self.f).map_err(testo)?.read_exact(&mut self.f, &mut b).map_err(testo)?;
                elenco = Some(b);
            }
        }
        let Some(elenco) = elenco else {
            for a in file.attributes_raw() {
                let a = a.map_err(testo)?;
                if mio(&a) {
                    Self::aggiungi(&mut self.f, &a, &mut dati)?;
                }
            }
            return Ok(dati.unwrap_or(Dati::Dentro(vec![])));
        };
        // File molto frammentato: i suoi pezzi stanno in più schede, elencate in ordine.
        let mut o = 0;
        while o + 26 <= elenco.len() {
            let (tipo, lungo) = (u32_a(&elenco, o), u16_a(&elenco, o + 4) as usize);
            if lungo < 26 {
                break;
            }
            if tipo == 0x80 && elenco[o + 6] == 0 {
                let (scheda, istanza) = (u64_a(&elenco, o + 16) & 0xffff_ffff_ffff, u16_a(&elenco, o + 24));
                let altra = self.ntfs.file(&mut self.f, scheda).map_err(testo)?;
                for a in altra.attributes_raw() {
                    let a = a.map_err(testo)?;
                    if mio(&a) && a.instance() == istanza {
                        Self::aggiungi(&mut self.f, &a, &mut dati)?;
                    }
                }
            }
            o += lungo;
        }
        Ok(dati.unwrap_or(Dati::Dentro(vec![])))
    }

    pub fn leggi(&mut self, record: u64, scrivi: Scrivi) -> Esito<()> {
        let tipo = self.contrassegno(record)?;
        match tipo {
            Some(COLLEGAMENTO | GIUNZIONE) => return Err(tr("è un collegamento", "it is a link")),
            Some(COMPATTO) => return Err(tr("è un file di sistema compattato da Windows: si recupera ripristinando il disco intero", "it is a system file compacted by Windows: restore the whole disk to recover it")),
            Some(DEDUPLICATO) => return Err(tr("è deduplicato da Windows Server: si recupera ripristinando il disco intero", "it is deduplicated by Windows Server: restore the whole disk to recover it")),
            _ => {}
        }
        match self.dati(record)? {
            Dati::Dentro(b) => scrivi(&b),
            // OneDrive e simili: sul disco c'era solo il segnaposto.
            Dati::Fuori { tratti, byte, .. } if byte > 0 && tipo.is_some_and(|t| t & 0xffff_0fff == 0x9000_001a) && tratti.iter().all(|t| t.0.is_none()) => {
                Err(tr("era solo nel cloud, non sul disco", "it was only in the cloud, not on the disk"))
            }
            Dati::Fuori { tratti, byte, scritti, unita: None } => self.semplice(&tratti, byte, scritti, scrivi),
            Dati::Fuori { tratti, byte, scritti, unita: Some(u) } => {
                let u = u * self.ntfs.cluster_size() as u64;
                self.compresso(tratti, byte, scritti, u, scrivi)
            }
        }
    }

    /// Cambia alcuni byte di un file senza toccare nient'altro: (posizione nel file, nuovi byte).
    pub fn riscrivi(&mut self, record: u64, modifiche: &[(u64, Vec<u8>)]) -> Esito<()> {
        let Dati::Fuori { tratti, scritti, unita: None, .. } = self.dati(record)? else { return Err(danneggiato("NTFS")) };
        for (da, b) in modifiche {
            if da + b.len() as u64 > scritti {
                return Err(danneggiato("NTFS"));
            }
            let mut inizio = 0;
            for (dove, lungo) in &tratti {
                let (a, z) = ((*da).max(inizio), (da + b.len() as u64).min(inizio + lungo));
                if a < z {
                    let p = dove.ok_or_else(|| danneggiato("NTFS"))? + a - inizio;
                    self.f.scrivi_a(p, &b[(a - da) as usize..(z - da) as usize])?;
                }
                inizio += lungo;
            }
        }
        Ok(())
    }

    fn semplice(&mut self, tratti: &[Tratto], byte: u64, scritti: u64, scrivi: Scrivi) -> Esito<()> {
        let mut b = vec![0u8; 1 << 20];
        let mut pos = 0;
        for (dove, lungo) in tratti.iter().copied().chain([(None, u64::MAX)]) {
            let mut fatto = 0;
            while fatto < lungo && pos < byte {
                // Oltre la parte scritta il disco contiene ancora vecchi dati: il file vale zero.
                let dove = dove.filter(|_| pos < scritti);
                let limite = if dove.is_some() { scritti } else { byte };
                let n = (lungo - fatto).min(limite.min(byte) - pos).min(b.len() as u64) as usize;
                match dove {
                    Some(p) => self.f.leggi_a(p + fatto, &mut b[..n])?,
                    None => b[..n].fill(0),
                }
                scrivi(&b[..n])?;
                pos += n as u64;
                fatto += n as u64;
            }
        }
        Ok(())
    }

    fn compresso(&mut self, tratti: Vec<Tratto>, byte: u64, scritti: u64, unita: u64, scrivi: Scrivi) -> Esito<()> {
        let mut coda = std::collections::VecDeque::from(tratti);
        let mut pos = 0;
        while pos < byte {
            let mut pieni = Vec::new();
            let mut manca = unita;
            while manca > 0 {
                let Some((dove, lungo)) = coda.pop_front() else { break };
                let n = lungo.min(manca);
                if let Some(p) = dove {
                    let da = pieni.len();
                    pieni.resize(da + n as usize, 0);
                    self.f.leggi_a(p, &mut pieni[da..])?;
                }
                if n < lungo {
                    coda.push_front((dove.map(|p| p + n), lungo - n));
                }
                manca -= n;
            }
            let mut b = match pieni.len() as u64 {
                0 => vec![0; unita as usize],
                n if n >= unita => pieni,
                _ => espandi(&pieni, unita as usize)?,
            };
            b.resize(unita as usize, 0);
            if scritti < pos + unita {
                b[scritti.saturating_sub(pos) as usize..].fill(0);
            }
            scrivi(&b[..unita.min(byte - pos) as usize])?;
            pos += unita;
        }
        Ok(())
    }
}

/// Decompressione LZNT1.
fn espandi(b: &[u8], massimo: usize) -> Esito<Vec<u8>> {
    let rotto = || danneggiato("NTFS");
    let mut out = Vec::with_capacity(massimo);
    let mut i = 0;
    while i + 2 <= b.len() && out.len() < massimo {
        let h = u16_a(b, i);
        if h == 0 {
            break;
        }
        i += 2;
        let c = b.get(i..i + (h & 0xfff) as usize + 1).ok_or_else(rotto)?;
        i += c.len();
        let inizio = out.len();
        if h & 0x8000 == 0 {
            out.extend_from_slice(c);
        } else {
            let mut j = 0;
            while j < c.len() {
                let segni = c[j];
                j += 1;
                for bit in 0..8 {
                    if j >= c.len() {
                        break;
                    }
                    if segni & (1 << bit) == 0 {
                        out.push(c[j]);
                        j += 1;
                        continue;
                    }
                    let x = u16_a(c.get(j..j + 2).ok_or_else(rotto)?, 0) as usize;
                    j += 2;
                    let fatti = out.len() - inizio;
                    // Più dati ci sono già nel pezzo, più bit servono per la distanza.
                    let mut sposta = 12;
                    while sposta > 4 && (1usize << (16 - sposta)) < fatti {
                        sposta -= 1;
                    }
                    let (indietro, lungo) = ((x >> sposta) + 1, (x & ((1 << sposta) - 1)) + 3);
                    if indietro > fatti || fatti + lungo > 4096 {
                        return Err(rotto());
                    }
                    for _ in 0..lungo {
                        out.push(out[out.len() - indietro]);
                    }
                }
            }
        }
        // Ogni pezzo vale 4096 byte, tranne l'ultimo.
        if i + 2 <= b.len() && u16_a(b, i) != 0 {
            out.resize(inizio + 4096, 0);
        }
    }
    Ok(out)
}
