//! Copia diretta di un disco su un altro, anche di dimensione diversa, con rilettura di controllo.
use crate::{ANNULLATO, Esito, Osservatore, archivio::BLOCCO, contenuto::avvio, immagine::*, lingua::tr, ripristino::Conteggio};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

pub struct Opzioni {
    /// La copia si avvierà da una porta USB.
    pub usb: bool,
    /// Rilegge la copia e la confronta con l'originale.
    pub verifica: bool,
    /// Svuota la memoria del sistema, perché la rilettura arrivi davvero dal disco.
    pub svuota: fn(&File),
}

fn u32_a(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_a(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}
fn metti(b: &mut [u8], o: usize, n: u64) {
    b[o..o + 8].copy_from_slice(&n.to_le_bytes());
}

/// Ricalcola le impronte di un'intestazione GPT.
pub(crate) fn firma_gpt(testa: &mut [u8], voci: &[u8]) {
    let lunga = (u32_a(testa, 12) as usize).clamp(92, testa.len());
    testa[88..92].copy_from_slice(&crc32fast::hash(voci).to_le_bytes());
    testa[16..20].fill(0);
    let c = crc32fast::hash(&testa[..lunga]);
    testa[16..20].copy_from_slice(&c.to_le_bytes());
}

struct Gpt {
    settore: u64,
    /// Posizione e lunghezza delle voci nel primo blocco del disco.
    voci: std::ops::Range<usize>,
}

/// Fin dove arrivano i dati del disco (in byte) e la sua tabella GPT, se c'è. `b` è il primo blocco.
fn confini(b: &[u8], byte: u64) -> (u64, Option<Gpt>) {
    for s in [512usize, 4096] {
        let Some(h) = b.get(s..s + 92).filter(|h| &h[..8] == b"EFI PART") else { continue };
        let (da, quante, lunga) = (u64_a(h, 72).saturating_mul(s as u64), u32_a(h, 80) as usize, u32_a(h, 84) as usize);
        let fine = (da as usize).saturating_add(quante.saturating_mul(lunga));
        let mut somma = b[s..s + (u32_a(h, 12) as usize).clamp(92, s)].to_vec();
        somma[16..20].fill(0);
        if lunga < 128 || fine > b.len() || crc32fast::hash(&somma) != u32_a(h, 16) {
            continue;
        }
        let ultimo = b[da as usize..fine].chunks_exact(lunga).filter(|v| v[..16] != [0; 16]).map(|v| (u64_a(v, 40) + 1).saturating_mul(s as u64)).max().unwrap_or(0);
        return (ultimo.max(fine as u64).min(byte), Some(Gpt { settore: s as u64, voci: da as usize..fine }));
    }
    // Un disco senza tabella ha comunque la stessa firma in fondo al primo settore: si riconosce perché le voci non hanno senso.
    let voci: Vec<(u8, u8, u64, u64)> = if b.len() >= 512 && b[510..512] == [0x55, 0xaa] {
        b[446..510].chunks_exact(16).map(|e| (e[0], e[4], u32_a(e, 8) as u64 * 512, u32_a(e, 12) as u64 * 512)).filter(|e| e.1 != 0).collect()
    } else {
        vec![]
    };
    // Dischi dinamici (0x42): la loro descrizione è in fondo al disco. 0xEE senza una GPT valida: non si sa dove finiscono i dati.
    let ok = !voci.is_empty() && voci.iter().all(|(stato, tipo, da, n)| stato & 0x7f == 0 && ![0x42, 0xee].contains(tipo) && *da > 0 && *n > 0 && da + n <= byte);
    (if ok { voci.iter().map(|v| v.2 + v.3).max().unwrap() } else { byte }, None)
}

/// Adatta la tabella GPT alla dimensione del nuovo disco: la seconda copia va in fondo. Restituisce la coda da scrivere e la sua posizione.
fn adatta_gpt(b: &mut [u8], g: &Gpt, spazio: u64) -> (u64, Vec<u8>) {
    let s = g.settore;
    let voci = b[g.voci.clone()].to_vec();
    let settori_voci = (voci.len() as u64).div_ceil(s);
    let ultimo = spazio / s - 1;
    let mut testa = b[s as usize..2 * s as usize].to_vec();
    metti(&mut testa, 24, 1);
    metti(&mut testa, 32, ultimo);
    metti(&mut testa, 48, ultimo - settori_voci - 1);
    firma_gpt(&mut testa, &voci);
    b[s as usize..2 * s as usize].copy_from_slice(&testa);
    // Una sola voce di protezione, estesa a tutto il disco.
    if b[450] == 0xee && b[462..510] == [0; 48] {
        b[458..462].copy_from_slice(&(ultimo.min(u32::MAX as u64) as u32).to_le_bytes());
    }
    metti(&mut testa, 24, ultimo);
    metti(&mut testa, 32, 1);
    metti(&mut testa, 72, ultimo - settori_voci);
    firma_gpt(&mut testa, &voci);
    let mut coda = voci;
    coda.resize((settori_voci * s) as usize, 0);
    coda.extend(testa);
    ((ultimo - settori_voci) * s, coda)
}

/// Spazio che serve sul nuovo disco, in byte.
fn necessario(fine: u64, gpt: &Option<Gpt>) -> u64 {
    gpt.as_ref().map_or(fine, |g| fine + (g.voci.len() as u64).next_multiple_of(g.settore) + g.settore)
}

/// Copia `da` sul disco `f` (aperto in lettura e scrittura, grande `spazio`), cancellandone il contenuto, e lo rende avviabile.
pub fn clona(da: &Immagine, mut f: File, spazio: u64, o: &Opzioni, oss: &dyn Osservatore) -> Esito<Conteggio> {
    let errore = |e: std::io::Error| e.to_string();
    let mut lettore = LettoreDisco::apri(da)?;
    let mut buf = vec![0u8; BLOCCO];
    let n = lettore.leggi(&mut buf).map_err(errore)?;
    let mut primo = buf[..n].to_vec();
    let (fine, gpt) = confini(&primo, da.byte);
    if necessario(fine, &gpt) > spazio {
        let gb = |b: u64| format!("{:.1} GB", b as f64 / 1e9);
        return Err(tr(&format!("Il disco di destinazione è troppo piccolo: servono {}, ne ha {}", gb(necessario(fine, &gpt)), gb(spazio)), &format!("The target disk is too small: {} are needed, it has {}", gb(necessario(fine, &gpt)), gb(spazio))));
    }
    oss.fase("copia", 0, fine);
    let coda = gpt.as_ref().map(|g| adatta_gpt(&mut primo, g, spazio));
    primo.truncate(fine.min(primo.len() as u64) as usize);
    // Il primo blocco (tabella delle partizioni, avvio) va per ultimo: se ci si ferma a metà il disco non sembra valido.
    f.rewind().map_err(errore)?;
    f.write_all(&vec![0; primo.len()]).map_err(errore)?;
    let mut impronte = vec![blake3::hash(&primo)];
    let mut pos = primo.len() as u64;
    while pos < fine {
        if oss.annullato() {
            return Err(ANNULLATO.into());
        }
        let n = lettore.leggi(&mut buf).map_err(errore)?.min((fine - pos) as usize);
        if n == 0 {
            return Err(tr("Il disco da clonare si è interrotto prima della fine", "The source disk ended early"));
        }
        // I settori non si scrivono a metà: le partizioni finiscono sempre su un settore intero.
        f.write_all(&buf[..n]).map_err(|e| tr(&format!("Il disco di destinazione non accetta i dati: {e}"), &format!("The target disk does not accept the data: {e}")))?;
        if o.verifica {
            impronte.push(blake3::hash(&buf[..n]));
        }
        pos += n as u64;
        oss.avanza("", 0, pos);
    }
    if let Some((dove, coda)) = &coda {
        f.seek(SeekFrom::Start(*dove)).and_then(|_| f.write_all(coda)).map_err(errore)?;
    }
    f.rewind().and_then(|_| f.write_all(&primo)).and_then(|_| f.sync_all()).map_err(errore)?;

    let mut avvisi = vec![];
    if lettore.illeggibili > 0 {
        let kb = lettore.illeggibili.div_ceil(1024);
        avvisi.push(tr(&format!("Il disco originale ha {kb} KB illeggibili, sostituiti con zeri: alcuni file della copia possono essere danneggiati"), &format!("The source disk has {kb} KB that cannot be read, replaced with zeros: some files in the copy may be damaged")));
    }
    if o.verifica {
        oss.fase("verifica", 0, fine);
        (o.svuota)(&f);
        f.rewind().map_err(errore)?;
        let mut pos = 0;
        for h in &impronte {
            if oss.annullato() {
                return Err(ANNULLATO.into());
            }
            let n = (fine - pos).min(BLOCCO as u64) as usize;
            f.read_exact(&mut buf[..n]).map_err(errore)?;
            if blake3::hash(&buf[..n]) != *h {
                return Err(tr("La copia non corrisponde all'originale: il disco di destinazione è difettoso o ha una capacità falsa. Non usarlo", "The copy does not match the original: the target disk is faulty or has a fake capacity. Do not use it"));
            }
            pos += n as u64;
            oss.avanza("", 0, pos);
        }
    }
    oss.fase("avvio", 0, 0);
    match avvio::prepara(f.try_clone().map_err(errore)?, spazio, o.usb) {
        Ok(p) => avvisi.extend(p.avvisi),
        Err(e) => avvisi.push(tr(&format!("I dati sono stati copiati, ma non sono riuscito a preparare l'avvio: {e}"), &format!("The data was copied, but preparing the startup failed: {e}"))),
    }
    f.sync_all().map_err(errore)?;
    Ok(Conteggio { file: 1, byte: fine, avvisi })
}
