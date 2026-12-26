import { useState } from "react";
import { t } from "../i18n";
import { api, type Esecuzione } from "../lib/api";
import { ErrorBox, EsitoBadge, TipoBadge, dataOra, dim, durata, num, useLoad } from "../components/ui";

const nomeOp = (o: Esecuzione["operazione"]) => ({ backup: "Backup", ripristino: t("Ripristino", "Restore"), verifica: t("Verifica", "Check"), clonazione: t("Clonazione", "Clone") })[o];

export default function Cronologia() {
  const [righe, , error] = useLoad(api.cronologia, []);
  const [aperta, setAperta] = useState("");
  return (
    <>
      <div className="head"><h1>{t("Cronologia", "History")}</h1></div>
      <ErrorBox error={error} />
      {righe && (
        <div className="panel">
          <table>
            <thead><tr><th>{t("Quando", "When")}</th><th>{t("Operazione", "Operation")}</th><th>{t("Esito", "Result")}</th><th className="num">{t("File copiati", "Files copied")}</th><th className="num">{t("Scritti", "Written")}</th><th className="num">{t("Durata", "Duration")}</th></tr></thead>
            <tbody>
              {righe.map((e) => (
                <tr key={e.id}>
                  <td>{dataOra(e.inizio)}</td>
                  <td>{nomeOp(e.operazione)} · {e.nome} <TipoBadge tipo={e.tipo} />
                    {aperta === e.id && <pre className="log">{e.messaggi.join("\n")}</pre>}
                  </td>
                  <td><EsitoBadge esito={e.esito} />{e.messaggi.length > 0 && <div><button className="link small" onClick={() => setAperta(aperta === e.id ? "" : e.id)}>{t("Dettagli", "Details")}</button></div>}</td>
                  <td className="num">{num(e.file_copiati)}</td><td className="num">{dim(e.byte_scritti)}</td><td className="num">{durata(e.inizio, e.fine)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {!righe.length && <div className="empty">{t("Qui compariranno backup, verifiche e ripristini.", "Backups, checks and restores will appear here.")}</div>}
        </div>
      )}
    </>
  );
}
