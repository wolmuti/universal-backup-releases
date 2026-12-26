//! Clona un disco o un file immagine, per le prove: clona ORIGINALE COPIA [usb]. La copia deve esistere già, della dimensione voluta.
use motore::{Silenzioso, clone, immagine::Immagine};
use std::fs::File;
use std::io::{Seek, SeekFrom};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let lungo = |p: &str| File::open(p).and_then(|mut f| f.seek(SeekFrom::End(0)));
    let da = Immagine { percorso: a[0].clone(), nome: a[0].clone(), parte: false, byte: lungo(&a[0])?, da: a[0].clone().into(), inizio: 0, tratti: vec![] };
    let f = File::options().read(true).write(true).open(&a[1])?;
    let o = clone::Opzioni { usb: a.get(2).is_some_and(|x| x == "usb"), verifica: true, svuota: |_| {} };
    let c = clone::clona(&da, f, lungo(&a[1])?, &o, &Silenzioso::default())?;
    println!("{} byte {:?}", c.byte, c.avvisi);
    Ok(())
}
