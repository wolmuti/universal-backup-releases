use chrono::{Duration, Local, TimeZone};
use motore::{ANNULLATO, Silenzioso, archivio::*, backup::{self, Sorgente}, contenuto::{self, Contenuto, SEPARA}, immagine::*, modelli::*, piano::*, ripristino::*};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

fn lavoro(src: &Path, dest: &Path) -> Lavoro {
    Lavoro {
        id: "l".into(), nome: "Prova".into(), origine: Origine::File, sorgenti: vec![src.display().to_string()], dischi: vec![], computer: false, escludi_nuovi: true, esclusioni: vec!["*.tmp".into(), "node_modules".into()],
        destinazione: dest.display().to_string(), rete_utente: String::new(), tipo: Tipo::Incrementale, full_ogni: 100, conserva: 0, cifrato: false, immutabile: 0, compressione: 1, verifica: true, vss: false,
        prima: String::new(), dopo: String::new(), notifica: Notifica::Mai,
        pianificazione: Pianificazione { attiva: true, frequenza: Frequenza::Giornaliera, ora: "21:00".into(), giorni: vec![1, 5], giorno_mese: 1, ogni_ore: 4, ogni_minuti: 0 },
        creato: Local::now(),
    }
}
fn fai(a: &Archivio, l: &Lavoro, t: Option<Tipo>) -> backup::Riepilogo {
    backup::esegui(a, l, t, "pc", Sorgente::File(&|p| p.into()), &Silenzioso::default()).unwrap()
}
fn foto(d: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn giro(b: &Path, d: &Path, m: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() { giro(b, &e.path(), m) } else { m.insert(e.path().strip_prefix(b).unwrap().into(), fs::read(e.path()).unwrap()); }
        }
    }
    let mut m = BTreeMap::new();
    giro(d, d, &mut m);
    m
}
/// Dove finisce una sorgente ripristinata in un'altra cartella.
fn dentro(r: &Path, src: &Path) -> PathBuf {
    if cfg!(windows) { r.join(src.display().to_string().replace(':', "")) } else { r.join(src.strip_prefix("/").unwrap()) }
}
fn casuali(n: usize) -> Vec<u8> {
    (0..n).map(|_| rand::random()).collect()
}
fn prepara(t: &Path) -> (PathBuf, PathBuf) {
    let s = t.join("dati");
    fs::create_dir_all(s.join("sotto/vuota")).unwrap();
    fs::create_dir_all(s.join("node_modules")).unwrap();
    fs::write(s.join("node_modules/x.js"), "x").unwrap();
    fs::write(s.join("a.txt"), "ciao").unwrap();
    fs::write(s.join("zero"), "").unwrap();
    fs::write(s.join("scarta.tmp"), "no").unwrap();
    fs::write(s.join("sotto/perché àèì.txt"), "accenti").unwrap();
    fs::write(s.join("sotto/grande.bin"), casuali(BLOCCO * 2 + 123)).unwrap();
    (s, t.join("dest/Prova"))
}

