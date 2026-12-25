#!/bin/bash
# Prova del programma su un Mac vero (o su un Mac di GitHub Actions): finestra, X, servizio, backup, blocco dei file.
# Uso: prove/mac.sh "/percorso/Universal Backup.app" cartella-delle-schermate programma-di-prova
# Il programma di prova si compila con: cargo build -p motore --example archivio
# Attenzione: sostituisce l'app installata e i dati di Universal Backup di questo utente.
set -u
APP=$1; FOTO=$2; MOTORE=$3; mkdir -p "$FOTO"; KO=0
D="$HOME/Library/Application Support/Universal Backup"; P="/Applications/Universal Backup.app"; X="$P/Contents/MacOS/universal-backup"
W=$HOME/ub-prova; A=$W/backup
ok() { echo "OK   $1"; }; ko() { echo "KO   $1"; KO=1; }
prova() { local n=$1; shift; if "$@"; then ok "$n"; else ko "$n"; fi; }
aspetta() { local n=$1; shift; for _ in $(seq 1 60); do "$@" > /dev/null 2>&1 && { ok "$n"; return; }; sleep 1; done; ko "$n"; }
foto() { screencapture -x "$FOTO/$1.png" || true; }
finestre() { osascript -e 'tell application "System Events" to count windows of (first process whose bundle identifier is "com.wolmuti.universalbackup" and background only is false)' 2> /dev/null || echo 0; }
con_finestra() { [ "$(finestre)" -ge 1 ]; }
senza_finestra() { [ "$(finestre)" = 0 ]; }

sw_vers; uname -m
launchctl unload "$HOME/Library/LaunchAgents/com.wolmuti.universalbackup.plist" 2> /dev/null
rm -rf "$P" "$D" "$W"; ditto "$APP" "$P"; mkdir -p "$D" "$W/dati/sotto" "$A"
codesign --verify --deep --strict "$P" && ok "firma ad hoc integra" || ko "firma ad hoc integra"
prova "Intel e Apple Silicon" lipo "$X" -verify_arch x86_64 arm64
echo "ciao" > "$W/dati/perché.txt"; head -c 5000000 /dev/urandom > "$W/dati/sotto/grande.bin"; ln -s perché.txt "$W/dati/collegamento"; touch "$W/dati/.DS_Store"

# L'archivio lo crea di solito la finestra, quando si salva un backup nuovo.
ARCH=$("$MOTORE" crea "$A" "$(scutil --get ComputerName)" Prova) || ko "archivio creato"; echo "$ARCH"

# Condizioni già accettate e statistiche spente: la prova non invia nulla a wolmuti.com.
cat > "$D/impostazioni.json" <<J
{"condizioni":1,"lingua":"it","ultima_versione":"$("$X" --versione)","statistiche_installazione":false,"statistiche_uso":false,"pianificatore":true,
"lavori":[{"id":"prova","nome":"Prova","sorgenti":["$W/dati"],"esclusioni":[".DS_Store"],"destinazione":"$A","tipo":"incrementale","full_ogni":14,"conserva":3,"cifrato":false,
"immutabile":1,"compressione":1,"verifica":true,"notifica":"sempre","creato":"2026-01-01T00:00:00+00:00",
"pianificazione":{"attiva":true,"frequenza":"oraria","ora":"21:00","giorni":[1],"giorno_mese":1,"ogni_ore":1,"ogni_minuti":5}}]}
J
open "$P"
aspetta "la finestra si apre" con_finestra; sleep 8; foto 1-finestra
aspetta "il servizio è registrato" launchctl list com.wolmuti.universalbackup
aspetta "backup eseguito" grep -q '"operazione": *"backup"' "$D/cronologia.json"
cat "$D/cronologia.json"; find "$A" -maxdepth 5
grep -q '"esito": *"ok"' "$D/cronologia.json" && ok "backup riuscito" || ko "backup riuscito"
"$MOTORE" ripristina "$ARCH" "$W/ripristino"; rm "$W/dati/.DS_Store"
diff -r "$W/dati" "$W/ripristino$W/dati" && [ "$(readlink "$W/ripristino$W/dati/collegamento")" = perché.txt ] && ok "file ripristinati identici" || ko "file ripristinati identici"
F=$(find "$A" -name punto.json | head -1)
if [ -n "$F" ] && ! rm -f "$F" 2> /dev/null && [ -e "$F" ]; then ok "backup immutabile bloccato"; else ko "backup immutabile bloccato"; fi

osascript -e 'tell application "System Events" to tell (first process whose bundle identifier is "com.wolmuti.universalbackup" and background only is false) to click (first button of window 1 whose subrole is "AXCloseButton")'
sleep 3; foto 2-dopo-la-X
aspetta "con la X la finestra si chiude" senza_finestra
prova "con la X il programma resta attivo" pgrep -f "MacOS/universal-backup$"
open "$P"; aspetta "la finestra si riapre" con_finestra; sleep 3; foto 3-riaperta

pkill -f "MacOS/universal-backup$"; sleep 2
prova "il servizio continua a programma chiuso" pgrep -f "universal-backup --ciclo"
pkill -9 -f "universal-backup --ciclo"; sleep 2
aspetta "il servizio riparte da solo" pgrep -f "universal-backup --ciclo"
"$X" --nascosto & sleep 6; prova "all'accesso parte senza finestra" senza_finestra; foto 4-solo-icona
pkill -f "universal-backup --nascosto"
tail -30 "$D"/*.log 2> /dev/null
launchctl unload "$HOME/Library/LaunchAgents/com.wolmuti.universalbackup.plist"; chflags -R nouchg "$A"; chmod -R u+w "$A"; rm -rf "$W" "$D"
exit $KO
