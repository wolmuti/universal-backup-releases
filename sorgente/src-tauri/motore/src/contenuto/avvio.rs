//! Rende avviabile un disco appena clonato, scrivendo direttamente sul disco: nessun volume viene montato e
//! ogni modifica cambia pochi byte sul posto, senza spostare nulla.
//!
//! - Identificativi nuovi: con l'originale collegato, Windows non mette fuori linea la copia e non confonde i due dischi.
//!   Gli stessi identificativi stanno nella configurazione di avvio (BCD) e in `MountedDevices` del registro.
//! - Avvio da USB: Windows deve caricare i driver USB prima di leggere il disco (`BootDriverFlags`).
//! - UEFI: da un disco esterno parte solo `\EFI\BOOT\BOOTX64.EFI`.
use super::*;
use std::fs::File;

/// Pezzi letti e scritti: multipli di qualsiasi settore, come vuole Windows.
const PASSO: u64 = 64 * 1024;
/// Partizione riservata di Windows: è vuota.
const RISERVATA: [u8; 16] = [0x16, 0xe3, 0xc9, 0xe3, 0x5c, 0x0b, 0xb8, 0x4d, 0x81, 0x7d, 0xf9, 0x2d, 0xf0, 0x02, 0x15, 0xae];
/// Driver USB all'avvio (0x4) e driver dei controller USB 3 (0x10).
const AVVIO_USB: u32 = 0x14;

struct DiscoVero {
    f: File,
    byte: u64,
    recenti: VecDeque<(u64, Vec<u8>)>,
}

impl DiscoVero {
    fn pezzo(&mut self, n: u64) -> std::io::Result<&mut Vec<u8>> {
        if let Some(p) = self.recenti.iter().position(|(k, _)| *k == n) {
            let x = self.recenti.remove(p).unwrap();
            self.recenti.push_front(x);
        } else {
            let mut b = vec![0; PASSO.min(self.byte - n * PASSO) as usize];
            self.f.seek(SeekFrom::Start(n * PASSO))?;
            self.f.read_exact(&mut b)?;
            self.recenti.push_front((n, b));
            self.recenti.truncate(512);
        }
        Ok(&mut self.recenti[0].1)
    }
}

impl Base for DiscoVero {
    fn byte(&self) -> u64 {
        self.byte
    }
    fn leggi(&mut self, da: u64, b: &mut [u8]) -> std::io::Result<usize> {
        let p = &self.pezzo(da / PASSO)?[(da % PASSO) as usize..];
        let n = p.len().min(b.len());
        b[..n].copy_from_slice(&p[..n]);
        Ok(n)
    }
    fn scrivi(&mut self, mut da: u64, mut b: &[u8]) -> std::io::Result<()> {
        if da + b.len() as u64 > self.byte {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        while !b.is_empty() {
            let (n, o) = (da / PASSO, (da % PASSO) as usize);
            let p = self.pezzo(n)?;
            let quanti = b.len().min(p.len() - o);
            p[o..o + quanti].copy_from_slice(&b[..quanti]);
            // Si riscrivono solo i settori toccati.
            let (a, z) = (o / 4096 * 4096, (o + quanti).next_multiple_of(4096).min(p.len()));
            let settori = p[a..z].to_vec();
            self.f.seek(SeekFrom::Start(n * PASSO + a as u64))?;
            self.f.write_all(&settori)?;
            (da, b) = (da + quanti as u64, &b[quanti..]);
        }
        Ok(())
    }
}

/// Un file aperto dentro il disco: letto per intero e modificato sul posto.
struct Aperto {
    parte: usize,
    nodo: Nodo,
    b: Vec<u8>,
}

struct Disco {
    nucleo: Arc<Mutex<dyn Base>>,
    parti: Vec<Parte>,
}

impl Disco {
    fn volume(&self, n: usize) -> Esito<Volume> {
        let p = &self.parti[n];
        Volume::apri(p.tipo, Finestra { nucleo: self.nucleo.clone(), inizio: p.inizio, byte: p.byte, pos: 0 })
    }

