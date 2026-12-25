//! Per le prove: `archivio crea DESTINAZIONE COMPUTER NOME` (scrive il percorso) oppure `archivio ripristina CARTELLA DESTINAZIONE` (l'ultimo backup).
use motore::{Silenzioso, archivio::{Archivio, nome_cartella}, modelli::*, ripristino::{Conflitto, ripristina}};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let cartella = Path::new(&a[1]);
    match a[0].as_str() {
        "crea" => {
            let c = cartella.join(nome_cartella(&a[2])).join(nome_cartella(&a[3]));
            Archivio::crea(&c, &a[3], Origine::File, None).unwrap();
            println!("{}", c.display());
        }
        _ => {
            let arch = Archivio::apri(cartella).unwrap();
            let p = arch.punti().unwrap().into_iter().max_by_key(|p| p.data).unwrap();
            ripristina(&arch, &p.id, &[], Some(Path::new(&a[2])), Conflitto::Rinomina, &Silenzioso::default()).unwrap();
        }
    }
}
