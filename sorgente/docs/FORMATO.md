# Formato degli archivi (versione 1)

```
<destinazione>/<computer>/<nome del backup>/
  archivio.json               formato, nome, protezione (chiave dell'archivio cifrata con la password)
  punti/<AAAAMMGG-HHMMSS>/
    punto.json                tipo, data, dimensioni, backup da cui dipende (leggibile anche senza password)
    indice.ubi                JSON compresso con zstd: file, date, permessi e blocchi
    dati-00001.ubp …          blocchi di dati, massimo 1 GB per file
  punti/<id>.parziale/        backup in corso o interrotto: si elimina da solo
```

- I file sono divisi in blocchi da 4 MB, riconosciuti dall'impronta BLAKE3. Un incrementale o differenziale scrive solo i blocchi che mancano nel backup di partenza.
- Blocco: 1 byte (1 = zstd, 0 = non compresso) + dati. Se l'archivio è cifrato: nonce (12 byte) + AES-256-GCM, con l'impronta come dato associato.
- Chiave: 32 byte casuali, cifrati con una chiave ricavata dalla password con Argon2id (64 MB, 3 passaggi).
- **Completo**: non dipende da nulla. **Differenziale**: dipende solo dal completo. **Incrementale**: dal precedente e da quelli che servono ai suoi blocchi.
- **Dischi e partizioni**: ogni immagine è un elemento con `t: "b"`, il dispositivo in `p` e in `d` il nome e se è una partizione (`parte`). Contiene tutti i byte del dispositivo, da scrivere così come sono. Su Windows i volumi NTFS e ReFS montati si leggono dalla loro copia shadow.
- Pulizia: si tengono gli ultimi N completi con i loro collegati. Si sospende per 30 giorni dopo una modifica di massa sospetta (`sospetto` in `punto.json`).

- **Immutabile**: `protetto_fino` in `punto.json` indica fino a quando il punto non si può eliminare. Il programma rispetta la data (vale anche per la pulizia e per la catena da cui il punto dipende) e chiede al sistema di bloccare i file: `chattr +i` su Linux (serve root), `chflags uchg` su macOS, permesso negato di eliminazione e scrittura con `icacls` su Windows, altrimenti sola lettura.

Non vengono salvati: ACL di Windows, attributi estesi, flussi alternativi NTFS, dispositivi e socket. I collegamenti si salvano come tali.
