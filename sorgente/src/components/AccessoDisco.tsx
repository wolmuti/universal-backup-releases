import { t } from "../i18n";
import { apriUrl } from "../lib/api";
import { useStato } from "../session";

/** Su Mac, finché manca l'«Accesso completo al disco», spiega come concederlo. */
export function AccessoDisco() {
  const { stato, ricarica } = useStato();
  if (stato.accesso_disco) return null;
  return (
    <div className="panel">
      <h2>{t("Permesso per leggere tutti i tuoi file", "Permission to read all your files")}</h2>
      <p style={{ marginTop: 0 }}>{t("macOS protegge alcune cartelle, come Posta, Messaggi e Safari. Per salvarle attiva Universal Backup in Impostazioni di Sistema, Privacy e sicurezza, Accesso completo al disco. Senza questo permesso il backup le salta e te lo segnala.",
        "macOS protects some folders, such as Mail, Messages and Safari. To back them up turn on Universal Backup in System Settings, Privacy & Security, Full Disk Access. Without this permission the backup skips them and tells you.")}</p>
      <div className="row">
        <button className="primary" onClick={() => apriUrl("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")}>{t("Apri le Impostazioni di Sistema", "Open System Settings")}</button>
        <button onClick={() => ricarica()}>{t("Controlla di nuovo", "Check again")}</button>
      </div>
      <p className="muted small" style={{ marginBottom: 0 }}>{t("Se Universal Backup non è nell'elenco aggiungilo con il pulsante +. Dopo un aggiornamento del programma può servire toglierlo e aggiungerlo di nuovo.",
        "If Universal Backup is not in the list add it with the + button. After a program update you may need to remove it and add it again.")}</p>
    </div>
  );
}
