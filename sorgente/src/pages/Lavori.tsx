import { useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { t } from "../i18n";
import { api, conferma, errMsg, type Esecuzione, type LavoroStato, type Tipo } from "../lib/api";
import { InCorso } from "../components/InCorso";
import { ErrorBox, EsitoBadge, dim, nomeEsito, nomeTipo, quando, useLoad } from "../components/ui";

export function RigaLavoro({ l, cron, onChange, gestione }: { l: LavoroStato; cron: Esecuzione[]; onChange: () => void; gestione?: boolean }) {
  const [error, setError] = useState("");
  const [tipo, setTipo] = useState<Tipo | "">("");
  const { lavoro, ultimo } = l;
  const storia = cron.filter((e) => e.lavoro === lavoro.id && e.operazione === "backup").slice(0, 14).reverse();
  const avvia = () => api.avvia(lavoro.id, tipo || null).then(() => setTimeout(onChange, 300)).catch((e) => setError(errMsg(e)));
  const elimina = async () => {
    if (await conferma(t(`Eliminare «${lavoro.nome}» dal programma? I backup già fatti restano nella destinazione.`, `Remove “${lavoro.nome}” from the program? Existing backups stay in the destination.`)))
      api.eliminaLavoro(lavoro.id).then(onChange).catch((e) => setError(errMsg(e)));
  };
  return (
    <div className="job">
      <div>
        <h3>{lavoro.nome} {ultimo ? <EsitoBadge esito={ultimo.esito} /> : <span className="badge">{t("Mai eseguito", "Never run")}</span>}{l.in_ritardo && <span className="badge avvisi">{t("In ritardo", "Overdue")}</span>}</h3>
        <div className="muted small path" style={{ marginTop: 5 }}>
          {lavoro.computer ? t("Intero computer", "Entire computer") : lavoro.sorgenti.join(", ")} → {lavoro.destinazione}
        </div>
        <div className="muted small" style={{ marginTop: 3 }}>
          {nomeTipo(lavoro.tipo)}. {ultimo && t(`Ultimo ${quando(ultimo.inizio)}, ${dim(ultimo.byte_scritti)} scritti.`, `Last ${quando(ultimo.inizio)}, ${dim(ultimo.byte_scritti)} written.`)}{" "}
          {l.prossimo && t(`Prossimo ${quando(l.prossimo)}.`, `Next ${quando(l.prossimo)}.`)}
        </div>
        {storia.length > 1 && <div className="strip" aria-hidden>{storia.map((e) => <i key={e.id} className={e.esito} title={`${quando(e.inizio)}: ${nomeEsito(e.esito)}`} />)}</div>}
        <ErrorBox error={error} />
      </div>
      <div className="row">
        {gestione && (
          <>
            <select aria-label={t("Tipo di backup", "Backup type")} style={{ width: "auto" }} value={tipo} onChange={(e) => setTipo(e.target.value as Tipo | "")}>
              <option value="">{t("Tipo automatico", "Automatic type")}</option>
              {(["full", "incrementale", "differenziale"] as Tipo[]).map((x) => <option key={x} value={x}>{nomeTipo(x)}</option>)}
            </select>
            <Link to={`/lavori/${lavoro.id}`}><button>{t("Modifica", "Edit")}</button></Link>
            <button className="danger" onClick={elimina}>{t("Elimina", "Delete")}</button>
          </>
        )}
        <Link to={`/ripristino?archivio=${encodeURIComponent(l.archivio)}`}><button>{t("Ripristina", "Restore")}</button></Link>
        <button className={gestione ? "primary" : ""} onClick={avvia}>{t("Esegui ora", "Run now")}</button>
      </div>
    </div>
  );
}

export default function Lavori() {
  const [lavori, ricarica, error] = useLoad(api.lavori, []);
  const [cron, ricaricaCron] = useLoad(api.cronologia, []);
  const fine = useMemo(() => () => { ricarica(); ricaricaCron(); }, [ricarica, ricaricaCron]);
  return (
    <>
      <div className="head"><h1>{t("Backup", "Backups")}</h1><span className="spacer" /><Link to="/lavori/nuovo"><button className="primary">{t("Nuovo backup", "New backup")}</button></Link></div>
      <ErrorBox error={error} />
      <InCorso onFine={fine} />
      {lavori && (
        <div className="panel">
          {lavori.map((l) => <RigaLavoro key={l.lavoro.id} l={l} cron={cron ?? []} onChange={fine} gestione />)}
          {!lavori.length && <div className="empty">{t("Non hai ancora creato backup.", "You have not created any backup yet.")}</div>}
        </div>
      )}
    </>
  );
}