fn catena(password: Option<&str>) {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    let a = Archivio::crea(&d, "Prova", Origine::File, password).unwrap();
    let l = lavoro(&s, t.path());
    let mut stati = vec![];
    let mut punti = vec![];

    let mut passo = |tipo: Option<Tipo>, atteso: Tipo| {
        let r = fai(&a, &l, tipo);
        assert!(r.avvisi.is_empty(), "{:?}", r.avvisi);
        assert_eq!(r.punto.tipo, atteso);
        let mut f = foto(&s);
        f.retain(|k, _| !k.ends_with("scarta.tmp") && !k.starts_with("node_modules"));
        stati.push(f);
        punti.push(r.punto.clone());
        r
    };
    // Il primo è sempre completo, anche se si chiede un incrementale.
    let full = passo(None, Tipo::Full);
    // Modifica di un solo blocco del file grande.
    let mut g = fs::read(s.join("sotto/grande.bin")).unwrap();
    g[BLOCCO + 5] ^= 1;
    fs::write(s.join("sotto/grande.bin"), &g).unwrap();
    let i1 = passo(None, Tipo::Incrementale);
    assert_eq!(i1.file_copiati, 1);
    assert!(i1.punto.byte_scritti < full.punto.byte_scritti * 2 / 3, "copia solo il blocco cambiato");
    fs::write(s.join("nuovo.txt"), "nuovo").unwrap();
    fs::remove_file(s.join("a.txt")).unwrap();
    let i2 = passo(None, Tipo::Incrementale);
    assert!(i2.punto.byte_scritti < 5000);
    assert_eq!(i2.punto.dipende.len(), 2);
    // Il differenziale dipende solo dal completo.
    let diff = passo(Some(Tipo::Differenziale), Tipo::Differenziale);
    assert_eq!(diff.punto.dipende, vec![full.punto.id.clone()]);
    assert_eq!(diff.file_copiati, 2);

    // Ogni punto si ripristina esattamente com'era.
    let mut a2 = Archivio::apri(&d).unwrap();
    if let Some(p) = password {
        assert!(a2.leggi_indice(&punti[0].id).is_err());
        assert!(a2.sblocca("sbagliata").is_err());
        a2.sblocca(p).unwrap();
    }
    assert_eq!(a2.punti().unwrap().len(), 4);
    for (p, atteso) in punti.iter().zip(&stati) {
        let r = t.path().join(format!("r-{}", p.id));
        let c = ripristina(&a2, &p.id, &[], Some(&r), Conflitto::Rinomina, &Silenzioso::default()).unwrap();
        assert!(c.avvisi.is_empty(), "{:?}", c.avvisi);
        assert_eq!(&foto(&dentro(&r, &s)), atteso);
        assert!(dentro(&r, &s).join("sotto/vuota").is_dir());
        assert!(verifica(&a2, &p.id, &Silenzioso::default()).unwrap().avvisi.is_empty());
    }
    // Il differenziale si ripristina anche se gli incrementali sono andati persi.
    fs::remove_dir_all(a2.dir_punto(&i1.punto.id)).unwrap();
    assert!(verifica(&a2, &diff.punto.id, &Silenzioso::default()).unwrap().avvisi.is_empty());
    assert!(!verifica(&a2, &i2.punto.id, &Silenzioso::default()).unwrap().avvisi.is_empty());
}

#[test]
fn catena_in_chiaro() { catena(None); }
#[test]
fn catena_cifrata() { catena(Some("una password")); }

#[test]
fn cifrato_non_rivela_nomi_e_contenuti() {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    fs::write(s.join("segretissimo.txt"), "contenuto-riservato ".repeat(100)).unwrap();
    let a = Archivio::crea(&d, "Prova", Origine::File, Some("password1")).unwrap();
    let mut l = lavoro(&s, t.path());
    l.compressione = 0;
    fai(&a, &l, None);
    for (p, b) in foto(&d) {
        for cerca in ["segretissimo", "contenuto-riservato", "password1"] {
            assert!(!b.windows(cerca.len()).any(|w| w == cerca.as_bytes()), "{cerca} in {p:?}");
        }
    }
}

