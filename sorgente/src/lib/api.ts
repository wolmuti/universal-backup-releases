// Ponte verso il motore in Rust. Nel browser (npm run dev) risponde con dati di esempio, per lavorare sulla grafica.
import { demo } from "./demo";

export type Tipo = "full" | "incrementale" | "differenziale";
export type Frequenza = "oraria" | "giornaliera" | "settimanale" | "mensile";
export type Esito = "ok" | "avvisi" | "errore" | "annullato";

export interface Pianificazione {
  attiva: boolean;
  frequenza: Frequenza;
  ora: string;
  /** 1 = lunedì … 7 = domenica */
  giorni: number[];
  giorno_mese: number;
  ogni_ore: number;
  /** Se maggiore di zero vale al posto delle ore. */
  ogni_minuti: number;
}

export interface Lavoro {
  id: string;
  nome: string;
  origine: "file" | "disco";
  sorgenti: string[];
  /** Con origine "disco": i dischi o le partizioni scelti; con `computer`, quelli presenti alla creazione. */
  dischi: DiscoScelto[];
  /** Tutti i dischi del computer. */
  computer: boolean;
  /** Con `computer`: non salvare i dischi collegati dopo. */
  escludi_nuovi: boolean;
  esclusioni: string[];
  destinazione: string;
  rete_utente: string;
  tipo: Tipo;
  /** Dopo quanti backup incrementali/differenziali rifare un completo. */
  full_ogni: number;
  /** Quanti completi (con i loro backup collegati) conservare. 0 = tutti. */
  conserva: number;
  cifrato: boolean;
  /** Giorni in cui ogni backup non si può modificare né eliminare. 0 = no. */
  immutabile: number;
  compressione: number;
  verifica: boolean;
  vss: boolean;
  prima: string;
  dopo: string;
  notifica: "sempre" | "problemi" | "mai";
  pianificazione: Pianificazione;
}

export interface Esecuzione {
  id: string;
  lavoro: string;
  nome: string;
  operazione: "backup" | "ripristino" | "verifica" | "clonazione";
  tipo: Tipo | "";
  punto: string;
  inizio: string;
  fine: string;
  esito: Esito;
  file: number;
  file_copiati: number;
  byte: number;
  byte_scritti: number;
  messaggi: string[];
}

export interface LavoroStato {
  lavoro: Lavoro;
  archivio: string;
  ultimo: Esecuzione | null;
  prossimo: string | null;
  in_ritardo: boolean;
}

export interface Punto {
  id: string;
  tipo: Tipo;
  data: string;
  file: number;
  byte: number;
  byte_scritti: number;
  /** Punti necessari per ripristinare questo. */
  dipende: string[];
  computer: string;
  protetto_fino: string | null;
}

export interface Archivio {
  percorso: string;
  nome: string;
  origine: "file" | "disco";
  cifrato: boolean;
  bloccato: boolean;
  punti: Punto[];
}

/** Separa l'immagine di un disco dal percorso al suo interno. */
export const DENTRO = "\u001f";

export interface Voce {
  percorso: string;
  nome: string;
  cartella: boolean;
  byte: number;
  modificato: string; immagine: "" | "disco" | "partizione";
}

export interface Smtp {
  attivo: boolean;
  server: string;
  porta: number;
  sicurezza: "tls" | "starttls" | "nessuna";
  utente: string;
  /** Solo in scrittura: in lettura resta vuota. */
  password: string;
  password_salvata: boolean;
  mittente: string;
  destinatari: string;
  notifica_desktop: boolean;
}

export interface Stato {
  versione: string;
  os: "windows" | "macos" | "linux";
  portatile: boolean;
  amministratore: boolean;
  condizioni_accettate: boolean;
  statistiche_uso: boolean;
  statistiche_installazione: boolean;
  cartella_dati: string;
  registro: string;
  computer: string;
  /** Servizio per i backup pianificati: "accesso" = attivo solo dopo l'accesso dell'utente. */
  servizio: "no" | "accesso" | "attivo";
  /** Backup pianificati di cui il servizio non può occuparsi. */
  solo_con_accesso: string[];
  avvio_automatico: boolean;
  chiudi_esce: boolean;
  /** Falso se macOS non ha ancora concesso l'«Accesso completo al disco». */
  accesso_disco: boolean;
}

export interface Progresso {
  attivo: boolean;
  lavoro: string;
  nome: string;
  operazione: string;
  fase: string;
  file_corrente: string;
  file: number;
  file_totali: number;
  byte: number;
  byte_totali: number;
}

export interface DiscoScelto { id: string; nome: string }
/** `sistema`: in uso, non si può sovrascrivere. `archivio`: contiene la destinazione del backup. */
export interface Partizione extends DiscoScelto { percorso: string; byte: number; sistema: boolean; archivio: boolean }
/** `esterno`: collegato via USB. */
export interface Disco extends Partizione { esterno: boolean; partizioni: Partizione[] }
export interface Segnalazione { tipo: "problema" | "feedback" | "idea"; messaggio: string; nome: string; email: string; includi_log: boolean }
export interface Aggiornamento { versione: string; pagina: string; note: string; automatico: boolean }

