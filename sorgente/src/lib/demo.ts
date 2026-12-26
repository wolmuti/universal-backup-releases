// Dati di esempio per lavorare sull'interfaccia nel browser: nel programma installato non vengono mai usati.
import { t } from "../i18n";
import { DENTRO } from "./api";
import type { Disco, Esecuzione, Lavoro, LavoroStato, Punto, Tipo, Voce } from "./api";

const DOC = t("C:\\Utenti\\Ufficio\\Documenti", "C:\\Users\\Office\\Documents");
const CONT = t("C:\\Contabilità", "C:\\Accounting");
const PC = t("PC-UFFICIO", "OFFICE-PC");
const giorno = (n: number, h = 21, m = 0) => {
  const d = new Date();
  d.setDate(d.getDate() - n);
  d.setHours(h, m, 0, 0);
  return d.toISOString();
};
const GB = 1e9;

const base: Lavoro = {
  id: "documenti", nome: t("Documenti ufficio", "Office documents"), origine: "file", sorgenti: [DOC, CONT], dischi: [], computer: false, escludi_nuovi: true, esclusioni: ["*.tmp", "node_modules"],
  destinazione: "E:\\Backup", rete_utente: "", tipo: "incrementale", full_ogni: 14, conserva: 3, cifrato: true, immutabile: 30, compressione: 1, verifica: true, vss: true, prima: "", dopo: "", notifica: "sempre",
  pianificazione: { attiva: true, frequenza: "giornaliera", ora: "21:00", giorni: [1, 2, 3, 4, 5], giorno_mese: 1, ogni_ore: 4, ogni_minuti: 0 },
};
const esec = (l: Lavoro, n: number, tipo: Tipo, esito: Esecuzione["esito"], scritti: number, messaggi: string[] = []): Esecuzione => ({
  id: `${l.id}-${n}`, lavoro: l.id, nome: l.nome, operazione: "backup", tipo, punto: `p${n}`, inizio: giorno(n), fine: giorno(n, 21, 6), esito,
  file: 48210, file_copiati: tipo === "full" ? 48210 : 312, byte: 86.4 * GB, byte_scritti: scritti, messaggi,
});
const foto = { ...base, id: "foto", nome: t("Foto e video", "Photos and videos"), sorgenti: [t("D:\\Foto", "D:\\Photos")], destinazione: "\\\\NAS\\backup", tipo: "differenziale" as Tipo, cifrato: false, pianificazione: { ...base.pianificazione, frequenza: "settimanale" as const, giorni: [6], ora: "13:00" } };
const pst = { ...base, id: "posta", nome: t("Posta elettronica", "Email"), sorgenti: [t("C:\\Utenti\\Ufficio\\AppData\\Outlook", "C:\\Users\\Office\\AppData\\Outlook")], tipo: "full" as Tipo };

const parte = (id: string, nome: string, byte: number, sistema = false, archivio = false) => ({ id, percorso: id, nome, byte, sistema, archivio });
const dischi: Disco[] = [
  { ...parte("d0", t("Disco 0 · Samsung SSD 980", "Disk 0 · Samsung SSD 980"), 500e9, true), esterno: false, partizioni: [parte("p1", "EFI", 1e8, true), parte("p2", "C: · Windows", 498e9, true), parte("p3", t("Ripristino di Windows", "Windows recovery"), 1e9)] },
  { ...parte("d1", t("Disco 1 · WD Blue", "Disk 1 · WD Blue"), 1e12), esterno: false, partizioni: [parte("p4", t("D: · Archivio", "D: · Archive"), 1e12)] },
  { ...parte("d2", t("Disco 2 · Seagate Expansion", "Disk 2 · Seagate Expansion"), 2e12, false, true), esterno: true, partizioni: [parte("p5", "E: · BACKUP", 2e12, false, true)] },
];

const lavori: LavoroStato[] = [
  { lavoro: base, archivio: `E:\\Backup\\${PC}\\${base.nome}`, ultimo: esec(base, 1, "incrementale", "ok", 0.42 * GB), prossimo: giorno(0), in_ritardo: false },
  { lavoro: foto, archivio: `\\\\NAS\\backup\\${PC}\\${foto.nome}`, ultimo: esec(foto, 5, "differenziale", "ok", 6.1 * GB), prossimo: giorno(-2, 13), in_ritardo: false },
  { lavoro: pst, archivio: `E:\\Backup\\${PC}\\${pst.nome}`, ultimo: esec(pst, 1, "full", "avvisi", 11.8 * GB, [t("Non copiato: Archivio.pst (file in uso)", "Not copied: Archive.pst (file in use)")]), prossimo: giorno(0, 21, 30), in_ritardo: false },
];

const punti: Punto[] = [0, 1, 2, 3, 4, 5, 6].map((i) => ({
  id: `p${i}`, tipo: i === 6 ? "full" : "incrementale", data: giorno(i + 1), file: 48210 - i * 12, byte: 86.4 * GB - i * 1e8,
  byte_scritti: i === 6 ? 61.2 * GB : (0.42 + i * 0.13) * GB, dipende: i === 6 ? [] : Array.from({ length: 6 - i }, (_, k) => `p${i + k + 1}`), computer: PC, protetto_fino: giorno(i - 29),
}));

