# Collegamento alla console centrale (predisposizione, protocollo 1)

La console non esiste ancora. Il programma è già pronto a parlarle; senza configurazione non invia nulla.

- **Chi chiama**: sempre il computer, verso la console, in HTTPS. Sul computer non si aprono porte.
- **Configurazione**: in `impostazioni.json`, `"console": { "url": "https://…", "gettone": "…" }`. Quando la console esisterà, l'abbinamento si farà da Impostazioni › Console centrale.
- **Quando**: dopo ogni backup e ogni 10 minuti dal servizio. Se la console non riceve notizie da un computer può quindi segnalarlo.
- **Richiesta**: `POST {url}/api/agente/v1/rapporto`, `Authorization: Bearer {gettone}`, corpo JSON:

```json
{
  "protocollo": 1,
  "agente": { "id": "uuid", "computer": "PC-UFFICIO", "sistema": "windows", "architettura": "x86_64", "versione": "0.1.0-beta.3" },
  "inviato": "2026-12-24T21:06:00+01:00",
  "lavori": [{
    "id": "uuid", "nome": "Documenti", "tipo": "incrementale", "prossimo": "…", "in_ritardo": false,
    "ultimo": { "id": "uuid", "esito": "ok", "tipo": "incrementale", "inizio": "…", "fine": "…", "file": 48210, "byte": 86400000000, "byte_scritti": 420000000, "avvisi": 0 }
  }]
}
```

Non si inviano percorsi, nomi di file, testi degli errori, password o chiavi.

**Da decidere quando si farà la console**: comandi a distanza. La proposta è riceverli nella risposta al rapporto e limitarli ad avviare un backup già configurato sul computer; mai comandi liberi, ripristini o modifiche alle destinazioni.

Il motore (`src-tauri/motore`) è separato dall'interfaccia proprio per poter essere usato anche da un agente senza finestra.
Codice: `src-tauri/src/console.rs`.
