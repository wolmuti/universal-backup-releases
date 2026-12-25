import { useEffect, useState } from "react";
import { t } from "../i18n";
import { api, errMsg, type Smtp } from "../lib/api";
import { ErrorBox, Notice } from "../components/ui";

export default function Notifiche() {
  const [s, setS] = useState<Smtp>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => { api.smtp().then(setS).catch((e) => setError(errMsg(e))); }, []);
  if (!s) return <ErrorBox error={error} />;
  const set = (x: Partial<Smtp>) => setS({ ...s, ...x });
  const fai = async (f: () => Promise<void>, ok: string) => {
    setBusy(true); setError(""); setNotice("");
    try { await f(); setNotice(ok); } catch (e) { setError(errMsg(e)); } finally { setBusy(false); }
  };
  const pronto = s.server.trim() && s.mittente.includes("@") && s.destinatari.includes("@");
  return (
    <>
      <div className="head"><h1>{t("Notifiche email", "Email notifications")}</h1></div>
      <ErrorBox error={error} /><Notice>{notice}</Notice>
      <div className="panel">
        <label className="check"><input type="checkbox" checked={s.attivo} onChange={(e) => set({ attivo: e.target.checked })} />{t("Invia un'email con l'esito dei backup", "Send an email with the backup result")}</label>
        <div className="grid" style={{ marginTop: 10 }}>
          <label className="field s2">{t("Server SMTP", "SMTP server")}<input value={s.server} placeholder="smtp.esempio.it" onChange={(e) => set({ server: e.target.value })} /></label>
          <label className="field">{t("Sicurezza", "Security")}
            <select value={s.sicurezza} onChange={(e) => { const v = e.target.value as Smtp["sicurezza"]; set({ sicurezza: v, porta: v === "tls" ? 465 : v === "starttls" ? 587 : 25 }); }}>
              <option value="starttls">STARTTLS</option><option value="tls">SSL/TLS</option><option value="nessuna">{t("Nessuna", "None")}</option>
            </select>
          </label>
          <label className="field">{t("Porta", "Port")}<input type="number" value={s.porta} onChange={(e) => set({ porta: +e.target.value })} /></label>
          <label className="field s2">{t("Utente", "User")}<input autoComplete="off" value={s.utente} onChange={(e) => set({ utente: e.target.value })} /></label>
          <label className="field s2">{t("Password", "Password")}<input type="password" autoComplete="new-password" value={s.password} placeholder={s.password_salvata ? t("salvata (scrivi per cambiarla)", "saved (type to change it)") : ""} onChange={(e) => set({ password: e.target.value })} /></label>
          <label className="field s2">{t("Mittente", "From")}<input type="email" value={s.mittente} onChange={(e) => set({ mittente: e.target.value })} /></label>
          <label className="field s2">{t("Destinatari (separati da virgola)", "Recipients (comma separated)")}<input value={s.destinatari} onChange={(e) => set({ destinatari: e.target.value })} /></label>
        </div>
        {s.sicurezza === "nessuna" && <p className="small" style={{ color: "var(--danger)" }}>{t("Senza cifratura la password viaggia in chiaro: usalo solo con un server nella tua rete.", "Without encryption the password travels in clear text: use it only with a server on your own network.")}</p>}
        <p className="small muted">{t("Con Gmail e Outlook serve una «password per le app», creata nelle impostazioni di sicurezza dell'account.", "Gmail and Outlook need an “app password”, created in the account security settings.")}</p>
        <label className="check"><input type="checkbox" checked={s.notifica_desktop} onChange={(e) => set({ notifica_desktop: e.target.checked })} />{t("Mostra anche un avviso sul computer", "Also show a notification on the computer")}</label>
        <div className="row" style={{ marginTop: 12 }}>
          <button className="primary" disabled={busy || (s.attivo && !pronto)} onClick={() => fai(async () => { await api.smtpSalva(s); setS(await api.smtp()); }, t("Impostazioni salvate.", "Settings saved."))}>{t("Salva", "Save")}</button>
          <button disabled={busy || !pronto} onClick={() => fai(async () => { await api.smtpSalva(s); setS(await api.smtp()); await api.smtpProva(s); }, t(`Impostazioni salvate, email di prova inviata a ${s.destinatari}.`, `Settings saved, test email sent to ${s.destinatari}.`))}>{busy ? t("Attendi…", "Please wait…") : t("Invia email di prova", "Send test email")}</button>
        </div>
      </div>
      <p className="muted small">{t("Per ogni backup scegli tu se ricevere sempre l'email o solo in caso di problemi.", "For each backup you choose whether to always get the email or only when there is a problem.")}</p>
    </>
  );
}
