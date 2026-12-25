import { useState } from "react";
import { t } from "../i18n";
import { api, apriUrl, errMsg, type Aggiornamento } from "../lib/api";

/** «Aggiorna ora»: scarica il pacchetto firmato, lo installa e riavvia. Per .deb e .rpm apre la pagina di download. */
export function AggiornaButton({ agg }: { agg: Aggiornamento }) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  if (!agg.automatico || error)
    return (
      <span className="row">
        {error && <span className="small">{t("Aggiornamento automatico non riuscito", "Automatic update failed")}: {error}</span>}
        <button className="primary" onClick={() => apriUrl(agg.pagina || "https://wolmuti.com")}>{t("Scarica da wolmuti.com", "Download from wolmuti.com")}</button>
      </span>
    );
  return (
    <button className="primary" disabled={busy} onClick={() => { setBusy(true); api.installaAggiornamento().catch((e) => setError(errMsg(e))).finally(() => setBusy(false)); }}>
      {busy ? t("Scarico e installo…", "Downloading and installing…") : t("Aggiorna ora", "Update now")}
    </button>
  );
}