#[test]
fn ripristino_granulare_e_conflitti() {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    let a = Archivio::crea(&d, "Prova", Origine::File, None).unwrap();
    let id = fai(&a, &lavoro(&s, t.path()), None).punto.id;
    let i = a.leggi_indice(&id).unwrap();
    let radice = s.display().to_string();
    let nomi = |c: &str| elenca(&i, c).into_iter().map(|v| v.nome).collect::<Vec<_>>();
    assert_eq!(nomi(""), vec![radice.clone()]);
    assert_eq!(nomi(&radice), ["sotto", "a.txt", "zero"]);
    assert_eq!(cerca(&i, "PERCHÉ").len(), 1);

    let uno = s.join("a.txt").display().to_string();
    let o = Silenzioso::default();
    // Solo il file scelto; quello attuale resta e l'altro gli si affianca.
    fs::write(s.join("a.txt"), "modificato").unwrap();
    fs::remove_file(s.join("zero")).unwrap();
    let c = ripristina(&a, &id, &[uno.clone()], None, Conflitto::Rinomina, &o).unwrap();
    assert_eq!(c.file, 1);
    assert_eq!(fs::read_to_string(s.join("a.txt")).unwrap(), "modificato");
    assert_eq!(fs::read_to_string(s.join("a (ripristinato).txt")).unwrap(), "ciao");
    assert!(!s.join("zero").exists());
    ripristina(&a, &id, &[uno.clone()], None, Conflitto::Salta, &o).unwrap();
    assert_eq!(fs::read_to_string(s.join("a.txt")).unwrap(), "modificato");
    ripristina(&a, &id, &[uno], None, Conflitto::Sovrascrivi, &o).unwrap();
    assert_eq!(fs::read_to_string(s.join("a.txt")).unwrap(), "ciao");
}

#[test]
fn danni_riconosciuti() {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    let a = Archivio::crea(&d, "Prova", Origine::File, None).unwrap();
    let id = fai(&a, &lavoro(&s, t.path()), None).punto.id;
    let f = a.dir_punto(&id).join("dati-00001.ubp");
    let mut b = fs::read(&f).unwrap();
    let n = b.len();
    b[n / 2] ^= 0xff;
    fs::write(&f, b).unwrap();
    let c = verifica(&a, &id, &Silenzioso::default()).unwrap();
    assert_eq!(c.avvisi.len(), 1);
    // Il ripristino salva tutto il resto e non lascia file rovinati o provvisori.
    let r = t.path().join("r");
    let c = ripristina(&a, &id, &[], Some(&r), Conflitto::Rinomina, &Silenzioso::default()).unwrap();
    assert_eq!(c.avvisi.len(), 1);
    let f = foto(&dentro(&r, &s));
    assert_eq!(f.len(), 3);
    assert!(!f.contains_key(Path::new("sotto/grande.bin")));
}

#[test]
fn pulizia_tiene_le_catene_intere() {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    let a = Archivio::crea(&d, "Prova", Origine::File, None).unwrap();
    let mut l = lavoro(&s, t.path());
    (l.full_ogni, l.conserva) = (3, 2);
    let mut tipi = vec![];
    for n in 0..9 {
        fs::write(s.join("a.txt"), format!("versione {n}")).unwrap();
        tipi.push(fai(&a, &l, None).punto.tipo);
    }
    use Tipo::*;
    assert_eq!(tipi, [Full, Incrementale, Incrementale, Full, Incrementale, Incrementale, Full, Incrementale, Incrementale]);
    let p = a.punti().unwrap();
    assert_eq!(p.len(), 6);
    for x in p {
        assert!(verifica(&a, &x.id, &Silenzioso::default()).unwrap().avvisi.is_empty());
    }
}

#[test]
fn immutabili() {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    let a = Archivio::crea(&d, "Prova", Origine::File, None).unwrap();
    let mut l = lavoro(&s, t.path());
    (l.full_ogni, l.conserva, l.immutabile) = (2, 1, 7);
    let mut primi = vec![];
    for n in 0..6 {
        fs::write(s.join("a.txt"), format!("versione {n}")).unwrap();
        let r = fai(&a, &l, None);
        assert_eq!(r.eliminati, 0, "protetti anche oltre il numero da conservare");
        primi.push(r);
    }
    assert_eq!(a.punti().unwrap().len(), 6);
    let dir = a.dir_punto(&primi[0].punto.id);
    let f = dir.join("dati-00001.ubp");
    if primi[0].bloccato {
        assert!(fs::write(&f, "rovinato").is_err() && fs::remove_file(&f).is_err() && fs::rename(&dir, d.join("via")).is_err() | cfg!(unix));
    }
    assert!(verifica(&a, &primi[5].punto.id, &Silenzioso::default()).unwrap().avvisi.is_empty());
    // Alla scadenza la pulizia riprende, tranne per ciò che serve a un backup ancora protetto.
    let scade = |n: usize| {
        let dir = a.dir_punto(&primi[n].punto.id);
        motore::protezione::sblocca(&dir);
        let mut p = primi[n].punto.clone();
        p.protetto_fino = Some(Local::now() - Duration::days(1));
        fs::write(dir.join("punto.json"), serde_json::to_vec(&p).unwrap()).unwrap();
        motore::protezione::blocca(&dir);
    };
    scade(0);
    assert_eq!(a.pulizia(1).unwrap(), 0, "l'incrementale protetto dipende ancora da questo completo");
    scade(1);
    assert_eq!(a.pulizia(1).unwrap(), 2);
    for p in a.punti().unwrap() {
        motore::protezione::sblocca(&a.dir_punto(&p.id));
    }
}