    fn cerca(&self, v: &mut Volume, percorso: &str) -> Option<Nodo> {
        let mut qui = v.radice();
        for n in percorso.split('/') {
            qui = v.figli(&qui).ok()?.into_iter().find(|x| x.nome.eq_ignore_ascii_case(n))?;
        }
        Some(qui)
    }

    fn apri(&self, parte: usize, percorso: &str) -> Option<Aperto> {
        let mut v = self.volume(parte).ok()?;
        let nodo = self.cerca(&mut v, percorso).filter(|n| !n.cartella && n.byte < 1 << 30)?;
        let mut b = Vec::with_capacity(nodo.byte as usize);
        v.leggi(&nodo, &mut |x| { b.extend_from_slice(x); Ok(()) }).ok()?;
        (!b.is_empty()).then_some(Aperto { parte, nodo, b })
    }

    fn salva(&self, a: &Aperto, modifiche: &[(u64, Vec<u8>)]) -> Esito<()> {
        if modifiche.is_empty() {
            return Ok(());
        }
        match (self.volume(a.parte)?, &a.nodo.rif) {
            (Volume::Ntfs(mut v), Rif::Ntfs(r)) => v.riscrivi(*r, modifiche),
            (Volume::Fat(v), Rif::Percorso(p)) => {
                let mut f = v.root_dir().open_file(p).map_err(|e| e.to_string())?;
                for (da, b) in modifiche {
                    f.seek(SeekFrom::Start(*da)).and_then(|_| f.write_all(b)).map_err(|e| e.to_string())?;
                }
                f.flush().map_err(|e| e.to_string())
            }
            _ => Err(danneggiato(&a.nodo.nome)),
        }
    }
}

// ---- registro di Windows ----

/// Lettura minima di un file del registro: basta a trovare un valore numerico.
struct Registro<'a>(&'a [u8]);

impl Registro<'_> {
    fn cella(&self, o: u32) -> Option<&[u8]> {
        self.0.get(0x1000 + o as usize + 4..)
    }
    fn testo(b: &[u8], ascii: bool) -> String {
        if ascii { b.iter().map(|c| *c as char).collect() } else { String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16_a(c, 0)).collect::<Vec<_>>()) }
    }
    fn chiave(&self, o: u32) -> Option<&[u8]> {
        self.cella(o).filter(|c| c.len() > 0x4c && &c[..2] == b"nk")
    }
    fn elenco(&self, o: u32, out: &mut Vec<u32>, livello: u8) -> Option<()> {
        let c = self.cella(o).filter(|c| c.len() > 4 && livello < 3)?;
        let (tipo, n) = (&c[..2], u16_a(c, 2) as usize);
        let passo = if tipo == b"lf" || tipo == b"lh" { 8 } else { 4 };
        for i in 0..n {
            let x = u32_a(c.get(4 + i * passo..8 + i * passo)?, 0);
            if tipo == b"ri" { self.elenco(x, out, livello + 1)? } else { out.push(x) }
        }
        Some(())
    }
    /// Sottochiavi: (nome, posizione).
    fn figlie(&self, o: u32) -> Vec<(String, u32)> {
        let mut v = vec![];
        if let Some(k) = self.chiave(o).filter(|k| u32_a(k, 0x14) > 0) {
            self.elenco(u32_a(k, 0x1c), &mut v, 0);
        }
        v.into_iter().filter_map(|x| {
            let k = self.chiave(x)?;
            Some((Self::testo(k.get(0x4c..0x4c + u16_a(k, 0x48) as usize)?, u16_a(k, 2) & 0x20 != 0), x))
        }).collect()
    }
    /// Posizione nel file di un valore DWORD.
    fn numero(&self, chiave: u32, nome: &str) -> Option<u64> {
        let k = self.chiave(chiave)?;
        let valori = self.cella(u32_a(k, 0x28)).filter(|_| u32_a(k, 0x24) > 0)?;
        (0..u32_a(k, 0x24) as usize).find_map(|i| {
            let o = u32_a(valori.get(i * 4..i * 4 + 4)?, 0);
            let v = self.cella(o).filter(|v| v.len() > 0x14 && &v[..2] == b"vk")?;
            let mio = Self::testo(v.get(0x14..0x14 + u16_a(v, 2) as usize)?, u16_a(v, 0x10) & 1 != 0).eq_ignore_ascii_case(nome);
            (mio && u32_a(v, 4) == 0x8000_0004 && u32_a(v, 0xc) == 4).then_some(0x1000 + o as u64 + 4 + 8)
        })
    }
    /// Dove si trovano i `BootDriverFlags` di ogni computer su cui questo Windows è partito.
    fn avvio_usb(&self) -> Vec<u64> {
        if self.0.len() < 0x1000 || &self.0[..4] != b"regf" {
            return vec![];
        }
        let figlia = |o, nome: &str| self.figlie(o).into_iter().find(|(n, _)| n.eq_ignore_ascii_case(nome)).map(|x| x.1);
        let Some(h) = figlia(u32_a(self.0, 0x24), "HardwareConfig") else { return vec![] };
        self.figlie(h).into_iter().filter_map(|(_, o)| self.numero(o, "BootDriverFlags")).collect()
    }
}