export const isTauri = () => "__TAURI_INTERNALS__" in window;

async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauri()) return demo(cmd, args) as T;
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

export const api = {
  stato: () => call<Stato>("stato"),
  lingua: (lingua: string) => call<void>("lingua", { lingua }),
  accetta: (statisticheUso: boolean) => call<void>("accetta_condizioni", { statisticheUso }),
  statistiche: (installazione: boolean, uso: boolean) => call<void>("imposta_statistiche", { installazione, uso }),
  servizio: (attivo: boolean) => call<void>("imposta_servizio", { attivo }),
  avvioAutomatico: (attivo: boolean) => call<void>("imposta_avvio", { attivo }),
  chiusura: (esce: boolean) => call<void>("imposta_chiusura", { esce }),
  esci: () => call<void>("esci"),
  percorsoRete: (percorso: string) => call<string>("percorso_rete", { percorso }),
  lavori: () => call<LavoroStato[]>("lavori"),
  salvaLavoro: (lavoro: Lavoro, password: string, passwordRete: string) => call<string>("salva_lavoro", { lavoro, password, passwordRete }),
  eliminaLavoro: (id: string) => call<void>("elimina_lavoro", { id }),
  avvia: (id: string, tipo: Tipo | null) => call<void>("avvia_backup", { id, tipo }),
  annulla: () => call<void>("annulla"),
  progresso: () => call<Progresso>("progresso"),
  cronologia: () => call<Esecuzione[]>("cronologia"),
  archivio: (percorso: string, password: string) => call<Archivio>("apri_archivio", { percorso, password }),
  elenca: (percorso: string, punto: string, cartella: string) => call<Voce[]>("elenca", { percorso, punto, cartella }),
  /** Cerca nella cartella aperta e in quelle sotto; il secondo valore è falso se ci sono altri risultati. */
  cerca: (percorso: string, punto: string, cartella: string, testo: string) => call<[Voce[], boolean]>("cerca", { percorso, punto, cartella, testo }),
  ripristina: (a: { percorso: string; punto: string; selezione: string[]; destinazione: string; conflitto: string }) => call<void>("ripristina", a),
  scriviImmagine: (percorso: string, punto: string, elemento: string, disco: string) => call<void>("scrivi_immagine", { percorso, punto, elemento, disco }),
  verifica: (percorso: string, punto: string) => call<void>("verifica", { percorso, punto }),
  smtp: () => call<Smtp>("smtp_leggi"),
  smtpSalva: (smtp: Smtp) => call<void>("smtp_salva", { smtp }),
  smtpProva: (smtp: Smtp) => call<void>("smtp_prova", { smtp }),
  kit: (id: string, cartella: string) => call<string>("crea_kit", { id, cartella }),
  dischi: (destinazione = "") => call<Disco[]>("dischi", { destinazione }),
  immagineWindows: (destinazione: string) => call<void>("immagine_windows", { destinazione }),
  clona: (da: Disco, a: Disco, usb: boolean, verifica: boolean) => call<void>("clona", { da, a, usb, verifica }),
  riapriAmministratore: () => call<void>("riapri_amministratore"),
  segnala: (segnalazione: Segnalazione) => call<number>("feedback_invia", { segnalazione }),
  testoSegnalazione: (segnalazione: Segnalazione) => call<{ oggetto: string; testo: string }>("feedback_testo", { segnalazione }),
  salvaTesto: (percorso: string, testo: string) => call<void>("salva_testo", { percorso, testo }),
  registro: () => call<string>("registro_leggi"),
  cercaAggiornamento: () => call<Aggiornamento | null>("cerca_aggiornamento"),
  installaAggiornamento: () => call<void>("installa_aggiornamento"),
};

export async function scegliCartella(titolo: string): Promise<string | null> {
  if (!isTauri()) return "/esempio/cartella";
  const { open } = await import("@tauri-apps/plugin-dialog");
  return (await open({ directory: true, title: titolo })) as string | null;
}
export async function scegliFile(titolo: string): Promise<string[]> {
  if (!isTauri()) return ["/esempio/documento.pdf"];
  const { open } = await import("@tauri-apps/plugin-dialog");
  return ((await open({ multiple: true, title: titolo })) as string[] | null) ?? [];
}
export async function salvaCome(nome: string): Promise<string | null> {
  if (!isTauri()) return null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath: nome });
}
export async function conferma(testo: string): Promise<boolean> {
  if (!isTauri()) return window.confirm(testo);
  const { ask } = await import("@tauri-apps/plugin-dialog");
  return ask(testo, { title: "Universal Backup", kind: "warning" });
}
export async function apriUrl(url: string) {
  if (!isTauri()) return void window.open(url, "_blank");
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}
export async function apriCartella(p: string) {
  if (!isTauri()) return;
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
  await revealItemInDir(p);
}
export const errMsg = (e: unknown) => String((e as Error)?.message ?? e);