#[test]
fn ransomware_blocca_la_pulizia() {
    let t = tempfile::tempdir().unwrap();
    let s = t.path().join("dati");
    fs::create_dir_all(&s).unwrap();
    let scrivi = |x: &str| (0..150).for_each(|i| fs::write(s.join(format!("f{i}")), format!("{x}{i}")).unwrap());
    scrivi("a");
    let a = Archivio::crea(&t.path().join("d"), "Prova", Origine::File, None).unwrap();
    let mut l = lavoro(&s, t.path());
    l.conserva = 1;
    fai(&a, &l, None);
    assert!(fai(&a, &l, None).avvisi.is_empty());
    scrivi("cifrato");
    assert_eq!(fai(&a, &l, None).avvisi.len(), 1);
    // Anche se tocca a un nuovo completo, il controllo deve valere: i vecchi restano.
    scrivi("cifrato-di-nuovo");
    let r = fai(&a, &l, Some(Tipo::Full));
    assert_eq!(r.eliminati, 0);
    let r = fai(&a, &l, Some(Tipo::Full));
    assert!(r.avvisi.is_empty());
    assert_eq!(r.eliminati, 0, "un completo dopo modifiche di massa non deve cancellare i backup buoni");
}

#[test]
fn interruzione_e_sorgente_assente() {
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    let a = Archivio::crea(&d, "Prova", Origine::File, None).unwrap();
    let o = Silenzioso::default();
    o.ferma.store(true, Ordering::Relaxed);
    assert_eq!(backup::esegui(&a, &lavoro(&s, t.path()), None, "pc", Sorgente::File(&|p| p.into()), &o).err().unwrap(), ANNULLATO);
    assert_eq!(fs::read_dir(d.join("punti")).unwrap().count(), 0);
    fs::remove_dir_all(&s).unwrap();
    assert!(backup::esegui(&a, &lavoro(&s, t.path()), None, "pc", Sorgente::File(&|p| p.into()), &Silenzioso::default()).is_err());
}

#[test]
fn destinazione_dentro_la_sorgente() {
    let t = tempfile::tempdir().unwrap();
    let (s, _) = prepara(t.path());
    let a = Archivio::crea(&s.join("backup"), "Prova", Origine::File, None).unwrap();
    let l = lavoro(&s, t.path());
    fai(&a, &l, None);
    assert_eq!(fai(&a, &l, None).file_copiati, 0);
}

fn immagine(p: &Path, parte: bool, inizio: u64, byte: u64, tratti: Vec<Tratto>) -> Immagine {
    Immagine { percorso: format!("{}{}", p.display(), if parte { "1" } else { "" }), nome: format!("{} · Prova", if parte { "sda1" } else { "sda" }), parte, byte, da: p.into(), inizio, tratti }
}

