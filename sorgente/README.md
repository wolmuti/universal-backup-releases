# Universal Backup by wolmuti (BETA)

Backup per Windows, macOS e Linux: completo, incrementale, differenziale; ripristino di singoli file, anche dalle immagini dei dischi; servizio sempre attivo; cifratura; pianificazione; notifiche email; kit di emergenza. In italiano e inglese, in versione installer e portatile.

## Struttura
- `src/` interfaccia (React). Tutti i testi visibili in `t("italiano", "inglese")`.
- `src-tauri/motore/` motore di backup senza interfaccia, con le prove in `tests/`.
- `src-tauri/src/` finestra, comandi, email, pianificatore, aggiornamenti, servizi wolmuti.com, kit di emergenza.
- `legal/` condizioni della beta (IT/EN). Se cambiano, aumentare `VERSIONE_CONDIZIONI` in `dati.rs`.
- `iso/` immagine ISO avviabile per il disaster recovery.
- `docs/` formato degli archivi, collegamento alla console, manuali.

## Licenza
Il codice è pubblico per trasparenza e per compilare le versioni, ma non è open source: valgono le condizioni in `legal/LICENZA-LICENSE.txt`.
The source is public for transparency and to build the releases, but it is not open source: the terms in `legal/LICENZA-LICENSE.txt` apply.

## Comandi
```bash
npm install
npm run dev                         # interfaccia nel browser con dati di esempio
npx tauri dev                       # programma completo
(cd src-tauri && cargo test --workspace)
npx tauri build                     # pacchetti per il sistema in uso
npx tauri build --target x86_64-pc-windows-gnu --bundles nsis   # Windows da Linux (mingw-w64, nsis)
```
Per firmare gli aggiornamenti servono `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (vuota). La chiave privata non va mai nel repository.

## ISO di disaster recovery
```bash
sudo iso/crea-iso.sh base            # sistema minimo Ubuntu 24.04, una volta sola
sudo iso/crea-iso.sh iso FILE.deb    # installa il programma e genera la ISO in /var/tmp/ub-iso
```
Parte con BIOS, UEFI e Secure Boot (shim e GRUB firmati da Canonical).

## Servizio e icona
- `--ciclo` resta attivo ed esegue i backup pianificati: su Linux lo avvia systemd (utente, con «linger»), su macOS launchd, su Windows il servizio `UniversalBackup` (`--servizio`), uno per ogni cartella dati registrata.
- Su Windows il servizio gira come SYSTEM: esegue solo i backup la cui impronta (cosa, dove, comandi) è stata autorizzata da un amministratore in `HKLM\SOFTWARE\wolmuti\Universal Backup\Servizio`. Gli altri li esegue il programma aperto, con i permessi dell'utente.
- `servizio.lock` e `finestra.lock` nella cartella dati dicono chi è attivo; `richiesta.json` chiede al servizio un backup immediato; `mostra` riapre la finestra già aperta.
- `prove/clone.sh` (da root) clona dischi con registri di Windows veri e controlla che cosa cambia nella copia.
- `prove/immagini.sh` (da root) prova la lettura dei file con dischi veri di ogni formato.

## Versione portatile
È lo stesso programma: si riconosce dalla parola «portable» nel nome del file (o da un file `portatile.txt` accanto) e tiene i dati nella cartella `Universal Backup - dati` vicino a sé.

## Pubblicazione su wolmuti.com
Nella configurazione del modulo «Software wolmuti» va aggiunta la voce `universal-backup` (versione, pagina, file) e, per l'aggiornamento interno, `aggiornamento` con file e firma (`.sig`) per `windows-x86_64`, `windows-portable-x86_64` (il solo `.exe` portatile), `linux-x86_64` (AppImage), `darwin-x86_64` e `darwin-aarch64`. Finché la voce manca il programma non trova aggiornamenti; feedback e statistiche funzionano già.

## Clonazione dei dischi
Il motore (`motore/src/clone.rs`) copia fino all'ultima partizione, sposta la seconda tabella GPT in fondo al nuovo disco e rilegge tutto. `motore/src/contenuto/avvio.rs` poi lo prepara scrivendo pochi byte sul posto, senza montarlo: identificativi nuovi nella tabella, nel BCD e in `MountedDevices`; `BootDriverFlags` 0x14 per l'avvio di Windows da USB; `BOOTX64.EFI` se manca; sospensione azzerata; stesse correzioni nei registri delle transazioni (`SYSTEM.LOG1/2`). Con Linux, BitLocker o formati sconosciuti gli identificativi non cambiano.

## Limiti della beta
- Clonazione: l'avvio di una copia di Windows va provato su un PC reale. Non si allargano le partizioni; non si copia tra dischi con settori di dimensione diversa (512 e 4096).
- macOS: file e cartelle, non i dischi interi; l'app è firmata solo «ad hoc», quindi al primo avvio va autorizzata. Non si salvano gli attributi estesi (tag del Finder).
- Le funzioni di Windows che richiedono l'amministratore (copia shadow, intero computer, dischi e partizioni, immagine del sistema) vanno provate su un PC reale.
- Il blocco dei backup immutabili si può togliere con i diritti di amministratore: protegge da errori e virus comuni, non da chi controlla il computer.
- La ISO è per PC a 64 bit Intel/AMD; provata in macchina virtuale con BIOS e con UEFI e Secure Boot, non ancora su PC reali.
- Le immagini dei dischi leggono anche lo spazio libero. Non ci sono su macOS.
- Dalle immagini si estraggono file da NTFS, ext2/3/4, FAT ed exFAT; non da BitLocker, LUKS, LVM, btrfs, XFS, né i file NTFS cifrati (EFS), compattati (WOF) o deduplicati.
- La ISO pesa circa 1 GB: si può alleggerire (firmware mrvl/prestera e intel non di rete, sfondi, cc1, `zenity` che porta una seconda WebKit).