/// Impronta usata da Windows nei registri delle transazioni (Marvin32).
fn marvin(b: &[u8]) -> u64 {
    let (mut lo, mut hi) = (0x7a4e_55c5u32, 0x82ef_4d88u32);
    let mut giro = |x: u32| {
        lo = lo.wrapping_add(x);
        hi ^= lo;
        lo = lo.rotate_left(20).wrapping_add(hi);
        hi = hi.rotate_left(9) ^ lo;
        lo = lo.rotate_left(27).wrapping_add(hi);
        hi = hi.rotate_left(19);
        (lo, hi)
    };
    let pezzi = b.chunks_exact(4);
    let mut coda = [0u8; 4];
    let resto = pezzi.remainder();
    coda[..resto.len()].copy_from_slice(resto);
    coda[resto.len()] = 0x80;
    pezzi.for_each(|p| { giro(u32_a(p, 0)); });
    giro(u32::from_le_bytes(coda));
    let (lo, hi) = giro(0);
    lo as u64 | (hi as u64) << 32
}

type Coppie = [(Vec<u8>, Vec<u8>)];

/// Sostituisce ogni testo con un altro della stessa lunghezza e restituisce le modifiche.
fn sostituzioni(b: &[u8], coppie: &Coppie) -> Vec<(u64, Vec<u8>)> {
    let mut v = vec![];
    for (vecchio, nuovo) in coppie {
        let primo = vecchio[0];
        for i in 0..b.len().saturating_sub(vecchio.len() - 1) {
            if b[i] == primo && b[i..i + vecchio.len()] == **vecchio {
                v.push((i as u64, nuovo.clone()));
            }
        }
    }
    v
}

/// Windows, all'avvio, riapplica al registro le ultime modifiche conservate nei file .LOG1 e .LOG2: vanno corrette anche lì.
/// `valori`: posizione nel registro e nuovo contenuto. Una voce con un'impronta che non torna si lascia com'è: Windows la scarta.
fn correggi_transazioni(b: &[u8], coppie: &Coppie, valori: &[(u64, u32)]) -> Vec<(u64, Vec<u8>)> {
    let mut v = vec![];
    let mut o = 512;
    while o + 40 <= b.len() && &b[o..o + 4] == b"HvLE" {
        let lungo = u32_a(b, o + 4) as usize;
        let Some(voce) = b.get(o..o + lungo).filter(|e| e.len() >= 512) else { break };
        if marvin(&voce[40..]) != u64_a(voce, 24) || marvin(&voce[..32]) != u64_a(voce, 32) {
            break;
        }
        let mut e = voce.to_vec();
        let pagine = u32_a(&e, 20) as usize;
        let mut dati = 40 + pagine * 8;
        for i in 0..pagine {
            let Some(p) = e.get(40 + i * 8..48 + i * 8) else { break };
            let (da, quanti) = (0x1000 + u32_a(p, 0) as u64, u32_a(p, 4) as usize);
            for (dove, n) in valori {
                if *dove >= da && dove + 4 <= da + quanti as u64 && let Some(x) = e.get_mut(dati + (dove - da) as usize..).and_then(|x| x.get_mut(..4)) {
                    x.copy_from_slice(&n.to_le_bytes());
                }
            }
            dati += quanti;
        }
        for (da, n) in sostituzioni(&e, coppie) {
            e[da as usize..da as usize + n.len()].copy_from_slice(&n);
        }
        if e != voce {
            let h = marvin(&e[40..]).to_le_bytes();
            e[24..32].copy_from_slice(&h);
            let h = marvin(&e[..32]).to_le_bytes();
            e[32..40].copy_from_slice(&h);
            v.push((o as u64, e));
        }
        o += lungo;
    }
    v
}

