import { useState } from "react";
import { Link } from "react-router-dom";
import { t } from "../i18n";
import { api, apriUrl, conferma, errMsg, scegliCartella } from "../lib/api";
import { ErrorBox, Notice, useLoad } from "../components/ui";
import { InCorso } from "../components/InCorso";
import { useStato } from "../session";

export default function Disaster() {
  const { stato } = useStato();
  const [lavori] = useLoad(api.lavori, []);
  const [id, setId] = useState("");
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const scelto = id || lavori?.[0]?.lavoro.id || "";
  const kit = async () => {
    const c = await scegliCartella(t("Dove creare il kit (meglio una chiavetta USB)", "Where to create the kit (preferably a USB stick)"));
    if (!c) return;
    setError(""); setNotice("");
    api.kit(scelto, c).then((p) => setNotice(t(`Kit creato in ${p}. Conservalo lontano dal computer.`, `Kit created in ${p}. Keep it away from the computer.`))).catch((e) => setError(errMsg(e)));
  };
  const immagine = async () => {
    const c = await scegliCartella(t("Disco esterno o cartella di rete per l'immagine", "External drive or network folder for the image"));
    if (!c || !(await conferma(t(`Windows creerà un'immagine di tutto il sistema in ${c}. Può richiedere ore. Continuare?`, `Windows will create an image of the whole system in ${c}. It may take hours. Continue?`)))) return;
    setError("");
    api.immagineWindows(c).then(() => setNotice(t("Immagine avviata: l'esito compare nella Cronologia.", "Image started: the result will appear in History."))).catch((e) => setError(errMsg(e)));
  };
  return (
    <>
      <div className="head"><h1>Disaster recovery</h1></div>
      <p className="muted" style={{ marginTop: 0 }}>{t("Se il computer si rompe, viene rubato o colpito da un virus, qui trovi ciò che serve per ripartire.", "If the computer breaks, is stolen or hit by a virus, here is what you need to get going again.")}</p>
      <ErrorBox error={error} /><Notice>{notice}</Notice><InCorso />

      <div className="panel">
        <h2>{t("Kit di emergenza", "Emergency kit")}</h2>
        <p style={{ marginTop: 0 }}>{t("Una cartella con il programma pronto all'uso, la scheda del computer (dischi, rete, programmi installati) e le istruzioni passo per passo. Funziona su un computer nuovo senza installare nulla.",
          "A folder with the ready-to-run program, the computer sheet (disks, network, installed programs) and step-by-step instructions. It works on a new computer without installing anything.")}</p>
        <div className="row">
          <select aria-label={t("Backup", "Backup")} style={{ width: 260 }} value={scelto} onChange={(e) => setId(e.target.value)}>{lavori?.map((l) => <option key={l.lavoro.id} value={l.lavoro.id}>{l.lavoro.nome}</option>)}</select>
          <button className="primary" disabled={!scelto} onClick={kit}>{t("Crea il kit", "Create the kit")}</button>
        </div>
      </div>

      <div className="panel">
        <h2>{t("ISO avviabile", "Bootable ISO")}</h2>
        <p style={{ marginTop: 0 }}>{t("Un sistema completo con Universal Backup, da mettere su una chiavetta. Accende un PC che non parte più, collega dischi e NAS, salva l'immagine del disco e la riscrive su un disco nuovo.",
          "A complete system with Universal Backup, to put on a USB stick. It starts a PC that no longer boots, connects drives and NAS, saves an image of the disk and writes it back to a new one.")}</p>
        <button onClick={() => apriUrl(t("https://wolmuti.com/it/universal-backup/", "https://wolmuti.com/en/universal-backup-en/"))}>{t("Scarica la ISO", "Download the ISO")}</button>
        <p className="muted small" style={{ marginBottom: 0 }}>{t("Per PC con processore Intel o AMD (64 bit). Scrivila sulla chiavetta con Rufus o balenaEtcher.", "For PCs with an Intel or AMD processor (64-bit). Write it to the USB stick with Rufus or balenaEtcher.")}</p>
      </div>

      <div className="panel">
        <h2>{t("Copia dell'intero computer", "Copy of the whole computer")}</h2>
        {stato.os !== "macos" ? (
          <>
            <p style={{ marginTop: 0 }}>{t("Salva tutti i dischi, sistema e programmi compresi. Si può pianificare come ogni altro backup e si ripristina avviando il computer dalla ISO.",
              "Saves all disks, including system and programs. It can be scheduled like any other backup and is restored by starting the computer from the ISO.")}</p>
            <Link to="/lavori/nuovo?origine=computer"><button className="primary">{t("Crea backup dell'intero computer", "Create a backup of the entire computer")}</button></Link>
            {stato.os === "windows" && (
              <details style={{ marginTop: 14 }}>
                <summary>{t("In alternativa: immagine con lo strumento di Windows", "Alternatively: image with the Windows tool")}</summary>
                <p>{t("Si ripristina su un disco vuoto dall'ambiente di ripristino di Windows (Risoluzione dei problemi, Ripristino immagine del sistema). Richiede il programma aperto come amministratore.",
                  "It is restored to an empty disk from the Windows recovery environment (Troubleshoot, System Image Recovery). It requires the program opened as administrator.")}</p>
                <button disabled={!stato.amministratore} onClick={immagine}>{t("Crea immagine di Windows", "Create Windows image")}</button>
              </details>
            )}
          </>
        ) : (
          <p style={{ margin: 0 }}>{t("Su Mac il sistema si reinstalla da macOS Recovery (tieni premuto il tasto di accensione, o Comando-R sui Mac Intel). Poi apri il kit di emergenza e ripristina i tuoi file.",
            "On a Mac the system is reinstalled from macOS Recovery (hold the power button, or Command-R on Intel Macs). Then open the emergency kit and restore your files.")}</p>
        )}
      </div>

      <div className="panel">
        <h2>{t("Come ripartire su un computer nuovo", "How to start again on a new computer")}</h2>
        <ol className="steps">
          <li>{t("Collega il disco dei backup e la chiavetta con il kit.", "Connect the backup drive and the USB stick with the kit.")}</li>
          <li>{t("Apri Universal Backup dalla cartella del kit.", "Open Universal Backup from the kit folder.")}</li>
          <li>{t("Vai in Ripristino, premi «Apri da disco» e scegli la cartella del backup.", "Go to Restore, press “Open from disk” and choose the backup folder.")}</li>
          <li>{t("Inserisci la password, se il backup è protetto, e premi Ripristina.", "Enter the password, if the backup is protected, and press Restore.")}</li>
        </ol>
        <p className="muted small" style={{ marginBottom: 0 }}>{t("Fai una prova di ripristino ogni tanto: un backup mai provato è solo una speranza.", "Try a restore now and then: a backup never tested is only a hope.")}</p>
      </div>
    </>
  );
}
