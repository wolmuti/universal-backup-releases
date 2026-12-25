import { useEffect, useState } from "react";
import { useNavigate, useParams, useSearchParams } from "react-router-dom";
import { t } from "../i18n";
import { api, errMsg, scegliCartella, scegliFile, type Disco, type Frequenza, type Lavoro, type Tipo } from "../lib/api";
import { AccessoDisco } from "../components/AccessoDisco";
import { Icona, type NomeIcona } from "../components/Icona";
import { SceltaDischi } from "../components/SceltaDischi";
import { ErrorBox, nomeTipo } from "../components/ui";
import { useStato } from "../session";

type Origine = "file" | "computer" | "dischi";

const nuovo = (os: string): Lavoro => ({
  id: "", nome: "", origine: "file", sorgenti: [], dischi: [], computer: false, escludi_nuovi: true, esclusioni: ["*.tmp", "~$*", "Thumbs.db", ".DS_Store", "node_modules", ...(os === "macos" ? [".Trash", "Caches"] : [])], destinazione: "", rete_utente: "", tipo: "incrementale",
  full_ogni: 14, conserva: 3, cifrato: false, immutabile: 0, compressione: 1, verifica: true, vss: false, prima: "", dopo: "", notifica: "sempre",
  pianificazione: { attiva: true, frequenza: "giornaliera", ora: "21:00", giorni: [1, 2, 3, 4, 5], giorno_mese: 1, ogni_ore: 4, ogni_minuti: 0 },
});

const durata = (minuti: number) => minuti >= 2880 ? t(`${Math.round(minuti / 1440)} giorni`, `${Math.round(minuti / 1440)} days`) : minuti >= 120 ? t(`${Math.round(minuti / 60)} ore`, `${Math.round(minuti / 60)} hours`) : t(`${minuti} minuti`, `${minuti} minutes`);

/** Barre che mostrano quanto occupa ogni backup nel tempo con ciascun metodo. */
const barre: Record<Tipo, number[]> = { full: [30, 30, 30, 30, 30], incrementale: [30, 6, 5, 7, 5], differenziale: [30, 6, 11, 17, 22] };