// ---- tabella delle partizioni ----

/// Identificativi del disco e come cambiarli.
enum Tabella {
    Gpt { settore: u64, voci: Vec<u8>, riga: usize },
    Mbr { firma: [u8; 4] },
    Nessuna,
}

fn leggi_tabella(f: &mut Finestra) -> Tabella {
    for s in [512u64, 4096] {
        let mut h = [0u8; 92];
        if f.leggi_a(s, &mut h).is_ok() && &h[..8] == b"EFI PART" {
            let (quante, riga) = (u32_a(&h, 80) as usize, u32_a(&h, 84) as usize);
            let mut voci = vec![0; quante.min(1024) * riga.min(4096)];
            if riga >= 128 && f.leggi_a(u64_a(&h, 72).saturating_mul(s), &mut voci).is_ok() {
                return Tabella::Gpt { settore: s, voci, riga };
            }
        }
    }
    let mut b = [0u8; 512];
    match f.leggi_a(0, &mut b) {
        Ok(()) if b[510..] == [0x55, 0xaa] && b[440..444] != [0; 4] => Tabella::Mbr { firma: b[440..444].try_into().unwrap() },
        _ => Tabella::Nessuna,
    }
}

/// Riscrive le due copie della tabella GPT con altri identificativi.
fn scrivi_gpt(f: &mut Finestra, s: u64, voci: &[u8], disco: &[u8]) -> Esito<()> {
    let mut testa = vec![0u8; 92];
    f.leggi_a(s, &mut testa)?;
    let altra = u64_a(&testa, 32);
    for dove in [altra, 1] {
        let mut h = vec![0u8; s as usize];
        f.leggi_a(dove * s, &mut h)?;
        if &h[..8] != b"EFI PART" {
            return Err(danneggiato("GPT"));
        }
        h[56..72].copy_from_slice(disco);
        crate::clone::firma_gpt(&mut h, voci);
        f.scrivi_a(u64_a(&h, 72) * s, voci)?;
        f.scrivi_a(dove * s, &h)?;
    }
    Ok(())
}

fn nuovo_guid() -> Vec<u8> {
    let mut g: [u8; 16] = rand::random();
    g[7] = g[7] & 0x0f | 0x40;
    g[8] = g[8] & 0x3f | 0x80;
    g.to_vec()
}

/// Copia un file dentro un volume FAT.
fn copia_fat(v: &DiscoFat, da: &str, a: &str) -> Esito<()> {
    let r = v.root_dir();
    let mut b = vec![];
    r.open_file(da).and_then(|mut f| f.read_to_end(&mut b)).map_err(|e| e.to_string())?;
    let mut f = r.create_file(a).map_err(|e| e.to_string())?;
    f.truncate().and_then(|_| f.write_all(&b)).and_then(|_| f.flush()).map_err(|e| e.to_string())
}

#[derive(PartialEq)]
enum Uefi {
    Presente,
    Creato,
    Manca,
}

