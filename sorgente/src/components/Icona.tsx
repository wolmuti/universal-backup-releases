const tratti = {
  casa: "M4 11l8-7 8 7v8a1 1 0 0 1-1 1h-5v-6h-4v6H5a1 1 0 0 1-1-1z",
  backup: "M12 4v11m0 0l-4-4m4 4l4-4M4 17v2a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-2",
  ripristino: "M4 12a8 8 0 1 0 2.5-5.8M4 4v4.5h4.5M12 8v4.5l3 1.8",
  clona: "M9 8h11v12H9zM15 8V4H4v12h5M12.5 16.8h.01",
  emergenza: "M12 3l8 3v5.5c0 4.5-3.3 8-8 9.5-4.7-1.5-8-5-8-9.5V6zM12 8.5v6M9 11.5h6",
  cronologia: "M5 6h14M5 12h14M5 18h9",
  posta: "M4 6h16v12H4zM4 7l8 6 8-6",
  impostazioni: "M4 8h9m5 0h2M4 16h2m5 0h9M15.5 8m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0M8.5 16m-2.5 0a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0-5 0",
  assistenza: "M4 5h16v11h-8l-4 4v-4H4z",
  cartella: "M3 6.5a1 1 0 0 1 1-1h5l2 2.5h9a1 1 0 0 1 1 1V18a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z",
  computer: "M3 5h18v11H3zM8.5 20h7M12 16v4",
  disco: "M4 5h16v14H4zM4 14h16M16.5 16.6h.01M13.5 16.6h.01",
};
export type NomeIcona = keyof typeof tratti;

export const Icona = ({ nome }: { nome: NomeIcona }) => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden><path d={tratti[nome]} /></svg>
);
