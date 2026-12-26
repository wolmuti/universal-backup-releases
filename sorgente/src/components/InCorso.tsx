import { useEffect, useState } from "react";
import { t } from "../i18n";
import { api, type Progresso } from "../lib/api";
import { dim, num } from "./ui";

/** Stato dell'operazione in corso (anche se avviata dalla pianificazione). Chiama onFine quando termina. */
export function InCorso({ onFine }: { onFine?: () => void }) {
  const [p, setP] = useState<Progresso>();
  useEffect(() => {
    let prima = false, vivo = true;
    const giro = () => api.progresso().then((x) => {
      if (!vivo) return;
      setP(x);
      if (prima && !x.attivo) onFine?.();
      prima = x.attivo;
    }).catch(() => {});
    giro();
    const i = setInterval(giro, 700);
    return () => { vivo = false; clearInterval(i); };
  }, [onFine]);
  if (!p?.attivo) return null;
  const pc = p.byte_totali ? Math.min(100, Math.round((p.byte / p.byte_totali) * 100)) : 0;
  const fasi: Record<string, string> = {
    analisi: t("Cerco i file cambiati", "Looking for changed files"), copia: t("Copio i dati", "Copying data"),
    verifica: t("Verifico le copie", "Verifying copies"), ripristino: t("Ripristino i dati", "Restoring data"), avvio: t("Preparo l'avvio", "Preparing the startup"), pulizia: t("Elimino i backup scaduti", "Removing expired backups"),
  };
  return (
    <div className="panel running">
      <div className="row">
        <strong>{p.nome}</strong><span className="muted">{fasi[p.fase] ?? p.fase}</span>
        <span className="spacer" />
        {p.byte_totali > 0 && <strong>{pc}%</strong>}
        <button onClick={() => api.annulla()}>{t("Interrompi", "Stop")}</button>
      </div>
      <div className="progress" role="progressbar" aria-valuenow={pc}><div style={{ width: `${pc}%` }} /></div>
      <div className="small muted path">
        {[p.fase !== "verifica" && p.file_totali !== 0 && `${num(p.file)} / ${num(p.file_totali)}`, p.byte_totali > 0 && `${dim(p.byte)} / ${dim(p.byte_totali)}`, p.file_corrente].filter(Boolean).join(" · ")}
      </div>
    </div>
  );
}