/// La libreria FAT aggiunge un nome lungo a «.» e «..» nelle cartelle nuove, contro le regole: qui le due voci tornano al loro posto.
fn sistema_punti(f: &mut Finestra) -> Esito<()> {
    let mut b = [0u8; 64];
    f.leggi_a(0, &mut b)?;
    let (settore, gruppo) = (u16_a(&b, 11) as u64, b[13] as u64 * u16_a(&b, 11) as u64);
    let tabelle = if u16_a(&b, 22) != 0 { u16_a(&b, 22) as u64 } else { u32_a(&b, 36) as u64 } * b[16] as u64;
    let radice = (u16_a(&b, 17) as u64 * 32).div_ceil(settore.max(1));
    let dati = (u16_a(&b, 14) as u64 + tabelle + radice) * settore;
    if gruppo == 0 {
        return Err(danneggiato("FAT"));
    }
    for n in 2..(f.byte.saturating_sub(dati) / gruppo) as u32 + 2 {
        let qui = dati + (n as u64 - 2) * gruppo;
        let mut v = [0u8; 128];
        f.leggi_a(qui, &mut v)?;
        let suo = u16_a(&v, 32 + 26) as u32 | (u16_a(&v, 32 + 20) as u32) << 16;
        if v[11] == 0x0f && v[75] == 0x0f && &v[32..43] == b".          " && &v[96..107] == b"..         " && suo == n {
            v.copy_within(32..64, 0);
            v.copy_within(96..128, 32);
            v[64..].fill(0);
            (v[64], v[96]) = (0xe5, 0xe5);
            f.scrivi_a(qui, &v)?;
        }
    }
    Ok(())
}

/// Da un disco esterno, o su un altro computer, UEFI cerca solo questo file. Dice se c'era già, se è stato creato o se manca.
fn avvio_uefi(v: &DiscoFat) -> Esito<Uefi> {
    const FILE: &str = "EFI/BOOT/BOOTX64.EFI";
    let r = v.root_dir();
    if r.open_file(FILE).is_ok() || r.open_file("EFI/BOOT/BOOTAA64.EFI").is_ok() {
        return Ok(Uefi::Presente);
    }
    let Ok(efi) = r.open_dir("EFI") else { return Ok(Uefi::Presente) };
    let cartelle: Vec<String> = efi.iter().flatten().filter(|e| e.is_dir()).map(|e| e.file_name()).filter(|n| !n.starts_with('.') && !n.eq_ignore_ascii_case("BOOT")).collect();
    let mut candidati: Vec<(String, String)> = vec![];
    // GRUB prima di Windows: dal suo menu si avvia anche Windows.
    for nome in ["shimx64.efi", "grubx64.efi", "systemd-bootx64.efi", "Boot/bootmgfw.efi"] {
        candidati.extend(cartelle.iter().map(|c| (format!("EFI/{c}"), nome.to_string())));
    }
    let Some((c, nome)) = candidati.into_iter().find(|(c, n)| r.open_file(&format!("{c}/{n}")).is_ok()) else { return Ok(Uefi::Manca) };
    r.create_dir("EFI/BOOT").map_err(|e| e.to_string())?;
    if nome.starts_with("shim") {
        for x in ["grubx64.efi", "mmx64.efi"] {
            if r.open_file(&format!("{c}/{x}")).is_ok() {
                copia_fat(v, &format!("{c}/{x}"), &format!("EFI/BOOT/{x}"))?;
            }
        }
    }
    copia_fat(v, &format!("{c}/{nome}"), FILE).map(|_| Uefi::Creato)
}

/// Che cosa c'è sul disco clonato, dopo averlo preparato.
#[derive(Default, Debug, PartialEq)]
pub struct Preparato {
    pub windows: bool,
    pub linux: bool,
    /// Ha identificativi diversi dall'originale: i due dischi possono restare collegati insieme.
    pub nuovi_id: bool,
    pub avvisi: Vec<String>,
}

