//! exFAT, usato da chiavette e dischi esterni.
use super::{Finestra, Nodo, Rif, Scrivi, data_locale, u16_a, u32_a, u64_a};
use crate::{Esito, archivio::danneggiato};

pub struct Volume {
    f: Finestra,
    fat: u64,
    dati: u64,
    cluster: u64,
    quanti: u32,
    radice: u32,
}

/// Una cartella non supera i 256 MB: oltre, la catena è rovinata.
const MASSIMO_CARTELLA: u64 = 256 * 1024 * 1024;

impl Volume {
    pub fn apri(mut f: Finestra) -> Esito<Self> {
        let mut b = [0; 512];
        f.leggi_a(0, &mut b)?;
        let (s, c) = (b[108] as u32, b[109] as u32);
        if !(9..=12).contains(&s) || s + c > 25 {
            return Err(danneggiato("exFAT"));
        }
        Ok(Self { fat: (u32_a(&b, 80) as u64) << s, dati: (u32_a(&b, 88) as u64) << s, cluster: 1 << (s + c), quanti: u32_a(&b, 92), radice: u32_a(&b, 96), f })
    }

    pub fn radice(&self) -> Rif {
        Rif::Exfat { cluster: self.radice, contiguo: false, valido: u64::MAX }
    }

    fn prossimo(&mut self, c: u32) -> Esito<Option<u32>> {
        let mut b = [0; 4];
        self.f.leggi_a(self.fat + c as u64 * 4, &mut b)?;
        Ok(Some(u32::from_le_bytes(b)).filter(|n| *n >= 2 && *n - 2 < self.quanti))
    }

    /// Legge `byte` byte (o fino alla fine della catena).
    fn catena(&mut self, primo: u32, contiguo: bool, byte: u64, usa: Scrivi) -> Esito<u64> {
        let (mut c, mut fatti) = (primo, 0);
        while fatti < byte && c >= 2 && c - 2 < self.quanti {
            let n = (byte - fatti).min(self.cluster);
            let mut b = vec![0; n as usize];
            self.f.leggi_a(self.dati + (c - 2) as u64 * self.cluster, &mut b)?;
            usa(&b)?;
            fatti += n;
            if fatti < byte {
                match if contiguo { Some(c + 1) } else { self.prossimo(c)? } {
                    Some(x) => c = x,
                    None => break,
                }
            }
        }
        Ok(fatti)
    }

    fn voci(&mut self, r: &Rif) -> Esito<Vec<u8>> {
        let Rif::Exfat { cluster, contiguo, valido } = r else { return Err(danneggiato("exFAT")) };
        let mut b = Vec::new();
        self.catena(*cluster, *contiguo, (*valido).min(MASSIMO_CARTELLA), &mut |x| {
            b.extend_from_slice(x);
            Ok(())
        })?;
        Ok(b)
    }

    pub fn etichetta(&mut self) -> Option<String> {
        let b = self.voci(&self.radice()).ok()?;
        let e = b.chunks_exact(32).take_while(|e| e[0] != 0).find(|e| e[0] == 0x83)?;
        Some(testo(&e[2..2 + 2 * (e[1] as usize).min(11)]))
    }

    pub fn figli(&mut self, r: &Rif) -> Esito<Vec<Nodo>> {
        let b = self.voci(r)?;
        let e: Vec<&[u8]> = b.chunks_exact(32).take_while(|e| e[0] != 0).collect();
        let mut v = Vec::new();
        let mut i = 0;
        while i < e.len() {
            let x = e[i];
            let Some(altri) = (x[0] == 0x85).then(|| e.get(i + 1..i + 1 + x[1] as usize)).flatten() else {
                i += 1;
                continue;
            };
            i += 1 + altri.len();
            let Some((flusso, nomi)) = altri.split_first().filter(|(f, _)| f[0] == 0xc0) else { continue };
            let mut nome: Vec<u8> = nomi.iter().filter(|n| n[0] == 0xc1).flat_map(|n| n[2..32].to_vec()).collect();
            nome.truncate(flusso[3] as usize * 2);
            let (d, cartella) = (u32_a(x, 12), u16_a(x, 4) & 0x10 != 0);
            let mut m = data_locale(1980 + (d >> 25) as i32, d >> 21 & 15, d >> 16 & 31, d >> 11 & 31, d >> 5 & 63, (d & 31) * 2);
            // Fuso orario in quarti d'ora, se indicato.
            if x[23] & 0x80 != 0 {
                let quarti = ((x[23] << 1) as i8 >> 1) as i64;
                if let Some(t) = chrono::NaiveDate::from_ymd_opt(1980 + (d >> 25) as i32, d >> 21 & 15, d >> 16 & 31).and_then(|g| g.and_hms_opt(d >> 11 & 31, d >> 5 & 63, (d & 31) * 2)) {
                    m = (t.and_utc().timestamp() - quarti * 900, 0);
                }
            }
            let byte = u64_a(flusso, 24);
            v.push(Nodo {
                nome: testo(&nome), cartella, byte: if cartella { 0 } else { byte }, m, collegamento: None, modo: None,
                rif: Rif::Exfat { cluster: u32_a(flusso, 20), contiguo: flusso[1] & 2 != 0, valido: if cartella { byte } else { u64_a(flusso, 8).min(byte) } },
            });
        }
        Ok(v)
    }

    pub fn leggi(&mut self, r: &Rif, byte: u64, scrivi: Scrivi) -> Esito<()> {
        let Rif::Exfat { cluster, contiguo, valido } = r else { return Err(danneggiato("exFAT")) };
        if self.catena(*cluster, *contiguo, *valido, scrivi)? < *valido {
            return Err(danneggiato("exFAT"));
        }
        // Spazio riservato ma mai scritto.
        let mut manca = byte - valido;
        while manca > 0 {
            let n = manca.min(1 << 20);
            scrivi(&vec![0; n as usize])?;
            manca -= n;
        }
        Ok(())
    }
}

fn testo(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.chunks_exact(2).map(|x| u16_a(x, 0)).collect::<Vec<_>>())
}
