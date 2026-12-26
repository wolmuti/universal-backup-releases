Universal Backup salva copie dei tuoi file su un disco esterno, un NAS o una cartella di rete, e ti permette di recuperarli: un singolo documento o tutto. Funziona su Windows, macOS e Linux, in italiano e in inglese.
> Questa è una versione **BETA gratuita**: può contenere errori. Finché è in beta tieni sempre anche un'altra copia dei tuoi dati, fatta con un altro strumento.
## 1. Installare o usare senza installare
### Versione da installare
- **Windows 10 e 11**: apri il file `x64-setup.exe`. Se compare «Windows ha protetto il PC», premi Ulteriori informazioni, poi Esegui comunque: il programma non è ancora firmato digitalmente.
- **Linux**: `sudo apt install ./nome-del-file.deb` su Ubuntu, Debian e Mint; `sudo dnf install ./nome-del-file.rpm` su Fedora.
- **macOS 11 o successivo**, Apple Silicon e Intel: apri il file `.dmg` e trascina Universal Backup su Applicazioni, poi aprilo da lì.
Al primo avvio macOS può bloccare il programma, perché non è ancora firmato digitalmente. Prova ad aprirlo una volta, poi vai in Impostazioni di Sistema, Privacy e sicurezza, scorri in basso e premi **Apri comunque**. Serve solo la prima volta.
### Versione portatile
Non si installa e tiene i suoi dati nella cartella `Universal Backup - dati`, accanto al programma. È comoda su una chiavetta.
- **Windows**: estrai lo zip in una cartella e apri `Universal Backup portable.exe`. Lascia insieme tutti i file della cartella.
- **Linux**: rendi eseguibile il file AppImage (Proprietà, Permessi) e aprilo.
### Permesso per leggere tutti i file (Mac)
macOS protegge alcune cartelle, come Posta, Messaggi e Safari. Per salvarle apri Impostazioni di Sistema, Privacy e sicurezza, **Accesso completo al disco** e attiva Universal Backup; se non è nell'elenco aggiungilo con il pulsante +. In Impostazioni, nel programma, c'è il pulsante per arrivarci. Senza questo permesso il backup salta quelle cartelle e le elenca negli avvisi. Dopo un aggiornamento del programma può servire togliere e rimettere il permesso.
### Primo avvio
Leggi e accetta le condizioni della beta. Puoi cambiare lingua con i pulsanti IT ed EN.
## 2. Creare un backup
Premi **Nuovo backup** e compila tre parti: cosa salvare, dove e come, quando.
![Creazione di un backup](lavori/nuovo 1000x1210)
### Cosa salvare
- **Cartelle e file**: scegli tu cosa copiare e puoi recuperare anche un solo file. È la scelta giusta per documenti e foto.
- **Intero computer**: tutti i dischi, con sistema, programmi e impostazioni. Serve a ripartire da zero, anche su un disco nuovo.
- **Dischi o partizioni**: spunta uno o più dischi interi, oppure solo le partizioni che ti interessano.
![Backup dell'intero computer](lavori/nuovo?origine=computer 1000x690)
Con **Intero computer** resta attiva la casella **Escludi le periferiche collegate in seguito**: chiavette e dischi che collegherai dopo aver creato il backup non vengono copiati. Per aggiungerne uno apri Modifica e premi Includi. Se togli la spunta, ogni backup copia tutto ciò che trova collegato. Il disco che contiene i backup è sempre escluso.
Anche da questi backup puoi recuperare un singolo file o una cartella: vedi il capitolo 4.
Su **Mac** si salvano cartelle e file: per copiare tutto ciò che è tuo aggiungi la cartella Inizio, quella con il tuo nome utente. macOS non permette ai programmi di copiare e rimettere il disco del sistema. I file vengono salvati con date, permessi e collegamenti, ma senza i tag colorati del Finder.
Per scegliere i dischi interi il programma va aperto come amministratore; poi i backup pianificati li esegue il servizio. Su Windows puoi continuare a usare il computer durante la copia; su Linux, per il disco del sistema, avvia dalla ISO. Il primo backup legge tutto il disco, spazio libero compreso, e può richiedere ore.
### Cartelle e file
Aggiungi cartelle intere oppure singoli file. In **Escludi** scrivi ciò che non serve, uno per riga: `*.tmp` esclude tutti i file con quell'estensione, `node_modules` ogni cartella con quel nome.
Su Windows puoi copiare anche i file aperti, per esempio l'archivio di Outlook: attiva l'opzione della copia shadow. Funziona con il servizio attivo, oppure con il programma aperto come amministratore.
### Dove
Se la destinazione è un NAS o una cartella di rete, su Windows scrivi anche utente e password: servono al servizio per raggiungerla quando nessuno ha effettuato l'accesso.
Scegli un disco diverso da quello del computer. Meglio ancora due backup: uno su un disco che tieni scollegato e uno in un altro luogo.
### Quale tipo scegliere
- **Completo**: copia tutto ogni volta. Semplice, ma occupa molto spazio.
- **Incrementale**: copia solo ciò che è cambiato dall'ultimo backup. È il più rapido e va bene quasi sempre.
- **Differenziale**: copia ciò che è cambiato dall'ultimo completo. Occupa di più, ma per ripristinare bastano due backup.
Il primo backup è sempre completo. Con «Rifai un completo ogni» decidi dopo quanti backup rifarlo; con «Completi da tenere» quanti conservarne. I più vecchi vengono eliminati insieme ai backup che dipendono da loro.
### Backup criptati
Con **Cripta il backup con una password** i dati, i nomi dei file e l'indice vengono cifrati (AES-256) prima di essere scritti. Si sceglie alla creazione del backup.
> Senza la password nessuno può recuperare i dati, nemmeno wolmuti. Annotala fuori dal computer.
### Backup immutabili
Con **Backup immutabili** ogni copia non si può modificare né eliminare per i giorni che scegli: il programma non la tocca e chiede al sistema operativo di bloccarne i file. È una difesa in più contro errori e virus. Un amministratore del computer può comunque togliere il blocco, e alcuni dischi (per esempio FAT32 ed exFAT) non lo supportano: tieni anche una copia su un disco scollegato.
### Quando
Scegli ogni quanto eseguire il backup: ogni tot minuti (almeno 5), ogni tot ore, ogni giorno, nei giorni che vuoi oppure ogni mese. Se a quell'ora il computer è spento, parte appena possibile. Se il disco non è collegato riprova dopo un'ora.
### Il servizio sempre attivo
Quando salvi il primo backup pianificato il programma attiva un **servizio** che parte con il computer ed esegue i backup anche con il programma chiuso.
- **Windows**: compare la richiesta di permesso di Windows, premi Sì. I backup partono anche se nessuno ha effettuato l'accesso. Windows chiede di nuovo il permesso quando modifichi cosa salvare, dove o quali comandi eseguire: il servizio esegue solo ciò che hai autorizzato.
- **Linux**: il servizio parte all'accensione, se il sistema lo permette; altrimenti dopo l'accesso.
- **macOS**: il servizio parte quando accedi al computer. macOS può mostrare l'avviso «Elementi in background aggiunti»: è lui.
- **Versione portatile**: non ha un servizio. I backup partono finché il programma resta aperto, anche solo come icona.
Lo stato del servizio è in **Impostazioni**, dove puoi anche disattivarlo.
![Servizio e chiusura della finestra](impostazioni 1000x760)
### Chiudere la finestra
Con la X la finestra si chiude ma il programma resta attivo. Su Windows trovi la sua icona vicino all'ora, in basso a destra (se non la vedi premi la freccetta ^); su Mac nella barra dei menu; su Linux nel pannello, se il tuo ambiente mostra le icone. Con un clic si riapre la finestra; con il tasto destro puoi eseguire un backup o uscire. Se preferisci che la X chiuda davvero il programma, cambialo in Impostazioni.
## 3. Controllare i backup
![La Panoramica](- 1000x700 x=1)
La **Panoramica** dice subito se va tutto bene. Le barrette mostrano gli ultimi backup: azzurro riuscito, giallo con avvisi, rosso non riuscito. In **Cronologia** trovi il dettaglio di ogni operazione.
Se più della metà dei file cambia tutta insieme il programma ti avvisa: potrebbe essere un virus che cifra i file. In quel caso per 30 giorni non elimina i backup vecchi.
## 4. Ripristinare i file
![Ripristino di singoli file](ripristino?archivio=E:%5CBackup%5CPC%5CDocumenti 1050x720)
1. Apri **Ripristino** e scegli il backup, oppure premi **Apri da disco** per un backup fatto su un altro computer.
2. A sinistra scegli la data.
3. Entra nelle cartelle o cerca un file per nome, poi spunta ciò che ti serve. Se non spunti nulla ripristini tutto.
4. Scegli se rimettere i file al loro posto o in un'altra cartella, e cosa fare se esistono già. «Tieni entrambi» è la scelta più sicura.
5. Premi **Ripristina**.
### Un file da un backup di dischi
![Un file da un backup dell'intero computer](ripristino?archivio=E:%5CBackup%5CPC%5CComputer 1050x900 fermo=1&dentro=1)
1. In **Ripristino** scegli il backup di «Intero computer» o di dischi, e la data.
2. Fai clic sul nome del disco, poi sulla partizione, e apri le cartelle come faresti sul computer. Su Windows i tuoi file sono di solito in Users, nella cartella con il tuo nome. Puoi anche cercare un file per nome: la ricerca parte dalla cartella aperta.
3. Spunta file e cartelle, premi **Ripristina** e scegli dove metterli.
Funziona con i dischi di Windows (NTFS), Linux (ext4), chiavette e dischi esterni (FAT ed exFAT), e da qualsiasi computer. Non si possono sfogliare le partizioni cifrate (BitLocker, LUKS) e altri formati: quelle si ripristinano per intero. Restano esclusi i pochi file che Windows cifra o compatta a modo suo, come alcuni file di sistema: il programma li elenca negli avvisi.
### Controllare un backup
**Verifica che sia integro** rilegge tutto il backup e controlla che non sia rovinato.
## 5. Disaster recovery
![Disaster recovery](disaster 1000x1000)
### Kit di emergenza
Crea una cartella con il programma pronto all'uso, la scheda del computer (dischi, rete, programmi installati) e le istruzioni. Mettila su una chiavetta e tienila lontano dal computer. La password del backup non è nel kit: conservala a parte.
### Copia dell'intero computer
Premi **Crea backup dell'intero computer**: è un backup come gli altri, quindi si può pianificare, criptare e rendere immutabile. Per ripristinarlo si avvia il computer dalla ISO.
Su Windows trovi anche, in alternativa, l'immagine creata con lo strumento di Windows. Si ripristina dal suo ambiente di ripristino: Risoluzione dei problemi, Ripristino immagine del sistema.
Su **Mac** il sistema si reinstalla da macOS Recovery: tieni premuto il tasto di accensione, oppure Comando-R sui Mac Intel. Poi apri il kit di emergenza e ripristina i tuoi file.
### ISO avviabile
È un sistema completo con Universal Backup, che funziona anche se il computer non parte più. Serve un PC Intel o AMD a 64 bit.
1. Scrivi il file ISO su una chiavetta da almeno 2 GB con Rufus o balenaEtcher. Il contenuto della chiavetta viene cancellato.
2. Accendi il computer e scegli la chiavetta dal menu di avvio (di solito F12, F11, F9 o Esc).
3. Collega il disco dei backup: nelle finestre di scelta lo trovi a sinistra, in «Dischi». Per un NAS usa il pulsante «Cartella di rete» nella barra in basso.
4. **Per salvare tutto il computer**: nuovo backup, «Intero computer».
5. **Per ripristinarlo**: Ripristino, Apri da disco, scegli la data, spunta il disco o la partizione da ripristinare e premi **Cancella e scrivi qui** accanto alla destinazione. Con più dischi ripeti per ognuno. La destinazione deve essere grande almeno quanto l'originale.
> Scrivere un'immagine su un disco ne cancella tutto il contenuto. Controlla bene quale disco scegli.
## 6. Clonare un disco
Con **Clona disco** copi un disco intero su un altro, anche tra due dischi USB, senza passare da un backup. Serve ad avere un disco di riserva pronto da avviare, o a passare a un disco nuovo. Su Mac non è disponibile.
![Clonazione di un disco](clona 1000x1310 fermo=1&clona=1)
1. Collega il disco su cui creare la copia. Su Windows apri il programma come amministratore: puoi clonare anche il disco di Windows mentre lo usi. Per il disco del sistema di un PC Linux avvia il computer dalla ISO.
2. Scegli il disco da copiare e quello su cui creare la copia. Il secondo può essere più piccolo, se le partizioni ci stanno; se è più grande lo spazio in più resta libero e lo assegni poi con Gestione disco.
3. Indica come userai la copia: collegata a una porta USB, oppure montata dentro il computer al posto del disco attuale.
4. Premi **Cancella e clona**. Al termine la copia viene riletta e confrontata con l'originale.
> Il contenuto del disco su cui crei la copia viene cancellato. Controlla nome e dimensione prima di confermare.
### Avviare la copia
Accendi il computer premendo il tasto del menu di avvio (spesso F12, F11, F9 o Esc) e scegli il disco USB. Il primo avvio può essere più lento. Meglio un SSD esterno: da una chiavetta il sistema è molto lento.
- **Windows**: la copia riceve identificativi propri, quindi l'originale può restare collegato.
- **Linux, dischi cifrati o formati che il programma non conosce**: gli identificativi restano uguali. Scollega l'originale prima di avviare la copia.
- **BitLocker**: clona dal programma aperto in Windows; la copia non sarà cifrata, puoi riattivare BitLocker dopo. Clonando dalla ISO il disco resta cifrato e può non partire da USB.
Windows e alcuni programmi possono chiedere di nuovo l'attivazione, soprattutto su un altro computer.
## 7. Notifiche email
![Impostazioni del server di posta](notifiche 1000x620)
Scrivi i dati del server SMTP della tua casella e premi **Invia email di prova**: li salva e invia un messaggio. I valori più comuni sono porta 587 con STARTTLS oppure 465 con SSL/TLS. Con Gmail e Outlook serve una «password per le app», creata nelle impostazioni di sicurezza dell'account.
Per ogni backup scegli se ricevere sempre l'email, solo in caso di problemi o mai.
## 8. Aggiornamenti
Il programma controlla se c'è una nuova versione e te lo segnala in alto. Premi **Aggiorna ora**: scarica il pacchetto, ne controlla la firma, lo installa e si riavvia. Con i pacchetti .deb e .rpm si apre la pagina di download. Puoi controllare anche da Impostazioni.
## 9. Privacy e assistenza
I tuoi file non vengono mai inviati a wolmuti. A ogni installazione o aggiornamento parte un messaggio anonimo (versione, sistema, lingua, paese impostato), che puoi disattivare in Impostazioni.
Per problemi, opinioni o idee usa **Assistenza e feedback** nel programma, oppure scrivi a support@wolmuti.com. Sito: wolmuti.com.