const albero: Record<string, Voce[]> = {
  "": [[DOC, true, 71e9], [CONT, true, 15e9]].map(([p, c, b]) => ({ percorso: p as string, nome: p as string, cartella: c as boolean, byte: b as number, modificato: giorno(1), immagine: "" as const })),
  [DOC]: [[t("Clienti", "Customers"), true, 41e9], [t("Contratti", "Contracts"), true, 2.1e9], [t("Listini", "Price lists"), true, 0.8e9], [t("Preventivo Rossi.docx", "Smith quote.docx"), false, 184320], [t("Bilancio 2026.xlsx", "Budget 2026.xlsx"), false, 942080], [t("Planimetria sede.pdf", "Office floor plan.pdf"), false, 7340032]].map(([n, c, b]) => ({ percorso: `${DOC}\\${n}`, nome: n as string, cartella: c as boolean, byte: b as number, modificato: giorno(3, 10, 24), immagine: "" as const })),
};

// Schermata del manuale: "?dentro=1" apre da solo le cartelle fino ai documenti.
if (new URLSearchParams(location.search).has("dentro")) {
  [0, 1, 1, 0].forEach((n, i) => setTimeout(() => document.querySelectorAll<HTMLElement>("td.path .link")[n]?.click(), 600 * (i + 1)));
  setTimeout(() => document.querySelectorAll<HTMLElement>("td input").forEach((x, i) => i && x.click()), 3000);
}

// "?clona=1" sceglie da solo i due dischi.
if (new URLSearchParams(location.search).has("clona")) {
  setTimeout(() => document.querySelector<HTMLElement>("input[name=da]")?.click(), 700);
  setTimeout(() => document.querySelectorAll<HTMLElement>("input[name=a]")[1]?.click(), 1200);
}

/** Contenuto di un disco salvato, per le schermate del manuale. */
function dentro(dove: string): Voce[] {
  const v = (nome: string, cartella: boolean, byte: number): Voce => ({ percorso: `${dove}${dove.includes(DENTRO) ? "/" : DENTRO}${nome}`, nome, cartella, byte, modificato: giorno(3, 10, 24), immagine: "" });
  if (!dove.includes(DENTRO)) return [v(t("Partizione 1 · FAT", "Partition 1 · FAT"), true, 0.1 * GB), v(t("Partizione 2 · Windows · NTFS", "Partition 2 · Windows · NTFS"), true, 475 * GB)];
  if (!dove.includes("/")) return [v("Program Files", true, 0), v("Users", true, 0), v("Windows", true, 0)];
  if (dove.endsWith("Users")) return [v("Anna", true, 0), v("Public", true, 0)];
  return [v(t("Contratti", "Contracts"), true, 0), v(t("Bilancio 2026.xlsx", "Budget 2026.xlsx"), false, 942080), v(t("Preventivo Rossi.docx", "Smith quote.docx"), false, 184320)];
}

export function demo(cmd: string, a: Record<string, unknown>): unknown {
  const q = new URLSearchParams(location.search);
  switch (cmd) {
    case "stato":
      return { versione: "0.1.0-beta.4", os: q.has("mac") ? "macos" : "windows", accesso_disco: !q.has("mac"), portatile: false, amministratore: true, condizioni_accettate: !q.has("condizioni"), statistiche_uso: false, statistiche_installazione: true, cartella_dati: "C:\\ProgramData\\Universal Backup", registro: "C:\\ProgramData\\Universal Backup\\universal-backup.log", computer: PC, servizio: "attivo", solo_con_accesso: [], avvio_automatico: true, chiudi_esce: false };
    case "lavori": return lavori;
    case "cronologia": return [1, 2, 3, 4, 5, 6, 7].flatMap((n) => [esec(base, n, n === 7 ? "full" : "incrementale", n === 4 ? "errore" : "ok", n === 7 ? 61 * GB : n * 0.2 * GB, n === 4 ? [t("Destinazione E:\\Backup non raggiungibile", "Destination E:\\Backup not reachable")] : [])]).concat(lavori.slice(1).map((l) => l.ultimo!));
    case "progresso":
      return q.has("fermo") ? { attivo: false } : { attivo: true, lavoro: "foto", nome: t("Foto e video", "Photos and videos"), operazione: "backup", fase: "copia", file_corrente: t("D:\\Foto\\2026\\Estate\\IMG_4821.jpg", "D:\\Photos\\2026\\Summer\\IMG_4821.jpg"), file: 1284, file_totali: 2010, byte: 3.9 * GB, byte_totali: 6.1 * GB };
    case "apri_archivio": if (String(a.percorso).includes("Computer")) return { percorso: a.percorso, nome: t("Intero computer", "Entire computer"), origine: "disco", cifrato: true, bloccato: false, punti };
      return { percorso: a.percorso, nome: t("Documenti ufficio", "Office documents"), origine: "file", cifrato: true, bloccato: false, punti };
    case "percorso_rete": return a.percorso;
    case "elenca": if (String(a.percorso).includes("Computer") && a.cartella) return dentro(String(a.cartella));
      if (String(a.percorso).includes("Computer")) return dischi.slice(0, 2).map((d) => ({ percorso: d.percorso, nome: d.nome, cartella: false, byte: d.byte, modificato: giorno(1), immagine: "disco" }));
      return albero[a.cartella as string] ?? [];
    case "cerca": return [Object.values(albero).flat().filter((v) => v.nome.toLowerCase().includes(String(a.testo).toLowerCase())), true];
    case "smtp_leggi": return { attivo: true, server: "smtp.example.com", porta: 587, sicurezza: "starttls", utente: "backup@example.com", password: "", password_salvata: true, mittente: "backup@example.com", destinatari: "office@example.com", notifica_desktop: true };
    case "dischi": return dischi;
    case "feedback_invia": return 1;
    case "registro_leggi": return "";
    case "cerca_aggiornamento": return null;
    default: return null;
  }
}
