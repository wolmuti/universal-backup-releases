import { useEffect, useState } from "react";
import { HashRouter, Link, NavLink, Route, Routes } from "react-router-dom";
import logo from "./assets/wolmuti.png";
import { t } from "./i18n";
import { api, isTauri, type Aggiornamento as Agg } from "./lib/api";
import { Sessione, useStato } from "./session";
import { Icona } from "./components/Icona";
import { AggiornaButton } from "./components/AggiornaButton";
import Panoramica from "./pages/Panoramica";
import Lavori from "./pages/Lavori";
import EditorLavoro from "./pages/EditorLavoro";
import Ripristino from "./pages/Ripristino";
import Clona from "./pages/Clona";
import Disaster from "./pages/Disaster";
import Cronologia from "./pages/Cronologia";
import Notifiche from "./pages/Notifiche";
import Impostazioni from "./pages/Impostazioni";
import Assistenza from "./pages/Assistenza";

export default function App() {
  return <Sessione><Principale /></Sessione>;
}

function Principale() {
  const { stato } = useStato();
  const [agg, setAgg] = useState<Agg | null>(null);
  useEffect(() => { if (isTauri()) api.cercaAggiornamento().then(setAgg).catch(() => {}); }, []);
  return (
    <HashRouter>
      <div className="app">
        <aside className="sidebar">
          <div className="brand">
            <img src={logo} alt="wolmuti" />
            <div><strong>Universal Backup</strong><small>by wolmuti</small></div>
          </div>
          <nav>
            <NavLink to="/" end><Icona nome="casa" />{t("Panoramica", "Overview")}</NavLink>
            <NavLink to="/lavori"><Icona nome="backup" />{t("Backup", "Backups")}</NavLink>
            <NavLink to="/ripristino"><Icona nome="ripristino" />{t("Ripristino", "Restore")}</NavLink>
            <NavLink to="/clona"><Icona nome="clona" />{t("Clona disco", "Clone disk")}</NavLink>
            <NavLink to="/disaster"><Icona nome="emergenza" />Disaster recovery</NavLink>
            <hr />
            <NavLink to="/cronologia"><Icona nome="cronologia" />{t("Cronologia", "History")}</NavLink>
            <NavLink to="/notifiche"><Icona nome="posta" />{t("Notifiche email", "Email notifications")}</NavLink>
            <NavLink to="/impostazioni"><Icona nome="impostazioni" />{t("Impostazioni", "Settings")}</NavLink>
            <NavLink to="/assistenza"><Icona nome="assistenza" />{t("Assistenza e feedback", "Support & feedback")}</NavLink>
          </nav>
          <div className="by">
            {stato.computer}<br />v{stato.versione}{stato.portatile ? t(" · portatile", " · portable") : ""} <span className="beta">BETA</span>
          </div>
        </aside>
        <div className="col">
          <div className="beta-bar">
            <span>{t("Versione di prova gratuita: può contenere errori. Tieni anche un'altra copia dei dati.", "Free test version: it may contain bugs. Keep another copy of your data.")}</span>
            <Link to="/assistenza">{t("Invia feedback", "Send feedback")}</Link>
          </div>
          {agg && (
            <div className="update-bar">
              <span>{t("È disponibile la versione", "New version available:")} <strong>{agg.versione}</strong></span>
              <AggiornaButton agg={agg} />
              <button style={{ marginLeft: "auto" }} onClick={() => setAgg(null)}>{t("Più tardi", "Later")}</button>
            </div>
          )}
          <main>
            <Routes>
              <Route path="/" element={<Panoramica />} />
              <Route path="/lavori" element={<Lavori />} />
              <Route path="/lavori/:id" element={<EditorLavoro />} />
              <Route path="/ripristino" element={<Ripristino />} />
              <Route path="/clona" element={<Clona />} />
              <Route path="/disaster" element={<Disaster />} />
              <Route path="/cronologia" element={<Cronologia />} />
              <Route path="/notifiche" element={<Notifiche />} />
              <Route path="/impostazioni" element={<Impostazioni />} />
              <Route path="/assistenza" element={<Assistenza />} />
            </Routes>
          </main>
        </div>
      </div>
    </HashRouter>
  );
}
