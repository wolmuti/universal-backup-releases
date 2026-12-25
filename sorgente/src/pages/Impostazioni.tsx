import { useState } from "react";
import { t } from "../i18n";
import { api, apriCartella, errMsg, type Aggiornamento } from "../lib/api";
import { AggiornaButton } from "../components/AggiornaButton";
import { AccessoDisco } from "../components/AccessoDisco";
import { ErrorBox } from "../components/ui";
import { LangSwitch, testoCondizioni, useStato } from "../session";

export default function Impostazioni() {
  const { stato, ricarica } = useStato();
  const [agg, setAgg] = useState<Aggiornamento | null>();
  const [error, setError] = useState("");
  const [cond, setCond] = useState(false);
  const [attesa, setAttesa] = useState(false);
  const dove = stato.os === "windows" ? t("vicino all'ora", "next to the clock") : stato.os === "macos" ? t("nella barra dei menu", "in the menu bar") : t("nel pannello", "in the panel");
  const fai = (p: Promise<unknown>) => { setError(""); p.then(ricarica).catch((e) => setError(errMsg(e))); };
  return (
    <>
      <div className="head"><h1>{t("Impostazioni", "Settings")}</h1></div>
      <ErrorBox error={error} />
      <AccessoDisco />
      <div className="panel">
        <h2>{t("Aggiornamenti", "Updates")}</h2>
        <div className="row">
          <span>{t("Versione installata", "Installed version")}: <strong>{stato.versione}</strong>{stato.portatile ? t(" (portatile)", " (portable)") : ""}</span>
          {agg ? <><span>{t("Disponibile", "Available")}: <strong>{agg.versione}</strong></span><AggiornaButton agg={agg} /></>
            : <button onClick={() => { setError(""); api.cercaAggiornamento().then(setAgg).catch((e) => setError(errMsg(e))); }}>{t("Cerca aggiornamenti", "Check for updates")}</button>}
          {agg === null && <span className="muted">{t("Hai già la versione più recente.", "You already have the latest version.")}</span>}
        </div>
      </div>
      <div className="panel">
        <h2>{t("Generali", "General")}</h2>
        <div className="row"><span>{t("Lingua", "Language")}</span><LangSwitch /></div>
        <div className="row small muted path" style={{ marginTop: 8 }}>{t("Dati del programma", "Program data")}: {stato.cartella_dati} <button className="link" onClick={() => apriCartella(stato.cartella_dati)}>{t("Apri", "Open")}</button></div>
      </div>
      <div className="panel">
        <h2>{t("Backup automatici", "Automatic backups")}</h2>
        {stato.portatile ? <p style={{ margin: 0 }} className="muted">{t("La versione portatile esegue i backup pianificati finché resta aperta, anche solo come icona. Per averli sempre usa la versione da installare.", "The portable version runs scheduled backups as long as it stays open, even just as an icon. To always have them use the installable version.")}</p> : <>
          <label className="check"><input type="checkbox" checked={stato.servizio !== "no"} disabled={attesa} onChange={(e) => { setAttesa(true); fai(api.servizio(e.target.checked).finally(() => setAttesa(false))); }} />
            <span>{t("Servizio sempre attivo", "Always-on service")}<br /><span className="small muted">{attesa ? t("Un momento…", "One moment…")
              : stato.servizio === "attivo" ? t("Attivo: i backup partono da soli dall'accensione del computer, anche senza accesso e con il programma chiuso.", "Active: backups start on their own from power-on, even without signing in and with the program closed.")
              : stato.servizio === "accesso" ? t("Attivo dopo l'accesso al computer, anche con il programma chiuso.", "Active after you sign in, even with the program closed.")
              : t("Non attivo: i backup pianificati partono solo con il programma aperto.", "Not active: scheduled backups run only while the program is open.")}</span></span></label>
          {stato.servizio !== "no" && stato.solo_con_accesso.length > 0 && <p className="small muted" style={{ margin: "0 0 10px 24px" }}>{t("Partono solo dopo l'accesso al computer", "These run only after you sign in")}: {stato.solo_con_accesso.join(", ")}. {t("Riaprili con «Modifica» e salvali per autorizzare il servizio; se la destinazione è un NAS, indica anche utente e password.", "Open them with “Edit” and save them to authorise the service; if the destination is a NAS, also enter user and password.")}</p>}
          <label className="check"><input type="checkbox" checked={stato.avvio_automatico} onChange={(e) => fai(api.avvioAutomatico(e.target.checked))} />
            {t(`Mostra l'icona ${dove} appena accedo al computer`, `Show the icon ${dove} as soon as I sign in`)}</label>
        </>}
      </div>
      <div className="panel">
        <h2>{t("Quando chiudi la finestra con la X", "When you close the window with the X")}</h2>
        <label className="check"><input type="radio" name="chiusura" checked={!stato.chiudi_esce} onChange={() => fai(api.chiusura(false))} />{t(`Il programma resta attivo, con la sua icona ${dove}`, `The program stays active, with its icon ${dove}`)}</label>
        <label className="check"><input type="radio" name="chiusura" checked={stato.chiudi_esce} onChange={() => fai(api.chiusura(true))} />{t("Il programma si chiude", "The program closes")}</label>
        <button style={{ marginTop: 6 }} onClick={() => api.esci()}>{t("Esci adesso", "Quit now")}</button>
      </div>
      <div className="panel">
        <h2>{t("Console centrale", "Central console")}</h2>
        <p style={{ margin: 0 }} className="muted">{t("In arrivo: da una sola console potrai controllare i backup di tutti i tuoi computer. Questa versione è già predisposta e per ora non invia nulla.",
          "Coming later: a single console to check the backups of all your computers. This version is already prepared for it and sends nothing for now.")}</p>
      </div>
      <div className="panel">
        <h2>{t("Statistiche", "Statistics")}</h2>
        <label className="check"><input type="checkbox" checked={stato.statistiche_installazione} onChange={(e) => fai(api.statistiche(e.target.checked, stato.statistiche_uso))} />{t("Messaggio anonimo a ogni installazione o aggiornamento (versione, sistema, lingua, paese impostato)", "Anonymous message on every installation or update (version, system, language, configured country)")}</label>
        <label className="check"><input type="checkbox" checked={stato.statistiche_uso} onChange={(e) => fai(api.statistiche(stato.statistiche_installazione, e.target.checked))} />{t("Statistiche d'uso giornaliere con un codice casuale. Se le disattivi, il codice viene cancellato anche dal server.", "Daily usage statistics with a random code. If you turn them off, the code is also deleted from the server.")}</label>
        <p className="small muted" style={{ marginBottom: 0 }}>{t("Nomi, percorsi e contenuto dei tuoi file non vengono mai inviati.", "Names, paths and content of your files are never sent.")}</p>
      </div>
      <div className="panel">
        <h2>{t("Licenza e condizioni della beta", "License and beta terms")}</h2>
        <button onClick={() => setCond(!cond)}>{cond ? t("Nascondi", "Hide") : t("Leggi le condizioni", "Read the terms")}</button>
        {cond && <div className="eula" style={{ marginTop: 12 }}>{testoCondizioni()}</div>}
      </div>
    </>
  );
}