export default function EditorLavoro() {
  const { id = "nuovo" } = useParams();
  const { stato } = useStato();
  const vai = useNavigate();
  const [q] = useSearchParams();
  const intero = q.get("origine") === "computer";
  const [l, setL] = useState<Lavoro>();
  const [eraCifrato, setEraCifrato] = useState(false);
  const [pw, setPw] = useState("");
  const [pw2, setPw2] = useState("");
  const [pwRete, setPwRete] = useState("");
  const [dischi, setDischi] = useState<Disco[]>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (id === "nuovo") setL(intero ? { ...nuovo(stato.os), nome: t("Intero computer", "Entire computer"), origine: "disco", computer: true } : nuovo(stato.os));
    else api.lavori().then((v) => { const x = v.find((y) => y.lavoro.id === id)?.lavoro; if (x) { setL(x); setEraCifrato(x.cifrato); } }).catch((e) => setError(errMsg(e)));
  }, [id, intero, stato.os]);
  const suDischi = l?.origine === "disco", destinazione = l?.destinazione ?? "";
  useEffect(() => {
    if (!suDischi) return;
    const i = setTimeout(() => api.dischi(destinazione).then(setDischi).catch((e) => setError(errMsg(e))), 200);
    return () => clearTimeout(i);
  }, [suDischi, destinazione]);
  if (!l) return <ErrorBox error={error} />;

  const set = (x: Partial<Lavoro>) => setL({ ...l, ...x });
  const p = l.pianificazione;
  const setP = (x: Partial<Lavoro["pianificazione"]>) => set({ pianificazione: { ...p, ...x } });
  const minuti = p.frequenza === "oraria" ? p.ogni_minuti || p.ogni_ore * 60 : 0;
  // Con backup fitti un completo ogni 14 sarebbe continuo: in un backup nuovo se ne propone circa uno alla settimana, e un'email solo se qualcosa va storto.
  const setOgni = (x: Partial<Lavoro["pianificazione"]>) => {
    const n = { ...p, ...x }, m = n.frequenza === "oraria" ? n.ogni_minuti || n.ogni_ore * 60 : 0;
    set({ pianificazione: n, ...(l.id ? {} : { full_ogni: m ? Math.min(168, Math.ceil(10080 / m)) : 14, notifica: m ? "problemi" : "sempre" }) });
  };
  const aggiungi = (v: string[]) => set({ sorgenti: [...new Set([...l.sorgenti, ...v])] });

  const origine: Origine = l.origine === "file" ? "file" : l.computer ? "computer" : "dischi";
  const scegliOrigine = (k: Origine) => set({ origine: k === "file" ? "file" : "disco", computer: k === "computer", sorgenti: [], dischi: [] });
  const origini: [Origine, NomeIcona, string, string][] = [
    ["file", "cartella", t("Cartelle e file", "Folders and files"), t("Scegli tu cosa copiare. Recuperi anche un singolo file.", "You choose what to copy. You can recover even a single file.")],
    ["computer", "computer", t("Intero computer", "Entire computer"), t("Tutti i dischi, sistema e programmi compresi. Per ripartire da zero.", "All disks, including system and programs. To start again from scratch.")],
    ["dischi", "disco", t("Dischi o partizioni", "Disks or partitions"), t("Uno o più dischi interi, oppure solo alcune partizioni.", "One or more whole disks, or just some partitions.")],
  ];

  const salva = async () => {
    setError("");
    if (l.cifrato && !eraCifrato && pw.length < 8) return setError(t("La password deve avere almeno 8 caratteri.", "The password must be at least 8 characters long."));
    if (l.cifrato && !eraCifrato && pw !== pw2) return setError(t("Le due password non coincidono.", "The two passwords do not match."));
    setBusy(true);
    try {
      await api.salvaLavoro({ ...l, esclusioni: l.esclusioni.map((x) => x.trim()).filter(Boolean) }, pw, pwRete);
      vai("/lavori");
    } catch (e) { setError(errMsg(e)); } finally { setBusy(false); }
  };

  const tipi: [Tipo, string][] = [
    ["full", t("Copia tutto ogni volta. Il più semplice, occupa più spazio.", "Copies everything every time. Simplest, uses the most space.")],
    ["incrementale", t("Copia solo ciò che è cambiato dall'ultimo backup. Il più rapido.", "Copies only what changed since the last backup. Fastest.")],
    ["differenziale", t("Copia ciò che è cambiato dall'ultimo completo. Per ripristinare bastano due backup.", "Copies what changed since the last full. Restoring needs only two backups.")],
  ];
  const giorni = t("Lun Mar Mer Gio Ven Sab Dom", "Mon Tue Wed Thu Fri Sat Sun").split(" ");

  return (
    <>
      <div className="head"><h1>{l.id ? t("Modifica backup", "Edit backup") : t("Nuovo backup", "New backup")}</h1></div>

      <div className="panel">
        <h2>{t("Cosa salvare", "What to save")}</h2>
        <label className="field" style={{ maxWidth: 420 }}>{t("Nome del backup", "Backup name")}<input value={l.nome} disabled={!!l.id} onChange={(e) => set({ nome: e.target.value })} placeholder={t("Documenti ufficio", "Office documents")} /></label>
        <div className="types" style={{ margin: "16px 0 14px" }}>
          {origini.map(([k, i, titolo, d]) => (
            <label key={k} className={`type ${origine === k ? "on" : ""} ${(l.id || stato.os === "macos") && origine !== k ? "off" : ""}`}>
              <input type="radio" name="origine" checked={origine === k} disabled={!!l.id || (stato.os === "macos" && k !== "file")} onChange={() => scegliOrigine(k)} />
              <Icona nome={i} /><strong>{titolo}</strong><span className="small muted">{d}</span>
            </label>
          ))}
        </div>
        {stato.os === "macos" && !l.id && <p className="small muted" style={{ marginTop: 0 }}>{t("Su Mac si salvano cartelle e file: per copiare tutto ciò che è tuo aggiungi la cartella Inizio, quella con il tuo nome utente. macOS non permette ai programmi di copiare e rimettere il disco del sistema.", "On a Mac you back up folders and files: to copy everything of yours add the Home folder, the one with your user name. macOS does not let programs copy and put back the system disk.")}</p>}
        {l.origine === "file" ? (
          <>
            <ul className="list">
              {l.sorgenti.map((s) => <li key={s}><span className="path">{s}</span><button onClick={() => set({ sorgenti: l.sorgenti.filter((x) => x !== s) })}>{t("Togli", "Remove")}</button></li>)}
            </ul>
            <div className="row" style={{ marginTop: 10 }}>
              <button onClick={async () => { const c = await scegliCartella(t("Cartella da salvare", "Folder to back up")); if (c) aggiungi([c]); }}>{t("Aggiungi cartella", "Add folder")}</button>
              <button onClick={async () => aggiungi(await scegliFile(t("File da salvare", "Files to back up")))}>{t("Aggiungi singoli file", "Add single files")}</button>
            </div>
            <label className="field" style={{ marginTop: 14 }}>{t("Escludi (uno per riga: nome, *.estensione o percorso)", "Exclude (one per line: name, *.extension or path)")}
              <textarea rows={3} value={l.esclusioni.join("\n")} onChange={(e) => set({ esclusioni: e.target.value.split("\n") })} />
            </label>
            {stato.os === "windows" && (
              <label className="check"><input type="checkbox" checked={l.vss} onChange={(e) => set({ vss: e.target.checked })} />
                {t("Copia anche i file aperti (copia shadow di Windows). Serve il servizio attivo, oppure il programma aperto come amministratore.", "Also copy open files (Windows shadow copy). Requires the active service, or the program opened as administrator.")}</label>
            )}
          </>
        ) : <SceltaDischi l={l} set={set} dischi={dischi} />}
      </div>

      <AccessoDisco />

      <div className="panel">
        <h2>{t("Dove e come", "Where and how")}</h2>
        <label className="field">{t("Destinazione (disco esterno, NAS o cartella di rete)", "Destination (external drive, NAS or network folder)")}
          <span className="row" style={{ flexWrap: "nowrap" }}>
            <input value={l.destinazione} disabled={!!l.id} onChange={(e) => set({ destinazione: e.target.value })} />
            {!l.id && <button onClick={async () => { const c = await scegliCartella(t("Destinazione", "Destination")); if (c) set({ destinazione: await api.percorsoRete(c) }); }}>{t("Scegli", "Choose")}</button>}
          </span>
        </label>
        {stato.os === "windows" && !stato.portatile && l.destinazione.startsWith("\\\\") && (
          <>
            <div className="grid" style={{ marginTop: 10 }}>
              <label className="field s2">{t("Utente del NAS o della cartella di rete", "NAS or network folder user")}<input autoComplete="off" value={l.rete_utente} onChange={(e) => set({ rete_utente: e.target.value })} /></label>
              <label className="field s2">{t("Password di rete", "Network password")}<input type="password" autoComplete="new-password" value={pwRete} placeholder={l.id && l.rete_utente ? t("(già salvata)", "(already saved)") : ""} onChange={(e) => setPwRete(e.target.value)} /></label>
            </div>
            <p className="small muted" style={{ margin: "6px 0 0" }}>{t("Servono al servizio per raggiungere la rete quando nessuno ha effettuato l'accesso. Senza, il backup parte solo dopo l'accesso.", "The service needs them to reach the network when nobody is signed in. Without them, the backup runs only after you sign in.")}</p>
          </>
        )}
        <div className="types" style={{ marginTop: 14 }}>
          {tipi.map(([k, d]) => (
            <label key={k} className={`type ${l.tipo === k ? "on" : ""}`}>
              <input type="radio" name="tipo" checked={l.tipo === k} onChange={() => set({ tipo: k })} />
              <span className="blocks" aria-hidden>{barre[k].map((h, i) => <i key={i} style={{ height: h }} />)}</span>
              <strong>{nomeTipo(k)}</strong><span className="small muted">{d}</span>
            </label>
          ))}
        </div>
        <div className="grid" style={{ marginTop: 14 }}>
          {l.tipo !== "full" && <label className="field">{t("Rifai un completo ogni (backup)", "New full every (backups)")}<input type="number" min={1} value={l.full_ogni} onChange={(e) => set({ full_ogni: Math.max(1, +e.target.value) })} /></label>}
          <label className="field">{t("Completi da tenere (0 = tutti)", "Fulls to keep (0 = all)")}<input type="number" min={0} value={l.conserva} onChange={(e) => set({ conserva: Math.max(0, +e.target.value) })} /></label>
          <label className="field">{t("Compressione", "Compression")}
            <select value={l.compressione} onChange={(e) => set({ compressione: +e.target.value })}><option value={0}>{t("Nessuna", "None")}</option><option value={1}>{t("Rapida", "Fast")}</option><option value={2}>{t("Massima", "Maximum")}</option></select>
          </label>
        </div>
        <label className="check"><input type="checkbox" checked={l.verifica} onChange={(e) => set({ verifica: e.target.checked })} />{t("Rileggi e controlla i dati appena scritti", "Read back and check the data just written")}</label>
        <label className="check"><input type="checkbox" checked={l.immutabile > 0} onChange={(e) => set({ immutabile: e.target.checked ? 30 : 0 })} />
          <span>{t("Backup immutabili: non si possono modificare né eliminare prima della scadenza", "Immutable backups: they cannot be changed or deleted before they expire")}</span></label>
        {l.immutabile > 0 && (
          <div style={{ margin: "4px 0 10px 24px" }}>
            <label className="field" style={{ maxWidth: 220 }}>{t("Protetti per (giorni)", "Protected for (days)")}<input type="number" min={1} max={3650} value={l.immutabile} onChange={(e) => set({ immutabile: Math.min(3650, Math.max(1, +e.target.value)) })} /></label>
            <p className="small muted" style={{ margin: "6px 0 0" }}>{t("Occupano più spazio. Un amministratore del computer può comunque togliere il blocco: contro un attacco mirato tieni anche una copia su un disco scollegato.", "They need more space. An administrator of the computer can still remove the lock: against a targeted attack also keep a copy on a disconnected drive.")}</p>
          </div>
        )}
        <label className="check"><input type="checkbox" checked={l.cifrato} disabled={!!l.id} onChange={(e) => set({ cifrato: e.target.checked })} />{t("Cripta il backup con una password (AES-256)", "Encrypt the backup with a password (AES-256)")}</label>
        {l.cifrato && l.id && (
          <label className="field" style={{ maxWidth: 420 }}>{t("Password (solo se il programma te la chiede di nuovo)", "Password (only if the program asks for it again)")}<input type="password" autoComplete="off" value={pw} onChange={(e) => setPw(e.target.value)} /></label>
        )}
        {l.cifrato && !l.id && (
          <>
            <div className="grid">
              <label className="field s2">{t("Password", "Password")}<input type="password" autoComplete="new-password" value={pw} onChange={(e) => setPw(e.target.value)} /></label>
              <label className="field s2">{t("Ripeti la password", "Repeat the password")}<input type="password" autoComplete="new-password" value={pw2} onChange={(e) => setPw2(e.target.value)} /></label>
            </div>
            <p className="small"><strong>{t("Senza questa password nessuno, nemmeno wolmuti, può recuperare i dati. Annotala fuori dal computer.", "Without this password nobody, not even wolmuti, can recover the data. Write it down away from the computer.")}</strong></p>
          </>
        )}
      </div>

      <div className="panel">
        <h2>{t("Quando", "When")}</h2>
        <label className="check"><input type="checkbox" checked={p.attiva} onChange={(e) => setP({ attiva: e.target.checked })} />{t("Esegui automaticamente, anche con il programma chiuso", "Run automatically, even when the program is closed")}</label>
        {p.attiva && (
          <>
            <div className="grid" style={{ marginTop: 8 }}>
              <label className="field">{t("Frequenza", "Frequency")}
                <select value={p.frequenza === "oraria" && p.ogni_minuti ? "minuti" : p.frequenza} onChange={(e) => setOgni(e.target.value === "minuti" ? { frequenza: "oraria", ogni_minuti: 30 } : { frequenza: e.target.value as Frequenza, ogni_minuti: 0 })}>
                  <option value="minuti">{t("Ogni tot minuti", "Every few minutes")}</option><option value="oraria">{t("Ogni tot ore", "Every few hours")}</option><option value="giornaliera">{t("Ogni giorno", "Every day")}</option>
                  <option value="settimanale">{t("Giorni scelti", "Chosen days")}</option><option value="mensile">{t("Ogni mese", "Every month")}</option>
                </select>
              </label>
              {p.frequenza === "oraria" && p.ogni_minuti ? <label className="field">{t("Ogni quanti minuti (da 5)", "Every how many minutes (from 5)")}<input type="number" min={5} max={1439} step={5} value={p.ogni_minuti} onChange={(e) => setOgni({ ogni_minuti: Math.min(1439, Math.max(1, +e.target.value)) })} onBlur={() => p.ogni_minuti < 5 && setOgni({ ogni_minuti: 5 })} /></label>
                : p.frequenza === "oraria" ? <label className="field">{t("Ogni quante ore", "Every how many hours")}<input type="number" min={1} max={23} value={p.ogni_ore} onChange={(e) => setOgni({ ogni_ore: Math.min(23, Math.max(1, +e.target.value)) })} /></label>
                : <label className="field">{t("Ora", "Time")}<input type="time" value={p.ora} onChange={(e) => e.target.value && setP({ ora: e.target.value })} /></label>}
              {p.frequenza === "mensile" && <label className="field">{t("Giorno del mese", "Day of the month")}<input type="number" min={1} max={28} value={p.giorno_mese} onChange={(e) => setP({ giorno_mese: Math.min(28, Math.max(1, +e.target.value)) })} /></label>}
              {p.frequenza === "settimanale" && (
                <div className="field s2"><span className="small muted">{t("Giorni", "Days")}</span><div className="days">
                  {giorni.map((g, i) => <button key={g} aria-pressed={p.giorni.includes(i + 1)} className={p.giorni.includes(i + 1) ? "on" : ""} onClick={() => setP({ giorni: p.giorni.includes(i + 1) ? p.giorni.filter((x) => x !== i + 1) : [...p.giorni, i + 1].sort() })}>{g}</button>)}
                </div></div>
              )}
            </div>
            <p className="small muted">{minuti > 0 && l.tipo !== "full" ? t(`Con un completo ogni ${l.full_ogni} backup, il completo si rifà circa ogni ${durata(l.full_ogni * minuti)}.`, `With a full every ${l.full_ogni} backups, the full is redone about every ${durata(l.full_ogni * minuti)}.`)
              : t("Se a quell'ora il computer è spento, il backup parte appena possibile.", "If the computer is off at that time, the backup runs as soon as possible.")}</p>
          </>
        )}
        <div className="grid" style={{ marginTop: 8 }}>
          <label className="field s2">{t("Avvisami via email", "Email me")}
            <select value={l.notifica} onChange={(e) => set({ notifica: e.target.value as Lavoro["notifica"] })}>
              <option value="sempre">{t("Dopo ogni backup", "After every backup")}</option><option value="problemi">{t("Solo se c'è un problema", "Only if there is a problem")}</option><option value="mai">{t("Mai", "Never")}</option>
            </select>
          </label>
        </div>
        <details style={{ marginTop: 14 }}>
          <summary>{t("Comandi prima e dopo il backup", "Commands before and after the backup")}</summary>
          <div className="grid" style={{ marginTop: 10 }}>
            <label className="field s2">{t("Prima (es. esporta un database)", "Before (e.g. export a database)")}<input value={l.prima} onChange={(e) => set({ prima: e.target.value })} /></label>
            <label className="field s2">{t("Dopo", "After")}<input value={l.dopo} onChange={(e) => set({ dopo: e.target.value })} /></label>
          </div>
        </details>
      </div>

      <ErrorBox error={error} />
      <div className="row"><button className="primary" disabled={busy || !l.nome.trim() || (origine === "file" ? !l.sorgenti.length : origine === "dischi" && !l.dischi.length) || !l.destinazione} onClick={salva}>{t("Salva backup", "Save backup")}</button><button onClick={() => vai("/lavori")}>{t("Annulla", "Cancel")}</button></div>
    </>
  );
}
