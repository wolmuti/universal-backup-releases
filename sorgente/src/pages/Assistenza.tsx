import { useState } from "react";
import { t } from "../i18n";
import { api, apriCartella, apriUrl, errMsg, salvaCome, type Segnalazione } from "../lib/api";
import { ErrorBox, Notice } from "../components/ui";
import { useStato } from "../session";

const EMAIL = "support@wolmuti.com";

/** Segnalazioni a wolmuti, come in Gestionale Base: invio diretto, programma di posta o file. */
export default function Assistenza() {
  const { stato } = useStato();
  const [f, setF] = useState<Segnalazione>({ tipo: "problema", messaggio: "", nome: "", email: "", includi_log: true });
  const [log, setLog] = useState<string>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const corto = f.messaggio.trim().length < 5;
  const fai = async (g: () => Promise<string | void>) => {
    setBusy(true); setError(""); setNotice("");
    try { setNotice((await g()) ?? ""); } catch (e) { setError(errMsg(e)); } finally { setBusy(false); }
  };
  const invia = () => fai(async () => {
    const n = await api.segnala(f);
    setF({ ...f, messaggio: "" });
    return t(`Grazie! La segnalazione${n ? ` n. ${n}` : ""} è arrivata a wolmuti. Se hai lasciato l'email ti risponderemo lì.`, `Thank you! Your report${n ? ` no. ${n}` : ""} reached wolmuti. If you left your email we will reply there.`);
  });
  const posta = () => fai(async () => {
    const r = await api.testoSegnalazione({ ...f, includi_log: false });
    await apriUrl(`mailto:${EMAIL}?subject=${encodeURIComponent(r.oggetto)}&body=${encodeURIComponent(r.testo.slice(0, 1800))}`);
  });
  const file = () => fai(async () => {
    const p = await salvaCome("segnalazione-universal-backup.txt");
    if (!p) return;
    const r = await api.testoSegnalazione(f);
    await api.salvaTesto(p, `${r.oggetto}\n\n${r.testo}`);
    return t(`Salvata in ${p}. Allegala a un'email per ${EMAIL}.`, `Saved to ${p}. Attach it to an email to ${EMAIL}.`);
  });
  return (
    <>
      <div className="head"><h1>{t("Assistenza e feedback", "Support & feedback")}</h1></div>
      <p className="muted" style={{ marginTop: 0 }}>{t("Il programma è in versione BETA: ogni segnalazione ci aiuta a migliorarlo. I messaggi arrivano a", "The program is in BETA: every report helps us improve it. Messages reach")} <strong>{EMAIL}</strong>.</p>
      <ErrorBox error={error} /><Notice>{notice}</Notice>
      <div className="panel">
        <span className="seg">
          {([["problema", t("Problema o errore", "Problem or bug")], ["feedback", t("Opinione", "Feedback")], ["idea", t("Idea o richiesta", "Idea or request")]] as const).map(([k, n]) =>
            <button key={k} className={f.tipo === k ? "on" : ""} onClick={() => setF({ ...f, tipo: k })}>{n}</button>)}
        </span>
        <div className="grid" style={{ marginTop: 14 }}>
          <label className="field s4">{f.tipo === "problema" ? t("Cosa è successo? Cosa stavi facendo e cosa ti aspettavi?", "What happened? What were you doing and what did you expect?") : t("Il tuo messaggio", "Your message")}
            <textarea rows={6} value={f.messaggio} onChange={(e) => setF({ ...f, messaggio: e.target.value })} /></label>
          <label className="field s2">{t("Il tuo nome (facoltativo)", "Your name (optional)")}<input value={f.nome} onChange={(e) => setF({ ...f, nome: e.target.value })} /></label>
          <label className="field s2">{t("Email per la risposta (facoltativa)", "Email for our reply (optional)")}<input type="email" value={f.email} onChange={(e) => setF({ ...f, email: e.target.value })} /></label>
        </div>
        <label className="check"><input type="checkbox" checked={f.includi_log} onChange={(e) => setF({ ...f, includi_log: e.target.checked })} />{t("Allega il registro degli errori. Può contenere nomi e percorsi di file che non è stato possibile copiare, mai il loro contenuto.", "Attach the error log. It may contain names and paths of files that could not be copied, never their content.")}</label>
        <div className="row" style={{ marginTop: 10 }}>
          <button className="primary" disabled={busy || corto} onClick={invia}>{busy ? t("Invio…", "Sending…") : t("Invia a wolmuti", "Send to wolmuti")}</button>
          <button disabled={busy || corto} onClick={posta}>{t("Usa il mio programma di posta", "Use my email program")}</button>
          <button disabled={busy || corto} onClick={file}>{t("Salva su file…", "Save to file…")}</button>
        </div>
      </div>
      <div className="panel">
        <h2>{t("Registro degli errori", "Error log")}</h2>
        <div className="row">
          <button onClick={() => fai(async () => setLog((await api.registro()) || t("Il registro è vuoto.", "The log is empty.")))}>{t("Mostra", "Show")}</button>
          <button onClick={() => apriCartella(stato.registro)}>{t("Apri la cartella", "Open the folder")}</button>
        </div>
        {log !== undefined && <pre className="log">{log}</pre>}
      </div>
    </>
  );
}