/// Prepara un disco clonato. `usb`: si avvierà da una porta USB.
pub fn prepara(f: File, byte: u64, usb: bool) -> Esito<Preparato> {
    let nucleo: Arc<Mutex<dyn Base>> = Arc::new(Mutex::new(DiscoVero { f, byte, recenti: VecDeque::new() }));
    let mut tutto = Finestra { nucleo: nucleo.clone(), inizio: 0, byte, pos: 0 };
    let mut fatto = Preparato::default();
    if riconosci(&mut tutto) != Tipo::Sconosciuto {
        return Ok(fatto);
    }
    let tabella_id = leggi_tabella(&mut tutto);
    let parti = tabella(&mut tutto).into_iter().map(|(inizio, byte)| Parte { inizio, byte, tipo: riconosci(&mut Finestra { nucleo: nucleo.clone(), inizio, byte, pos: 0 }), nome: String::new() }).collect();
    let d = Disco { nucleo, parti };

    let (mut sistemi, mut bcd, mut avvio_ok) = (vec![], vec![], true);
    // Dove c'è qualcosa che non si sa leggere gli identificativi restano quelli: potrebbe averli scritti dentro.
    let mut leggibile = true;
    for (n, p) in d.parti.iter().enumerate() {
        match p.tipo {
            Tipo::Ntfs => {
                if let Some(a) = d.apri(n, "Windows/System32/config/SYSTEM") {
                    fatto.windows = true;
                    if usb && Registro(&a.b).avvio_usb().is_empty() {
                        fatto.avvisi.push(tr("Questa versione di Windows potrebbe non partire da una porta USB", "This version of Windows may not start from a USB port"));
                    }
                    for x in ["LOG1", "LOG2"] {
                        sistemi.extend(d.apri(n, &format!("Windows/System32/config/SYSTEM.{x}")).map(|a| (a, true)));
                    }
                    sistemi.push((a, false));
                    if let Some(a) = d.apri(n, "hiberfil.sys") && a.b.get(..4).is_some_and(|m| m.eq_ignore_ascii_case(b"hibr")) {
                        // Windows era sospeso (anche l'avvio rapido lo fa): la copia deve ripartire da zero, non da quel momento.
                        d.salva(&a, &[(0, vec![0; 4096])])?;
                    }
                }
                bcd.extend(d.apri(n, "Boot/BCD"));
            }
            Tipo::Fat => {
                bcd.extend(d.apri(n, "EFI/Microsoft/Boot/BCD"));
                if let Ok(Volume::Fat(v)) = d.volume(n) {
                    let r = avvio_uefi(&v);
                    drop(v);
                    if r == Ok(Uefi::Creato) {
                        sistema_punti(&mut Finestra { nucleo: d.nucleo.clone(), inizio: p.inizio, byte: p.byte, pos: 0 })?;
                    }
                    avvio_ok &= r.is_ok_and(|r| r != Uefi::Manca);
                }
            }
            Tipo::Ext => {
                fatto.linux |= d.volume(n).is_ok_and(|mut v| d.cerca(&mut v, "etc/fstab").is_some());
                leggibile = false;
            }
            Tipo::Exfat => {}
            Tipo::BitLocker => {
                leggibile = false;
                fatto.avvisi.push(tr("Una partizione è protetta da BitLocker: la copia chiederà la chiave di ripristino e, se è Windows, potrebbe non partire da USB. Per evitarlo clona il disco dal programma aperto in Windows, oppure sospendi prima la protezione",
                    "A partition is protected by BitLocker: the copy will ask for the recovery key and, if it is Windows, it may not start from USB. To avoid this, clone the disk from the program opened in Windows, or suspend the protection first"));
            }
            Tipo::Luks | Tipo::Altro(_) => {
                fatto.linux = true;
                leggibile = false;
            }
            Tipo::Sconosciuto => {
                leggibile &= matches!(&tabella_id, Tabella::Gpt { settore, voci, riga } if voci.chunks_exact(*riga).any(|v| v[..16] == RISERVATA && u64_a(v, 32) * settore == p.inizio));
            }
        }
    }
    if !avvio_ok {
        fatto.avvisi.push(tr("Non ho trovato il programma di avvio UEFI: la copia potrebbe non partire da USB", "The UEFI boot program was not found: the copy may not start from USB"));
    }

    // Vecchi e nuovi identificativi, come compaiono nel registro e nella configurazione di avvio.
    let (mut nel_registro, mut nel_bcd) = (vec![], vec![]);
    let mut nuova = None;
    if leggibile && (!fatto.windows || !bcd.is_empty()) {
        match &tabella_id {
            Tabella::Gpt { settore, voci, riga } => {
                let mut testa = [0u8; 92];
                tutto.leggi_a(*settore, &mut testa)?;
                let mut voci = voci.clone();
                let disco = nuovo_guid();
                nel_bcd.push((testa[56..72].to_vec(), disco.clone()));
                for v in voci.chunks_exact_mut(*riga).filter(|v| v[..16] != [0; 16] && v[16..32] != [0; 16]) {
                    let g = nuovo_guid();
                    nel_bcd.push((v[16..32].to_vec(), g.clone()));
                    v[16..32].copy_from_slice(&g);
                }
                nel_registro = nel_bcd.clone();
                nuova = Some((disco, voci));
            }
            Tabella::Mbr { firma } => {
                let disco = rand::random::<u32>().max(1).to_le_bytes().to_vec();
                let con = |f: &[u8], altro: &[u8], prima: bool| if prima { [altro, f].concat() } else { [f, altro].concat() };
                // Nella configurazione di avvio la firma segue il tipo di tabella (1 = MBR); nel registro precede l'inizio della partizione.
                nel_bcd.push((con(firma, &[1, 0, 0, 0], true), con(&disco, &[1, 0, 0, 0], true)));
                nel_registro = d.parti.iter().map(|p| (con(firma, &p.inizio.to_le_bytes(), false), con(&disco, &p.inizio.to_le_bytes(), false))).collect();
                nuova = Some((disco, vec![]));
            }
            Tabella::Nessuna => {}
        }
    }

    let valori: Vec<(u64, u32)> = if usb {
        sistemi.iter().filter(|s| !s.1).flat_map(|(a, _)| Registro(&a.b).avvio_usb().into_iter().map(|o| (o, u32_a(&a.b, o as usize) | AVVIO_USB))).collect()
    } else {
        vec![]
    };
    for (a, transazioni) in &sistemi {
        let m = if *transazioni { correggi_transazioni(&a.b, &nel_registro, &valori) } else {
            let mut m = sostituzioni(&a.b, &nel_registro);
            m.extend(valori.iter().map(|(o, n)| (*o, n.to_le_bytes().to_vec())));
            m
        };
        d.salva(a, &m)?;
    }
    for a in &bcd {
        d.salva(a, &sostituzioni(&a.b, &nel_bcd))?;
    }
    // Per ultima la tabella: fin qui il disco è ancora coerente con gli identificativi vecchi.
    match (nuova, tabella_id) {
        (Some((disco, voci)), Tabella::Gpt { settore, .. }) => scrivi_gpt(&mut tutto, settore, &voci, &disco)?,
        (Some((disco, _)), Tabella::Mbr { .. }) => tutto.scrivi_a(440, &disco)?,
        _ => return Ok(fatto),
    }
    fatto.nuovi_id = true;
    Ok(fatto)
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn impronta_marvin() {
        // Intestazione presa da un registro delle transazioni di Windows 10.
        let voce: [u8; 32] = [0x48, 0x76, 0x4c, 0x45, 0x0, 0x3e, 0x0, 0x0, 0x1, 0x0, 0x0, 0x0, 0x3b, 0x8, 0x0, 0x0, 0x0, 0x30, 0xbd, 0x0, 0x3, 0x0, 0x0, 0x0, 0xc4, 0x81, 0x2c, 0xbe, 0xa1, 0xb6, 0x70, 0x4b];
        assert_eq!(marvin(&voce), 0xdd88c5d7df48f30a);
    }
}
