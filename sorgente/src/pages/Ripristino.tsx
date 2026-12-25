import { useCallback, useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { t } from "../i18n";
import { DENTRO, api, conferma, errMsg, scegliCartella, type Archivio, type Disco, type LavoroStato, type Partizione, type Voce } from "../lib/api";
import { InCorso } from "../components/InCorso";
import { ErrorBox, Notice, TipoBadge, dataOra, dim, num, quando } from "../components/ui";

/** Percorso da mostrare: dentro un disco si toglie il numero interno della partizione. */
const leggibile = (p: string) => (p.includes(DENTRO) ? p.split(DENTRO)[1].replace(/^\d+/, "") : p);

export default function Ripristino() {
  const [q, setQ] = useSearchParams();
  const percorso = q.get("archivio") ?? "";
  const [lavori, setLavori] = useState<LavoroStato[]>([]);
  const [arch, setArch] = useState<Archivio>();
  const [pw, setPw] = useState("");
  const [punto, setPunto] = useState("");
  const [dir, setDir] = useState<{ percorso: string; nome: string }[]>([]);
  const [voci, setVoci] = useState<Voce[]>([]);
  const [testo, setTesto] = useState("");
  const [parziale, setParziale] = useState(false);
  const [cerco, setCerco] = useState(false);
  const [sel, setSel] = useState<Voce[]>([]);
  const [dest, setDest] = useState("");
  const [conflitto, setConflitto] = useState("rinomina");
  const [dischi, setDischi] = useState<Disco[]>([]);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => { api.lavori().then(setLavori).catch((e) => setError(errMsg(e))); }, []);
  const apri = useCallback((p: string, password: string) => {
    setError("");
    api.archivio(p, password).then((a) => { setArch(a); if (!a.bloccato) setPunto(a.punti[0]?.id ?? ""); }).catch((e) => setError(errMsg(e)));
  }, []);
  useEffect(() => { setArch(undefined); setSel([]); setDir([]); setPunto(""); setVoci([]); setTesto(""); if (percorso) apri(percorso, ""); }, [percorso, apri]);
  useEffect(() => {
    if (!punto) return;
    // Dentro un disco una ricerca può durare diversi secondi: la risposta di una ricerca superata si scarta.
    let vale = true;
    const i = setTimeout(() => {
      const qui = dir[dir.length - 1]?.percorso ?? "", cerca = testo.trim();
      const r = cerca.length > 1 ? api.cerca(percorso, punto, qui, cerca) : api.elenca(percorso, punto, qui).then((v): [Voce[], boolean] => [v, true]);
      setCerco(true); setError("");
      r.then(([v, tutto]) => { if (vale) { setVoci(v); setParziale(!tutto); } }).catch((e) => { if (vale) { setVoci([]); setError(errMsg(e)); } }).finally(() => { if (vale) setCerco(false); });
    }, testo ? 400 : 0);
    return () => { vale = false; clearTimeout(i); };
  }, [percorso, punto, dir, testo]);

  const disco = arch?.origine === "disco";
  // Dentro un disco si scelgono file e cartelle; fuori, il disco intero da riscrivere.
  const dentro = disco && (dir.length > 0 || testo.trim().length > 1);
  const immagine = disco && !dentro;
  useEffect(() => { setSel([]); }, [dentro]);
  useEffect(() => { if (disco) api.dischi(percorso).then(setDischi).catch(() => {}); }, [disco, percorso]);
  const daScrivere = sel.length === 1 ? sel[0] : voci.length === 1 ? voci[0] : undefined;
  // Un disco si scrive su un disco, una partizione su una partizione.
  const bersagli: Partizione[] = !daScrivere ? [] : daScrivere.immagine === "partizione" ? dischi.flatMap((d) => d.partizioni.map((p) => ({ ...p, nome: `${d.nome}, ${p.nome}` }))) : dischi;
  const scriviSu = async (d: Partizione) => {
    if (!daScrivere) return;
    setError(""); setNotice("");
    if (await conferma(t(`TUTTO il contenuto di «${d.nome}» (${dim(d.byte)}) verrà cancellato e sostituito con «${daScrivere.nome}». Continuare?`, `ALL the content of “${d.nome}” (${dim(d.byte)}) will be erased and replaced with “${daScrivere.nome}”. Continue?`)))
      api.scriviImmagine(percorso, punto, daScrivere.percorso, d.percorso).then(() => setNotice(t("Scrittura avviata: non spegnere il computer.", "Writing has started: do not turn off the computer."))).catch((e) => setError(errMsg(e)));
  };
  const scelto = arch?.punti.find((p) => p.id === punto);
  const tutto = !sel.length;
  const ripristina = async () => {
    setError(""); setNotice("");
    let dove = dest;
    if (dentro && !dove) {
      dove = (await scegliCartella(t("Dove ripristinare", "Where to restore"))) ?? "";
      if (!dove) return;
      setDest(dove);
    }
    if (!dove && conflitto === "sovrascrivi" && !(await conferma(t("I file attuali verranno sostituiti con quelli del backup. Continuare?", "Current files will be replaced with those from the backup. Continue?")))) return;
    api.ripristina({ percorso, punto, selezione: sel.map((v) => v.percorso), destinazione: dove, conflitto })
      .then(() => setNotice(t("Ripristino avviato: l'esito compare nella Cronologia.", "Restore started: the result will appear in History."))).catch((e) => setError(errMsg(e)));
  };
  const cambia = (v: Voce) => setSel((s) => (s.some((x) => x.percorso === v.percorso) ? s.filter((x) => x.percorso !== v.percorso) : [...s, v]));

  return (
    <>
      <div className="head">
        <h1>{t("Ripristino", "Restore")}</h1><span className="spacer" />
        <select aria-label={t("Archivio", "Archive")} style={{ width: 260 }} value={lavori.some((l) => l.archivio === percorso) ? percorso : ""} onChange={(e) => setQ(e.target.value ? { archivio: e.target.value } : {})}>
          <option value="">{percorso && !lavori.some((l) => l.archivio === percorso) ? percorso : t("Scegli un backup…", "Choose a backup…")}</option>
          {lavori.map((l) => <option key={l.archivio} value={l.archivio}>{l.lavoro.nome}</option>)}
        </select>
        <button onClick={async () => { const c = await scegliCartella(t("Cartella del backup", "Backup folder")); if (c) setQ({ archivio: c }); }}>{t("Apri da disco…", "Open from disk…")}</button>
      </div>
      <ErrorBox error={error} /><Notice>{notice}</Notice><InCorso />
      {!percorso && <div className="panel empty">{t("Scegli un backup, oppure apri la cartella di un backup fatto su un altro computer.", "Choose a backup, or open the folder of a backup made on another computer.")}</div>}
      {arch?.bloccato && (
        <div className="panel">
          <h2>{t("Questo backup è protetto da password", "This backup is password protected")}</h2>
          <form className="row" onSubmit={(e) => { e.preventDefault(); apri(percorso, pw); }}>
            <input type="password" aria-label="Password" autoFocus style={{ maxWidth: 300 }} value={pw} onChange={(e) => setPw(e.target.value)} /><button className="primary">{t("Apri", "Open")}</button>
          </form>
        </div>
      )}
      {arch && !arch.bloccato && (
        <div className="restore">
          <div className="panel" style={{ padding: 10 }}>
            <ul className="points">
              {arch.punti.map((p) => (
                <li key={p.id} className={p.tipo}><button className={p.id === punto ? "on" : ""} onClick={() => { setPunto(p.id); setSel([]); setDir([]); }}>
                  <strong>{quando(p.data)}</strong><br /><TipoBadge tipo={p.tipo} /> <span className="small muted">{dim(p.byte_scritti)}</span>
                </button></li>
              ))}
              {!arch.punti.length && <li className="empty">{t("Nessun backup in questa cartella.", "No backup in this folder.")}</li>}
            </ul>
          </div>
          {scelto && (
            <div>
              <div className="panel">
                <div className="row">
                  <div><h2 style={{ margin: 0 }}>{disco ? t("Dischi al", "Disks as of") : t("File al", "Files as of")} {dataOra(scelto.data)}</h2><span className="small muted">{!disco && <>{num(scelto.file)} {t("file", "files")}, </>}{dim(scelto.byte)} · {scelto.computer}{scelto.protetto_fino && new Date(scelto.protetto_fino) > new Date() && t(` · immutabile fino al ${dataOra(scelto.protetto_fino)}`, ` · immutable until ${dataOra(scelto.protetto_fino)}`)}</span></div>
                  <span className="spacer" />
                  {<input aria-label={t("Cerca un file", "Search a file")} style={{ width: 200 }} placeholder={t("Cerca un file…", "Search a file…")} value={testo} onChange={(e) => setTesto(e.target.value)} />}
                </div>
                {!testo && <div className="crumbs small">
                  <button className="link" onClick={() => setDir([])}>{t("Tutto il backup", "Whole backup")}</button>
                  {dir.map((d, i) => <span key={d.percorso}>› <button className="link" onClick={() => setDir(dir.slice(0, i + 1))}>{d.nome}</button></span>)}
                </div>}
                <table style={{ marginTop: testo ? 10 : 0 }}>
                  <tbody>
                    {voci.map((v) => (
                      <tr key={v.percorso}>
                        <td style={{ width: 30 }}><input type="checkbox" aria-label={v.nome} checked={sel.some((s) => s.percorso === v.percorso)} onChange={() => cambia(v)} /></td>
                        <td className="path">{v.cartella || v.immagine ? <button className="link" onClick={() => { setTesto(""); setDir([...dir, { percorso: v.percorso, nome: v.nome }]); }}>{v.immagine ? "💽" : "📁"} {v.nome}</button> : v.nome}{testo && <div className="small muted">{leggibile(v.percorso)}</div>}</td>
                        <td className="num">{v.cartella ? "" : dataOra(v.modificato)}</td><td className="num">{disco && v.cartella && !v.byte ? "" : dim(v.byte)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                {cerco && testo && <div className="small muted" role="status">{t("Ricerca in corso…", "Searching…")}</div>}
                {!voci.length && !cerco && <div className="empty">{t("Nessun file trovato.", "No files found.")}</div>}
                {parziale && !cerco && <p className="small muted">{t("Ci sono altri file: scrivi un nome più preciso oppure apri prima la cartella in cui cercare.", "There are more files: type a more precise name or first open the folder to search in.")}</p>}
                {immagine && voci.length > 0 && <p className="small muted" style={{ marginBottom: 0 }}>{t("Apri un disco per recuperare singoli file e cartelle.", "Open a disk to recover single files and folders.")}</p>}
              </div>
              <div className="panel">
                {immagine && (
                  <>
                    <h2>{daScrivere ? t(`Rimetti «${daScrivere.nome}» su`, `Write “${daScrivere.nome}” to`) : t("Rimetti su un disco", "Write to a disk")}</h2>
                    <p className="small muted" style={{ marginTop: 0 }}>{daScrivere
                      ? t("Deve essere grande almeno quanto l'originale. Il suo contenuto viene cancellato.", "It must be at least as large as the original. Its content is erased.")
                      : t("Spunta qui sopra il disco o la partizione da ripristinare, uno alla volta.", "Tick above the disk or partition to restore, one at a time.")}</p>
                    <ul className="disks" style={{ marginBottom: 20 }}>
                      {bersagli.map((d) => {
                        const no = d.archivio ? t("contiene i backup", "holds the backups") : d.sistema ? t("in uso", "in use") : d.byte < daScrivere!.byte ? t("troppo piccolo", "too small") : "";
                        return (
                          <li key={d.percorso} className={`disk ${no ? "off" : ""}`}><div className="riga"><span className="nome"><strong>{d.nome}</strong> <span className="small muted">{dim(d.byte)}</span></span>
                            {no ? <span className="badge">{no}</span> : <button className="danger" onClick={() => scriviSu(d)}>{t("Cancella e scrivi qui", "Erase and write here")}</button>}</div></li>
                        );
                      })}
                    </ul>
                    {bersagli.some((d) => d.sistema) && <p className="small muted">{t("Per il disco del sistema avvia il computer dalla ISO di Universal Backup.", "For the system disk start the computer from the Universal Backup ISO.")}</p>}
                  </>
                )}
                <h2>{immagine ? t("Oppure salva come file immagine", "Or save as an image file") : dentro && tutto ? t("Spunta i file e le cartelle da recuperare", "Tick the files and folders to recover") : tutto ? t("Ripristina tutto il backup", "Restore the whole backup") : sel.length === 1 ? t("Ripristina l'elemento scelto", "Restore the selected item") : t(`Ripristina ${sel.length} elementi scelti`, `Restore ${sel.length} selected items`)}</h2>
                <div className="grid">
                  <div className="field s2"><span className="small muted">{t("Dove", "Where")}</span>
                    {!disco && <label className="check"><input type="radio" checked={!dest} onChange={() => setDest("")} />{t("Nella posizione originale", "To the original location")}</label>}
                    <label className="check"><input type="radio" checked={!!dest} onChange={async () => { const c = await scegliCartella(t("Dove ripristinare", "Where to restore")); if (c) setDest(c); }} /><span className="path">{dest || t("In un'altra cartella…", "To another folder…")}</span></label>
                  </div>
                  <label className="field s2">{t("Se un file esiste già", "If a file already exists")}
                    <select value={conflitto} onChange={(e) => setConflitto(e.target.value)}>
                      <option value="rinomina">{t("Tieni entrambi", "Keep both")}</option><option value="salta">{t("Lascia quello attuale", "Keep the current one")}</option><option value="sovrascrivi">{t("Sostituisci con quello del backup", "Replace with the backup copy")}</option>
                    </select>
                  </label>
                </div>
                <div className="row" style={{ marginTop: 8 }}>
                  <button className="primary" disabled={dentro && tutto} onClick={ripristina}>{t("Ripristina", "Restore")}</button>
                  <button onClick={() => { setNotice(""); api.verifica(percorso, punto).then(() => setNotice(t("Verifica avviata: l'esito compare nella Cronologia.", "Check started: the result will appear in History."))).catch((e) => setError(errMsg(e))); }}>{t("Verifica che sia integro", "Check integrity")}</button>
                </div>
              </div>
            </div>
          )}
        </div>
      )}
    </>
  );
}
