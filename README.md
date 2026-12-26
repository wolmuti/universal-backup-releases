# Universal Backup · ISO di disaster recovery / Disaster recovery ISO

Dal sito si scarica già riunita / The website delivers it as a single file: https://wolmuti.com/it/universal-backup/

Per unire le parti a mano, scaricale tutte nella stessa cartella insieme a `SHA256-ISO.txt`, poi:
To join the parts by hand, download them all into one folder together with `SHA256-ISO.txt`, then:

- Linux, macOS: `cat UniversalBackup_0.1.0-beta.4_DisasterRecovery.iso.0* > UniversalBackup_0.1.0-beta.4_DisasterRecovery.iso`, controllo / check: `sha256sum -c SHA256-ISO.txt` (macOS: `shasum -a 256 -c SHA256-ISO.txt`)
- Windows: doppio clic su / double-click `Unisci-ISO-Windows.bat`
