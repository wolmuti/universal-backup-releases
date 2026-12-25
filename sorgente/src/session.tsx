import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import logo from "./assets/wolmuti.png";
import { ErrorBox } from "./components/ui";
import { lang, setLang, t } from "./i18n";
import { api, errMsg, type Stato } from "./lib/api";
import condizioniIt from "../legal/CONDIZIONI-IT.txt?raw";
import conditionsEn from "../legal/CONDITIONS-EN.txt?raw";

const Ctx = createContext<{ stato: Stato; ricarica: () => void } | null>(null);
export const useStato = () => useContext(Ctx)!;
export const testoCondizioni = () => (lang() === "it" ? condizioniIt : conditionsEn);

export function LangSwitch() {
  return (
    <span className="seg">
      <button className={lang() === "it" ? "on" : ""} onClick={() => setLang("it")}>IT</button>
      <button className={lang() === "en" ? "on" : ""} onClick={() => setLang("en")}>EN</button>
    </span>
  );
}

export function Sessione({ children }: { children: ReactNode }) {
  const [stato, setStato] = useState<Stato>();
  const [error, setError] = useState("");
  const ricarica = () => { api.stato().then(setStato).catch((e) => setError(errMsg(e))); };
  useEffect(() => { api.lingua(lang()).catch(() => {}).finally(ricarica); }, []);
  if (!stato) return <div className="gate">{error ? <div><ErrorBox error={error} /></div> : null}</div>;
  if (!stato.condizioni_accettate) return <Condizioni onDone={ricarica} />;
  return <Ctx.Provider value={{ stato, ricarica }}>{children}</Ctx.Provider>;
}

function Condizioni({ onDone }: { onDone: () => void }) {
  const [a, setA] = useState(false);
  const [b, setB] = useState(false);
  const [uso, setUso] = useState(false);
  const [error, setError] = useState("");
  return (
    <div className="gate">
      <div>
        <div className="logo">
          <img src={logo} alt="wolmuti" />
          <div><strong>Universal Backup</strong> <span className="beta">BETA</span><br /><span className="muted small">by wolmuti</span></div>
          <span style={{ marginLeft: "auto" }}><LangSwitch /></span>
        </div>
        <ErrorBox error={error} />
        <p style={{ marginTop: 0 }}>
          {t("Questa è una versione di prova gratuita: può contenere errori. Finché è in beta non usarla come unica copia dei tuoi dati.",
            "This is a free test version: it may contain bugs. While in beta, do not rely on it as the only copy of your data.")}
        </p>
        <div className="eula" tabIndex={0}>{testoCondizioni()}</div>
        <p className="muted small">
          {t("Il programma non è ancora firmato digitalmente: Windows e macOS possono mostrare un avviso. A ogni installazione o aggiornamento invia un messaggio anonimo per le statistiche (versione, sistema, lingua, paese impostato), disattivabile nelle Impostazioni.",
            "The program is not digitally signed yet: Windows and macOS may show a warning. On every installation or update it sends an anonymous message for statistics (version, system, language, configured country), which can be turned off in Settings.")}
        </p>
        <label className="check"><input type="checkbox" checked={a} onChange={(e) => setA(e.target.checked)} />{t("Ho letto e accetto la licenza e le condizioni della versione beta.", "I have read and accept the license and the beta terms.")}</label>
        <label className="check"><input type="checkbox" checked={b} onChange={(e) => setB(e.target.checked)} />{t("Approvo specificamente, ai sensi degli artt. 1341 e 1342 c.c., le clausole 3, 4, 5, 6, 7, 8, 11, 12 e 13.", "I specifically approve, under articles 1341 and 1342 of the Italian Civil Code, clauses 3, 4, 5, 6, 7, 8, 11, 12 and 13.")}</label>
        <label className="check"><input type="checkbox" checked={uso} onChange={(e) => setUso(e.target.checked)} />{t("Facoltativo: invia statistiche d'uso anonime giornaliere.", "Optional: send daily anonymous usage statistics.")}</label>
        <button className="primary" style={{ marginTop: 10 }} disabled={!a || !b} onClick={() => api.accetta(uso).then(onDone).catch((e) => setError(errMsg(e)))}>
          {t("Accetto e continuo", "Accept and continue")}
        </button>
      </div>
    </div>
  );
}
