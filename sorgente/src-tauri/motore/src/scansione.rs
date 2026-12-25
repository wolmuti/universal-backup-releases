//! Elenco dei file da salvare.
use crate::{ANNULLATO, Esito, Osservatore, archivio::*, lingua::tr};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};

/// Traduce il percorso di un file in quello da cui leggerlo davvero (es. dentro una copia shadow di Windows).
pub type Mappa<'a> = &'a dyn Fn(&Path) -> PathBuf;

pub struct Trovato {
    pub elemento: Elemento,
    pub leggi_da: PathBuf,
}

pub struct Esclusioni(GlobSet);

impl Esclusioni {
    /// Regole: un nome ("node_modules", "*.tmp") vale ovunque; un percorso esclude quel file o quella cartella.
    pub fn nuove(regole: &[String]) -> Esito<Self> {
        let mut b = GlobSetBuilder::new();
        for r in regole.iter().map(|r| r.trim()).filter(|r| !r.is_empty()) {
            let r = r.replace('\\', "/");
            let r = r.trim_end_matches('/');
            let schema = if r.contains('/') { r.to_string() } else { format!("**/{r}") };
            b.add(GlobBuilder::new(&schema).case_insensitive(cfg!(any(windows, target_os = "macos"))).literal_separator(true).build()
                .map_err(|e| tr(&format!("Esclusione non valida «{r}»: {e}"), &format!("Invalid exclusion “{r}”: {e}")))?);
        }
        Ok(Self(b.build().map_err(|e| e.to_string())?))
    }

    pub fn escluso(&self, p: &str) -> bool {
        self.0.is_match(p.replace('\\', "/"))
    }
}

pub fn data_modifica(m: &Metadata) -> (i64, u32) {
    let t = filetime::FileTime::from_last_modification_time(m);
    (t.unix_seconds(), t.nanoseconds())
}

#[cfg(unix)]
fn permessi(m: &Metadata) -> (Option<u32>, Option<(u32, u32)>) {
    use std::os::unix::fs::MetadataExt;
    (Some(m.mode() & 0o7777), Some((m.uid(), m.gid())))
}
#[cfg(not(unix))]
fn permessi(_: &Metadata) -> (Option<u32>, Option<(u32, u32)>) {
    (None, None)
}

fn elemento(p: String, t: Genere, m: &Metadata) -> Elemento {
    let (modo, prop) = permessi(m);
    Elemento { p, t, s: if t == Genere::File { m.len() } else { 0 }, m: data_modifica(m), modo, prop, l: None, d: None, c: vec![] }
}

fn non_letto(p: &Path, e: impl std::fmt::Display) -> String {
    tr(&format!("Non copiato: {} ({e})", p.display()), &format!("Not copied: {} ({e})", p.display()))
}

/// Cammina le sorgenti senza seguire i collegamenti. `salta` è la cartella dell'archivio, da non includere mai.
pub fn scandisci(sorgenti: &[String], escl: &Esclusioni, salta: &Path, mappa: Mappa, oss: &dyn Osservatore, avvisi: &mut Vec<String>) -> Esito<Vec<Trovato>> {
    let mut trovati = Vec::new();
    let mut visti = std::collections::HashSet::new();
    let salta = fs::canonicalize(salta).unwrap_or_else(|_| salta.into());
    for s in sorgenti {
        let radice = PathBuf::from(s);
        let vero = mappa(&radice);
        let meta = match fs::metadata(&vero) {
            Ok(m) => m,
            Err(e) => {
                avvisi.push(non_letto(&radice, e));
                continue;
            }
        };
        let mut pila = vec![(radice, vero, Some(meta))];
        while let Some((logico, fisico, meta)) = pila.pop() {
            if oss.annullato() {
                return Err(ANNULLATO.into());
            }
            let radice = meta.is_some();
            let Some(nome) = logico.to_str().map(String::from) else {
                avvisi.push(non_letto(&logico, tr("nome con caratteri non validi", "name with invalid characters")));
                continue;
            };
            if (!radice && escl.escluso(&nome)) || visti.contains(&nome) {
                continue;
            }
            let m = match meta.map(Ok).unwrap_or_else(|| fs::symlink_metadata(&fisico)) {
                Ok(m) => m,
                Err(e) => {
                    avvisi.push(non_letto(&logico, e));
                    continue;
                }
            };
            visti.insert(nome.clone());
            if m.is_dir() {
                if fs::canonicalize(&fisico).is_ok_and(|c| c == salta) {
                    continue;
                }
                trovati.push(Trovato { elemento: elemento(nome, Genere::Cartella, &m), leggi_da: fisico.clone() });
                match fs::read_dir(&fisico) {
                    Ok(d) => {
                        let mut figli: Vec<_> = Vec::new();
                        for f in d {
                            match f {
                                Ok(f) => figli.push((logico.join(f.file_name()), f.path(), None)),
                                Err(e) => avvisi.push(non_letto(&logico, e)),
                            }
                        }
                        figli.sort_by(|a, b| b.0.cmp(&a.0));
                        pila.extend(figli);
                    }
                    Err(e) => avvisi.push(non_letto(&logico, e)),
                }
            } else if m.is_symlink() {
                let mut el = elemento(nome, Genere::Collegamento, &m);
                match fs::read_link(&fisico).map(|l| l.to_str().map(String::from)) {
                    Ok(Some(l)) => {
                        el.l = Some(l);
                        trovati.push(Trovato { elemento: el, leggi_da: fisico });
                    }
                    Ok(None) => avvisi.push(non_letto(&logico, tr("collegamento non valido", "invalid link"))),
                    Err(e) => avvisi.push(non_letto(&logico, e)),
                }
            } else if m.is_file() {
                trovati.push(Trovato { elemento: elemento(nome, Genere::File, &m), leggi_da: fisico });
            }
            // Socket, code e dispositivi non hanno contenuto da salvare.
        }
    }
    Ok(trovati)
}