#[test]
fn immagini_di_dischi_e_partizioni() {
    let t = tempfile::tempdir().unwrap();
    let disco = t.path().join("disco");
    let mut b = vec![0u8; BLOCCO * 5];
    b[..1000].copy_from_slice(&casuali(1000));
    fs::write(&disco, &b).unwrap();
    let a = Archivio::crea(&t.path().join("d"), "Prova", Origine::Disco, None).unwrap();
    let mut l = lavoro(&disco, t.path());
    l.origine = Origine::Disco;
    let (inizio, byte) = (4096 * 3, BLOCCO + 512);
    let fai = |tratti| {
        let v = vec![immagine(&disco, false, 0, (BLOCCO * 5) as u64, tratti), immagine(&disco, true, inizio as u64, byte as u64, vec![])];
        backup::esegui(&a, &l, None, "pc", Sorgente::Dischi(v), &Silenzioso::default()).unwrap()
    };
    assert!(fai(vec![]).punto.byte_scritti < 10_000);
    b[BLOCCO * 3] = 7;
    fs::write(&disco, &b).unwrap();
    let r = fai(vec![]);
    assert!(r.avvisi.is_empty() && r.punto.file == 2);
    let id = r.punto.id;
    let voci = elenca(&a.leggi_indice(&id).unwrap(), "");
    assert_eq!(voci.iter().map(|v| (v.nome.as_str(), v.immagine, v.byte)).collect::<Vec<_>>(), [("sda · Prova", "disco", b.len() as u64), ("sda1 · Prova", "partizione", byte as u64)]);

    let nuovo = t.path().join("nuovo");
    let scrivi = |elemento: &str, spazio: usize| {
        fs::write(&nuovo, vec![9u8; spazio]).unwrap();
        let mut f = fs::OpenOptions::new().write(true).open(&nuovo).unwrap();
        scrivi_disco(&a, &id, elemento, &mut f, spazio as u64, &Silenzioso::default()).map(|_| fs::read(&nuovo).unwrap())
    };
    assert!(scrivi("", BLOCCO * 4).is_err(), "disco troppo piccolo");
    assert!(scrivi("altro", BLOCCO * 5).is_err());
    assert!(scrivi("", BLOCCO * 5).unwrap() == b);
    let parte = scrivi(&voci[1].percorso, BLOCCO * 2).unwrap();
    assert!(parte[..byte] == b[inizio..inizio + byte] && parte[byte..].iter().all(|x| *x == 9), "oltre la partizione non si scrive");

    // Come file, scegliendone uno solo.
    let r = t.path().join("r");
    ripristina(&a, &id, &[voci[1].percorso.clone()], Some(&r), Conflitto::Salta, &Silenzioso::default()).unwrap();
    let f = foto(&r);
    assert_eq!(f.len(), 1);
    assert!(f.values().next().unwrap()[..] == b[inizio..inizio + byte]);

    // I volumi in uso si leggono dalla copia shadow, che può finire poco prima della partizione.
    let ombra = t.path().join("ombra");
    let (da, lungo, coda) = (4096 * 7, BLOCCO * 2 + 4096, 512);
    let o = casuali(lungo - coda);
    fs::write(&ombra, &o).unwrap();
    let tratto = |byte: usize| Tratto { inizio: da as u64, byte: byte as u64, da: ombra.clone() };
    let id = fai(vec![tratto(lungo)]).punto.id;
    let mut atteso = b.clone();
    atteso[da..da + o.len()].copy_from_slice(&o);
    let mut f = fs::OpenOptions::new().write(true).open(&nuovo).unwrap();
    f.set_len(b.len() as u64).unwrap();
    scrivi_disco(&a, &id, "", &mut f, b.len() as u64, &Silenzioso::default()).unwrap();
    assert!(fs::read(&nuovo).unwrap() == atteso);
    // Se invece si interrompe a metà il disco non viene salvato incoerente.
    let r = fai(vec![tratto(BLOCCO * 4)]);
    assert_eq!((r.punto.file, r.avvisi.len()), (1, 1));
}

