import { t } from "../i18n";
import { api, errMsg, type Disco, type DiscoScelto, type Lavoro } from "../lib/api";
import { useState } from "react";
import { ErrorBox, dim } from "./ui";
import { useStato } from "../session";

/** Dischi compresi in un backup dell'intero computer, oppure scelta di dischi e singole partizioni. */
export function SceltaDischi({ l, set, dischi }: { l: Lavoro; set: (x: Partial<Lavoro>) => void; dischi?: Disco[] }) {
  const { stato } = useStato();
  const [error, setError] = useState("");
  const scelto = (d: DiscoScelto) => l.dischi.some((x) => x.id === d.id);
  const metti = ({ id, nome }: DiscoScelto, si: boolean, togli: DiscoScelto[] = []) =>
    set({ dischi: [...l.dischi.filter((x) => x.id !== id && !togli.some((y) => y.id === x.id)), ...(si ? [{ id, nome }] : [])] });
  const presenti = (dischi ?? []).flatMap((d) => [d, ...d.partizioni]);
  const assenti = dischi ? l.dischi.filter((x) => !presenti.some((d) => d.id === x.id)) : [];
  const quiBackup = t("contiene i backup", "holds the backups");

  return (
    <>
      {l.computer && (
        <label className="check"><input type="checkbox" checked={l.escludi_nuovi} onChange={(e) => set({ escludi_nuovi: e.target.checked })} />
          <span>{t("Escludi le periferiche collegate in seguito", "Exclude devices connected later")}<br />
            <span className="small muted">{t("Chiavette e dischi che collegherai dopo aver creato questo backup non verranno copiati.", "USB sticks and drives you connect after creating this backup will not be copied.")}</span></span></label>
      )}
      <ErrorBox error={error} />
      <ul className="disks">
        {(dischi ?? []).map((d) => {
          if (l.computer) {
            const dopo = !!l.id && l.escludi_nuovi && !scelto(d);
            const fuori = d.archivio || dopo;
            return (
              <li key={d.percorso} className={`disk ${fuori ? "off" : ""}`}>
                <div className="riga"><span className="nome"><strong>{d.nome}</strong> <span className="small muted">{dim(d.byte)}</span></span>
                  <span className={`badge ${fuori ? "" : "ok"}`}>{d.archivio ? t(`Escluso: ${quiBackup}`, `Excluded: ${quiBackup}`) : dopo ? t("Escluso: collegato dopo", "Excluded: connected later") : t("Incluso", "Included")}</span>
                  {dopo && !d.archivio && <button onClick={() => metti(d, true)}>{t("Includi", "Include")}</button>}</div>
                {d.partizioni.length > 0 && <div className="small muted" style={{ marginTop: 4 }}>{d.partizioni.map((p) => p.nome).join(", ")}</div>}
              </li>
            );
          }
          return (
            <li key={d.percorso} className={`disk ${d.archivio && d.partizioni.length < 2 ? "off" : ""}`}>
              <label><input type="checkbox" checked={scelto(d)} disabled={d.archivio && !scelto(d)} onChange={(e) => metti(d, e.target.checked, d.partizioni)} />
                <span className="nome"><strong>{d.nome}</strong> <span className="small muted">{dim(d.byte)}</span></span>
                {d.archivio && <span className="badge">{quiBackup}</span>}{d.esterno && !d.archivio && <span className="badge">{t("esterno", "external")}</span>}</label>
              {d.partizioni.length > 0 && (
                <ul>{d.partizioni.map((p) => (
                  <li key={p.percorso}><label><input type="checkbox" checked={scelto(d) || scelto(p)} disabled={scelto(d) || (p.archivio && !scelto(p))} onChange={(e) => metti(p, e.target.checked)} />
                    <span className="nome">{p.nome} <span className="small muted">{dim(p.byte)}</span></span></label></li>
                ))}</ul>
              )}
            </li>
          );
        })}
        {assenti.map((d) => (
          <li key={d.id} className="disk off"><div className="riga"><span className="nome">{d.nome}</span><span className="badge avvisi">{t("Non collegato", "Not connected")}</span><button onClick={() => metti(d, false)}>{t("Togli", "Remove")}</button></div></li>
        ))}
      </ul>
      {!dischi && <p className="muted">{t("Cerco i dischi…", "Looking for disks…")}</p>}
      {dischi && !dischi.length && <p className="muted">{t("Nessun disco trovato.", "No disks found.")}</p>}
      {!stato.amministratore && (
        <div className="info" style={{ marginTop: 14 }}>
          {t("Per leggere i dischi interi il programma deve essere aperto come amministratore.", "To read whole disks the program must be opened as administrator.")}
          {stato.os === "windows" && <> <button onClick={() => api.riapriAmministratore().catch((e) => setError(errMsg(e)))}>{t("Riapri come amministratore", "Reopen as administrator")}</button></>}
        </div>
      )}
      <p className="small muted">{stato.os === "linux"
        ? t("Per una copia coerente del disco di sistema avvia il computer dalla ISO di Universal Backup: un disco in uso cambia mentre viene copiato.", "For a consistent copy of the system disk start the computer from the Universal Backup ISO: a disk in use changes while it is copied.")
        : t("Si può fare mentre usi il computer. Per ripristinare il disco di Windows si avvia il computer dalla ISO di Universal Backup.", "It can run while you use the computer. To restore the Windows disk, start the computer from the Universal Backup ISO.")}{" "}
        {t("Recuperi dischi e partizioni intere, oppure singoli file e cartelle.", "You can recover whole disks and partitions, or single files and folders.")}</p>
    </>
  );
}
