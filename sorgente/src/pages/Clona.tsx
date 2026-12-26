import { useCallback, useEffect, useState } from "react";
import { t } from "../i18n";
import { api, conferma, errMsg, type Disco } from "../lib/api";
import { InCorso } from "../components/InCorso";
import { ErrorBox, Notice, dim } from "../components/ui";
import { useStato } from "../session";

/** Copia diretta di un disco su un altro, anche USB. */
export default function Clona() {
  const { stato } = useStato();
  const [dischi, setDischi] = useState<Disco[]>();
  const [da, setDa] = useState("");
  const [a, setA] = useState("");
  const [usb, setUsb] = useState(true);
  const [verifica, setVerifica] = useState(true);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const mac = stato.os === "macos";
  const cerca = useCallback(() => {
    if (mac) return;
    setDischi(undefined);
    api.dischi().then(setDischi).catch((e) => { setDischi([]); setError(errMsg(e)); });
  }, [mac]);
  useEffect(cerca, [cerca]);

  // Alla fine l'esito si mostra qui, senza doverlo cercare nella Cronologia.
  const finita = useCallback(() => {
    cerca();
    api.cronologia().then((c) => {
      const e = c[0];
      if (e?.operazione !== "clonazione") return;
      setNotice("");
      if (e.esito === "errore") setError(e.messaggi.join(" "));
      else if (e.esito === "annullato") setError(t("Clonazione interrotta: il disco di destinazione non è utilizzabile finché non la ripeti o non lo formatti.", "Cloning stopped: the target disk cannot be used until you repeat it or format the disk."));
      else setNotice([t(`Clonazione terminata: ${e.nome}.`, `Cloning finished: ${e.nome}.`), ...e.messaggi].join(" "));
    }).catch(() => {});
  }, [cerca]);

  const origine = dischi?.find((d) => d.percorso === da);
  const copia = dischi?.find((d) => d.percorso === a);
  // Il disco in uso si clona da Windows, che ne fa una copia ferma; su Linux serve la ISO.
  const noOrigine = (d: Disco) => (d.sistema && stato.os !== "windows" ? t("in uso", "in use") : "");
  const noCopia = (d: Disco) => (d.percorso === da ? t("è l'originale", "is the original") : d.sistema ? t("in uso", "in use") : "");
  const scegliCopia = (d: Disco) => { setA(d.percorso); setUsb(d.esterno); };
  const avvia = async () => {
    if (!origine || !copia) return;
    setError(""); setNotice("");
    const backup = copia.archivio ? t(" ATTENZIONE: su quel disco ci sono i tuoi backup, che andranno persi.", " WARNING: that disk holds your backups, which will be lost.") : "";
    if (!(await conferma(t(`TUTTO il contenuto di «${copia.nome}» (${dim(copia.byte)}) verrà cancellato e sostituito con una copia di «${origine.nome}».${backup} Continuare?`, `ALL the content of “${copia.nome}” (${dim(copia.byte)}) will be erased and replaced with a copy of “${origine.nome}”.${backup} Continue?`)))) return;
    api.clona(origine, copia, usb, verifica).then(() => setNotice(t("Clonazione avviata: non scollegare i dischi. Il computer deve restare acceso.", "Cloning started: do not disconnect the disks. Keep the computer on."))).catch((e) => setError(errMsg(e)));
  };
  const elenco = (nome: string, scelto: string, scegli: (d: Disco) => void, no: (d: Disco) => string) => (
    <ul className="disks">
      {(dischi ?? []).map((d) => {
        const perche = no(d);
        return (
          <li key={d.percorso} className={`disk ${perche ? "off" : ""}`}>
            <label><input type="radio" name={nome} checked={scelto === d.percorso} disabled={!!perche} onChange={() => scegli(d)} />
              <span className="nome"><strong>{d.nome}</strong> <span className="small muted">{dim(d.byte)}</span></span>
              {perche ? <span className="badge">{perche}</span> : <>{d.archivio && <span className="badge avvisi">{t("contiene i backup", "holds the backups")}</span>}{d.esterno && <span className="badge">USB</span>}</>}</label>
            {d.partizioni.length > 0 && <div className="small muted" style={{ margin: "4px 0 0 23px" }}>{d.partizioni.map((p) => p.nome).join(", ")}</div>}
          </li>
        );
      })}
    </ul>
  );

  return (
    <>
      <div className="head"><h1>{t("Clona disco", "Clone disk")}</h1><span className="spacer" />{!mac && <button onClick={cerca}>{t("Aggiorna elenco", "Refresh list")}</button>}</div>
      <p className="muted" style={{ marginTop: 0 }}>{t("Copia un disco intero su un altro, anche tra dischi USB. La copia mantiene sistema, programmi e avvio.", "Copies a whole disk to another one, including between USB drives. The copy keeps the system, programs and startup.")}</p>
      <ErrorBox error={error} /><Notice>{notice}</Notice><InCorso onFine={finita} />
      {mac ? (
        <div className="panel">{t("Su Mac la clonazione dei dischi non è disponibile. Per un PC puoi usare la versione Windows o la ISO avviabile, che trovi in Disaster recovery.", "Disk cloning is not available on Mac. For a PC you can use the Windows version or the bootable ISO, which you find in Disaster recovery.")}</div>
      ) : (
        <>
          <div className="panel">
            <h2>{t("Disco da copiare", "Disk to copy")}</h2>
            {elenco("da", da, (d) => { setDa(d.percorso); if (a === d.percorso) setA(""); }, noOrigine)}
            {!dischi && <p className="muted">{t("Cerco i dischi…", "Looking for disks…")}</p>}
            {dischi && !dischi.length && <p className="muted">{t("Nessun disco trovato.", "No disks found.")}</p>}
            {stato.os === "linux" && dischi?.some((d) => d.sistema) && <p className="small muted" style={{ marginBottom: 0 }}>{t("Per clonare il disco del sistema avvia il computer dalla ISO di Universal Backup.", "To clone the system disk start the computer from the Universal Backup ISO.")}</p>}
          </div>
          {origine && (
            <div className="panel">
              <h2>{t("Disco su cui creare la copia", "Disk where the copy is created")}</h2>
              <p className="small muted" style={{ margin: 0 }}>{t("Tutto il suo contenuto viene cancellato. Può essere più piccolo dell'originale, se le partizioni ci stanno.", "All its content is erased. It can be smaller than the original, if the partitions fit.")}</p>
              {elenco("a", a, scegliCopia, noCopia)}
            </div>
          )}
          {origine && copia && (
            <div className="panel">
              <h2>{t("Come userai la copia", "How you will use the copy")}</h2>
              <div className="field">
                <label className="check"><input type="radio" name="uso" checked={usb} onChange={() => setUsb(true)} /><span>{t("Collegata a una porta USB", "Connected to a USB port")}<br /><span className="small muted">{t("Windows viene preparato per partire da USB.", "Windows is prepared to start from USB.")}</span></span></label>
                <label className="check"><input type="radio" name="uso" checked={!usb} onChange={() => setUsb(false)} /><span>{t("Montata dentro il computer", "Installed inside the computer")}<br /><span className="small muted">{t("Per esempio per sostituire il disco attuale con uno nuovo.", "For example to replace the current disk with a new one.")}</span></span></label>
                <label className="check"><input type="checkbox" checked={verifica} onChange={(e) => setVerifica(e.target.checked)} /><span>{t("Rileggi la copia per controllarla (circa il doppio del tempo)", "Read the copy back to check it (takes about twice as long)")}</span></label>
              </div>
              <div className="info" style={{ margin: "14px 0" }}>{t("Per avviare la copia, accendi il computer premendo il tasto del menu di avvio (spesso F12, F11, F9 o Esc) e scegli il disco USB. Con Linux e con i dischi cifrati scollega prima l'originale: i due dischi hanno gli stessi identificativi e il computer può confonderli.",
                "To start the copy, turn the computer on while pressing the boot menu key (often F12, F11, F9 or Esc) and choose the USB drive. With Linux and with encrypted disks, disconnect the original first: the two disks have the same identifiers and the computer may confuse them.")}</div>
              <button className="danger" disabled={!stato.amministratore} onClick={avvia}>{t("Cancella e clona", "Erase and clone")}</button>
            </div>
          )}
          {!stato.amministratore && (
            <div className="info">{t("Per clonare un disco il programma deve essere aperto come amministratore.", "To clone a disk the program must be opened as administrator.")}
              {stato.os === "windows" && <> <button onClick={() => api.riapriAmministratore().catch((e) => setError(errMsg(e)))}>{t("Riapri come amministratore", "Reopen as administrator")}</button></>}</div>
          )}
        </>
      )}
    </>
  );
}