#[test]
fn disco_scollegato() {
    let t = tempfile::tempdir().unwrap();
    let a = Archivio::crea(&t.path().join("d"), "Prova", Origine::Disco, None).unwrap();
    let l = lavoro(t.path(), t.path());
    let v = vec![immagine(&t.path().join("manca"), false, 0, 10, vec![])];
    assert!(backup::esegui(&a, &l, None, "pc", Sorgente::Dischi(v), &Silenzioso::default()).is_err());
    assert!(a.punti().unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn collegamenti_e_permessi() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let t = tempfile::tempdir().unwrap();
    let (s, d) = prepara(t.path());
    symlink("a.txt", s.join("link")).unwrap();
    symlink("/", s.join("radice")).unwrap();
    fs::set_permissions(s.join("a.txt"), fs::Permissions::from_mode(0o750)).unwrap();
    let a = Archivio::crea(&d, "Prova", Origine::File, None).unwrap();
    let r1 = fai(&a, &lavoro(&s, t.path()), None);
    assert!(r1.punto.file < 10, "i collegamenti non vengono seguiti");
    let r = t.path().join("r");
    ripristina(&a, &r1.punto.id, &[], Some(&r), Conflitto::Rinomina, &Silenzioso::default()).unwrap();
    let r = dentro(&r, &s);
    assert_eq!(fs::read_link(r.join("link")).unwrap(), Path::new("a.txt"));
    let (m1, m2) = (fs::metadata(s.join("a.txt")).unwrap(), fs::metadata(r.join("a.txt")).unwrap());
    assert_eq!(m2.permissions().mode() & 0o777, 0o750);
    assert_eq!(m1.modified().unwrap(), m2.modified().unwrap());
}

#[test]
fn archivio_windows_su_altro_sistema() {
    let i = Indice {
        sistema: "windows".into(), sorgenti: vec!["C:\\Dati".into()], punti: vec![], pezzi: vec![],
        voci: [("C:\\Dati", Genere::Cartella), ("C:\\Dati\\Clienti", Genere::Cartella), ("C:\\Dati\\Clienti\\a.txt", Genere::File), ("C:\\Dati\\..\\..\\fuori.txt", Genere::File)]
            .map(|(p, t)| Elemento { p: p.into(), t, s: 0, m: (1, 0), modo: None, prop: None, l: None, d: None, c: vec![] }).into(),
    };
    assert_eq!(elenca(&i, "C:\\Dati")[1].nome, "Clienti");
    if cfg!(windows) { return; }
    let t = tempfile::tempdir().unwrap();
    let a = Archivio::crea(&t.path().join("d"), "x", Origine::File, None).unwrap();
    fs::create_dir_all(a.dir_punto("1")).unwrap();
    a.scrivi_indice(&a.dir_punto("1"), "1", &i).unwrap();
    assert!(ripristina(&a, "1", &[], None, Conflitto::Salta, &Silenzioso::default()).is_err());
    let r = t.path().join("r");
    ripristina(&a, "1", &[], Some(&r), Conflitto::Salta, &Silenzioso::default()).unwrap();
    assert!(r.join("C/Dati/Clienti/a.txt").is_file());
    assert!(!t.path().join("fuori.txt").exists());
}

#[test]
fn orari() {
    let g = |d, h, m| Local.with_ymd_and_hms(2026, 12, d, h, m, 0).unwrap(); // 24/12/2026 è giovedì
    let t = Path::new("x");
    let mut l = lavoro(t, t);
    l.creato = g(1, 10, 0);
    let p = |l: &Lavoro, a| (precedente(&l.pianificazione, l.creato, a), prossimo(&l.pianificazione, l.creato, a));
    assert_eq!(p(&l, g(24, 20, 0)), (Some(g(23, 21, 0)), Some(g(24, 21, 0))));
    assert_eq!(p(&l, g(24, 21, 0)), (Some(g(24, 21, 0)), Some(g(25, 21, 0))));
    assert_eq!(p(&l, g(1, 11, 0)).0, None, "non parte per un orario precedente alla creazione");
    l.pianificazione.frequenza = Frequenza::Settimanale;
    assert_eq!(p(&l, g(24, 20, 0)), (Some(g(21, 21, 0)), Some(g(25, 21, 0))));
    l.pianificazione.giorni.clear();
    assert_eq!(p(&l, g(24, 20, 0)), (None, None));
    l.pianificazione.frequenza = Frequenza::Mensile;
    assert_eq!(p(&l, g(24, 20, 0)).1, Some(Local.with_ymd_and_hms(2027, 1, 1, 21, 0, 0).unwrap()));
    l.pianificazione.frequenza = Frequenza::Oraria;
    assert_eq!(p(&l, g(1, 19, 0)), (Some(g(1, 18, 0)), Some(g(1, 22, 0))));

    l.pianificazione.ogni_minuti = 15;
    assert_eq!(p(&l, g(1, 10, 20)), (Some(g(1, 10, 15)), Some(g(1, 10, 30))));

    l.pianificazione.frequenza = Frequenza::Giornaliera;
    let e = |q, esito| Esecuzione { id: "".into(), lavoro: "l".into(), nome: "".into(), operazione: "backup".into(), tipo: "".into(), punto: "".into(), inizio: q, fine: q, esito, file: 0, file_copiati: 0, byte: 0, byte_scritti: 0, messaggi: vec![] };
    let ora = g(24, 21, 5);
    assert_eq!(azione(&l, &[e(g(23, 21, 0), Risultato::Ok)], ora), Azione::Esegui { ripetizione: false });
    assert_eq!(azione(&l, &[e(g(24, 21, 1), Risultato::Ok)], ora), Azione::Niente);
    let ko = [e(g(24, 21, 1), Risultato::Errore)];
    assert_eq!(azione(&l, &ko, ora), Azione::Niente);
    assert_eq!(azione(&l, &ko, ora + Duration::hours(1)), Azione::Esegui { ripetizione: true });
    assert!(in_ritardo(&l, &ko, ora + Duration::hours(3)));
    assert!(!in_ritardo(&l, &[e(g(24, 22, 1), Risultato::Avvisi)], ora + Duration::hours(3)));
    // Ogni pochi minuti: dopo un errore si aspetta un'ora e non lo si segnala di nuovo in giornata.
    l.pianificazione.frequenza = Frequenza::Oraria;
    assert_eq!(azione(&l, &[e(g(24, 20, 50), Risultato::Ok)], ora), Azione::Esegui { ripetizione: false });
    assert_eq!(azione(&l, &[e(g(24, 20, 50), Risultato::Errore)], ora), Azione::Niente);
    assert_eq!(azione(&l, &[e(g(24, 20, 4), Risultato::Errore)], ora), Azione::Esegui { ripetizione: true });
    assert_eq!(azione(&l, &[e(g(23, 20, 4), Risultato::Errore)], ora), Azione::Esegui { ripetizione: false });
}

/// Confronta ogni file dentro un'immagine vera con quello letto dal sistema operativo: la prepara `prove/immagini.sh`.
#[test]
#[ignore = "serve un'immagine: prove/immagini.sh"]
fn file_dentro_immagini_vere() {
    let var = |n| std::env::var(n).unwrap_or_else(|_| panic!("manca {n}"));
    let (disco, originali) = (PathBuf::from(var("UB_IMMAGINE")), PathBuf::from(var("UB_ORIGINALI")));
    let t = tempfile::tempdir().unwrap();
    let mut l = lavoro(&disco, t.path());
    l.origine = Origine::Disco;
    let a = Archivio::crea(&t.path().join("backup"), "Prova", Origine::Disco, None).unwrap();
    let byte = disco.metadata().unwrap().len();
    let r = backup::esegui(&a, &l, None, "pc", Sorgente::Dischi(vec![immagine(&disco, false, 0, byte, vec![])]), &Silenzioso::default()).unwrap();
    let id = r.punto.id;
    let c = Contenuto::apri(&a, std::sync::Arc::new(a.leggi_indice(&id).unwrap()), &disco.display().to_string()).unwrap();
    let parti = c.elenca("").unwrap();
    for p in &parti {
        println!("{}: {:?}", p.nome, c.elenca(p.percorso.split_once(SEPARA).unwrap().1).map(|v| v.len()));
    }
    for d in fs::read_dir(&originali).unwrap().map(|d| d.unwrap()) {
        let n = d.file_name().into_string().unwrap();
        let fuori = t.path().join(format!("fuori-{n}"));
        let scelti: Vec<String> = c.elenca(&n).unwrap().into_iter().map(|v| v.percorso).collect();
        let r = contenuto::ripristina(&a, &id, &scelti, &fuori, Conflitto::Rinomina, &Silenzioso::default()).unwrap();
        println!("{n}: {} file, avvisi {:?}", r.file, r.avvisi);
        let pulisci = |mut m: BTreeMap<PathBuf, Vec<u8>>| { m.retain(|k, _| !k.starts_with("System Volume Information") && !k.starts_with("lost+found")); m };
        let (atteso, avuto) = (pulisci(foto(&d.path())), pulisci(foto(&fuori)));
        let diversi: Vec<_> = atteso.keys().filter(|k| !avuto.contains_key(*k)).chain(avuto.keys().filter(|k| !atteso.contains_key(*k))).take(5).collect();
        assert!(diversi.is_empty(), "partizione {n}: {diversi:?}");
        for (k, v) in &atteso {
            assert!(v == &avuto[k], "partizione {n}: {} diverso", k.display());
            let m = |r: &Path| filetime::FileTime::from_last_modification_time(&r.join(k).metadata().unwrap()).unix_seconds();
            assert!((m(&d.path()) - m(&fuori)).abs() <= 2, "data di {} : {} {}", k.display(), m(&d.path()), m(&fuori));
        }
    }
}

#[test]
fn clone_di_un_disco() {
    use motore::clone::{Opzioni, clona};
    let t = tempfile::tempdir().unwrap();
    let (a, b) = (t.path().join("a"), t.path().join("b"));
    // Una partizione MBR che finisce prima del disco: basta un disco che contenga quella.
    let mut dati = casuali(BLOCCO * 3);
    dati[440..512].fill(0);
    dati[440..444].copy_from_slice(&[1, 2, 3, 4]);
    dati[450] = 0x83;
    dati[454..458].copy_from_slice(&2048u32.to_le_bytes());
    dati[458..462].copy_from_slice(&(((BLOCCO * 2 + 512 * 7) / 512 - 2048) as u32).to_le_bytes());
    dati[510..512].copy_from_slice(&[0x55, 0xaa]);
    let fine = BLOCCO * 2 + 512 * 7;
    fs::write(&a, &dati).unwrap();
    let da = || Immagine { percorso: "a".into(), nome: "a".into(), parte: false, byte: dati.len() as u64, da: a.clone(), inizio: 0, tratti: vec![] };
    let prova = |spazio: usize, oss: &Silenzioso| {
        fs::write(&b, vec![7; spazio]).unwrap();
        let f = fs::File::options().read(true).write(true).open(&b).unwrap();
        (clona(&da(), f, spazio as u64, &Opzioni { usb: true, verifica: true, svuota: |_| {} }, oss), fs::read(&b).unwrap())
    };
    let (r, copia) = prova(fine, &Silenzioso::default());
    assert!(r.unwrap().avvisi.is_empty());
    assert!(copia == dati[..fine], "uguale, identificativo compreso: non si sa che cosa contiene la partizione");
    let (r, copia) = prova(fine - 512, &Silenzioso::default());
    assert!(r.is_err() && copia == vec![7; fine - 512], "un disco troppo piccolo non viene toccato");
    let oss = Silenzioso::default();
    oss.ferma.store(true, Ordering::Relaxed);
    let (r, copia) = prova(fine, &oss);
    assert_eq!(r.err().as_deref(), Some(ANNULLATO));
    assert!(copia[..BLOCCO].iter().all(|x| *x == 0), "una copia interrotta non sembra un disco valido");
}
