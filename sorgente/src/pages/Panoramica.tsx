import { useMemo } from "react";
import { Link } from "react-router-dom";
import { t } from "../i18n";
import { api } from "../lib/api";
import { InCorso } from "../components/InCorso";
import { ErrorBox, dim, quando, useLoad } from "../components/ui";
import { RigaLavoro } from "./Lavori";

export default function Panoramica() {
  const [lavori, ricarica, error] = useLoad(api.lavori, []);
  const [cron, ricaricaCron] = useLoad(api.cronologia, []);
  const fine = useMemo(() => () => { ricarica(); ricaricaCron(); }, [ricarica, ricaricaCron]);
  if (!lavori) return <ErrorBox error={error} />;
  const ko = lavori.filter((l) => l.ultimo?.esito === "errore").length;
  const attesa = lavori.filter((l) => l.in_ritardo || !l.ultimo).length;
  const avvisi = lavori.filter((l) => l.ultimo?.esito === "avvisi").length;
  const classe = !lavori.length || attesa || avvisi ? "warn" : "";
  const titolo = !lavori.length ? t("Nessun backup configurato", "No backup configured")
    : ko ? (ko === 1 ? t("Un backup non è riuscito", "One backup failed") : t(`${ko} backup non sono riusciti`, `${ko} backups failed`))
    : attesa ? t("Ci sono backup ancora da eseguire", "Some backups still need to run")
    : avvisi ? t("Backup riusciti, con avvisi da controllare", "Backups completed, with warnings to check") : t("I tuoi dati sono protetti", "Your data is protected");
  const prossimo = lavori.map((l) => l.prossimo).filter(Boolean).sort()[0];
  const mese = (cron ?? []).filter((e) => e.operazione === "backup" && Date.now() - +new Date(e.inizio) < 30 * 864e5);
  return (
    <>
      <div className="head"><h1>{t("Panoramica", "Overview")}</h1><span className="spacer" /><Link to="/lavori/nuovo"><button className="primary">{t("Nuovo backup", "New backup")}</button></Link></div>
      <ErrorBox error={error} />
      <div className={`health ${ko ? "danger" : classe}`}>
        <div className="dot" aria-hidden>{ko || classe ? "!" : "✓"}</div>
        <div><strong>{titolo}</strong><span>{prossimo ? t(`Prossimo backup: ${quando(prossimo)}`, `Next backup: ${quando(prossimo)}`) : t("Nessun backup pianificato", "No backup scheduled")}</span></div>
        {mese.length > 0 && (
          <dl>
            <div><dt>{t("Backup in 30 giorni", "Backups in 30 days")}</dt><dd>{mese.length}</dd></div>
            <div><dt>{t("Dati scritti", "Data written")}</dt><dd>{dim(mese.reduce((s, e) => s + e.byte_scritti, 0))}</dd></div>
          </dl>
        )}
      </div>
      <InCorso onFine={fine} />
      <div className="panel">
        {lavori.map((l) => <RigaLavoro key={l.lavoro.id} l={l} cron={cron ?? []} onChange={fine} />)}
        {!lavori.length && <div className="empty">{t("Scegli cosa salvare e dove: bastano due minuti.", "Choose what to save and where: it takes two minutes.")}</div>}
      </div>
    </>
  );
}
