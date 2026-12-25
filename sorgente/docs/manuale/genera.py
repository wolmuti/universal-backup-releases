"""Manuali d'uso (HTML -> PDF con Chrome). Uso: npm run dev in un altro terminale, poi python3 docs/manuale/genera.py"""
import base64, pathlib, subprocess, tempfile, html, re, urllib.parse
QUI = pathlib.Path(__file__).parent
RADICE = QUI.parent.parent
VERSIONE = re.search(r'"version": "([^"]+)"', (RADICE / "package.json").read_text())[1]
LOGO = base64.b64encode((RADICE / "src/assets/wolmuti.png").read_bytes()).decode()
CHROME = ["google-chrome", "--headless=new", "--no-sandbox", "--hide-scrollbars", "--virtual-time-budget=4000"]

def schermata(lingua, pagina, w, h, extra="fermo=1"):
    f = pathlib.Path(tempfile.mkdtemp()) / "s.png"
    subprocess.run([*CHROME, f"--accept-lang={lingua}", f"--lang={lingua}", "--force-device-scale-factor=1.6", f"--window-size={w},{h}", f"--screenshot={f}", f"http://localhost:1420/?{extra}#/{pagina}"], check=True, capture_output=True)
    return base64.b64encode(f.read_bytes()).decode()

def rendi(testo, lingua):
    out, elenco = [], None
    def chiudi():
        nonlocal elenco
        if elenco: out.append(f"</{elenco}>"); elenco = None
    def inline(x):
        x = html.escape(x, quote=False)
        x = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", x)
        return re.sub(r"`(.+?)`", r"<code>\1</code>", x)
    for riga in testo.splitlines():
        if m := re.match(r"(- |\d+\. )(.*)", riga):
            t = "ul" if m[1] == "- " else "ol"
            if elenco != t: chiudi(); out.append(f"<{t}>"); elenco = t
            out.append(f"<li>{inline(m[2])}</li>"); continue
        chiudi()
        if m := re.match(r"!\[(.*?)\]\((\S*) (\d+)x(\d+)(?: (\S+))?\)", riga):
            out.append(f'<figure><img src="data:image/png;base64,{schermata(lingua, m[2].strip("-"), m[3], m[4], m[5] or "fermo=1")}"><figcaption>{inline(m[1])}</figcaption></figure>')
        elif riga.startswith("## "): out.append(f"<h2>{inline(riga[3:])}</h2>")
        elif riga.startswith("### "): out.append(f"<h3>{inline(riga[4:])}</h3>")
        elif riga.startswith("> "): out.append(f'<p class="nota">{inline(riga[2:])}</p>')
        elif riga.strip(): out.append(f"<p>{inline(riga)}</p>")
    chiudi()
    return "\n".join(out)

CSS = """@page{size:A4;margin:18mm 18mm 20mm}body{font-family:"Inter","Segoe UI",Roboto,Ubuntu,sans-serif;color:#13233a;font-size:10.5pt;line-height:1.55;margin:0}
.cop{background:#cfe8ff;color:#0b1f3a;border-radius:18px;padding:26px 30px;display:flex;gap:22px;align-items:center;margin-bottom:22px}.cop img{width:92px;border-radius:20px}
.cop h1{margin:0;font-size:25pt;line-height:1.15}.cop p{margin:6px 0 0;color:#33506e}.beta{background:#5ab6ff;color:#0b1f3a;font-weight:800;font-size:9pt;padding:2px 8px;border-radius:4px;vertical-align:middle}
h2{font-size:15pt;color:#0b1f3a;margin:24px 0 6px;break-after:avoid}h3{font-size:11.5pt;margin:14px 0 4px;break-after:avoid}p{margin:6px 0}li{margin:3px 0}ul,ol{padding-left:20px;margin:6px 0}
figure{margin:12px 0;break-inside:avoid}figure img{width:100%;border:1px solid #dbe3ed;border-radius:8px}figcaption{font-size:9pt;color:#5c6b80;margin-top:4px}
.nota{background:#eaf5ff;border-radius:8px;padding:10px 14px;break-inside:avoid}code{background:#eef2f7;border-radius:4px;padding:1px 4px;font-size:9.5pt}"""

for lingua, file, titolo, sotto, pdf in [
    ("it-IT", "manuale-it.md", "Universal Backup", "Manuale d'uso", "Manuale-Universal-Backup-BETA-ITA.pdf"),
    ("en-GB", "manual-en.md", "Universal Backup", "User guide", "User-Guide-Universal-Backup-BETA-ENG.pdf"),
]:
    corpo = rendi((QUI / file).read_text(), lingua)
    v = "versione" if lingua == "it-IT" else "version"
    pagina = pathlib.Path(tempfile.mkdtemp()) / "m.html"
    pagina.write_text(f'<!doctype html><html lang="{lingua[:2]}"><meta charset="utf-8"><title>{titolo} - {sotto}</title><style>{CSS}</style><div class="cop"><img src="data:image/png;base64,{LOGO}"><div><h1>{titolo} <span class="beta">BETA</span></h1><p>{sotto} · {v} {VERSIONE} · by wolmuti</p></div></div>{corpo}</html>')
    subprocess.run([*CHROME, "--no-pdf-header-footer", f"--print-to-pdf={RADICE / 'docs' / pdf}", pagina.as_uri()], check=True, capture_output=True)
    print(pdf)
