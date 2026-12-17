# PLAN.md — Markdown Preview Reader (Rust)

Reader di file Markdown semplice, veloce e cross-platform scritto in Rust con rendering nativo (nessun Electron, nessun motore web).

> **Legenda stato step**: `[ ]` Da fare · `[/]` In corso · `[x]` Completato · `[-]` Saltato/Rimandato

---

## 1. Decisioni Confermate

- **D1 — GUI nativa**: `egui` (`eframe`) con renderer Markdown custom (`pulldown-cmark` + `syntect`).
- **D2 — Linking statico Linux (solo in CI)**: `x86_64-unknown-linux-gnu` su Ubuntu 22.04 (dipendenze Rust/C statiche, `dlopen` solo per X11/Wayland/OpenGL di sistema). *In locale su Windows si compila solo per Windows.*
- **D3 — macOS in CI**: bundle `.app` Universal (`aarch64-apple-darwin` + `x86_64-apple-darwin` uniti con `lipo`).
- **D4 — Editor esterno**: menu a tendina con rilevamento automatico degli editor installati + opzione personalizzata (percorso + argomenti opzionali), fallback all'editor di sistema.
- **D5 — Stampa**: implementata nello Step 8 condividendo il generatore PDF (F9) + invocazione stampa di sistema.
- **D6 — Nome e licenza**: eseguibile `markdown-preview`, licenza `MIT`.
- **D7 — Configurazione**: cartella standard OS tramite `directories` (`%APPDATA%\markdown-preview\config.toml`, ecc.).
- **D8 — Font**: **Inter** (Regular/Bold/Italic) + **JetBrains Mono** (Regular/Bold) embeddati direttamente nel binario.

---

## 2. Piano di Implementazione (Step-by-Step)

### [x] Step 0 — Conferma scelte e inizializzazione progetto
- [x] Aggiornare `PLAN.md` con le scelte `D1–D8` e `F1–F12`.
- [x] Inizializzare Git (`git init`, `.gitignore`, `LICENSE`).
- [x] Scaricare ed embeddare i font **Inter** e **JetBrains Mono** in `assets/fonts/`.
- [x] Creare `Cargo.toml` con profilo `release` ottimizzato (`lto = true`, `codegen-units = 1`, `strip = true`) e `build.rs` per icona Windows.

### [x] Step 1 — Finestra nativa, CLI e persistenza
- Finestra nativa `eframe` con supporto argomento CLI (file `.md`).
- Salvataggio/ripristino automatico di dimensione e posizione della finestra con clamping multi-monitor.
- `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` per evitare la console su Windows in release.
- Caricamento font embeddati (Inter + JetBrains Mono).

### [x] Step 2 — Parsing Markdown e motore di rendering
- Parsing `pulldown-cmark` con estensioni GFM (tabelle, strikethrough, task list, autolink, footnotes).
- Renderer custom pulito:
  - Titoli `H1–H6` con slug per ancore (`F7`) e TOC (`F2`).
  - Paragrafi, grassetto, corsivo, barrato, codice inline.
  - Liste puntate, numerate, annidate e task list.
  - Blockquote e linee orizzontali (`---`).
  - Tabelle formattate con bordi discreti e righe alternate.
  - Blocchi di codice con syntax highlighting (`syntect`) e pulsante "Copia" (`F5`).
  - Link cliccabili (esterni nel browser, interni ad ancore con cronologia `F7`).
  - Larghezza colonna ergonomica centrata (~800px) con toggle "Larghezza piena" (`F11`).
  - Immagini locali (`F3`) e remote on-demand con toggle (`F8`).
  - Supporto nativo leggero per **LaTeX** (`$...$` / `$$...$$`) e diagrammi **Mermaid** (`F12`).

### [x] Step 3 — Temi (Light / Dark / Auto) e Zoom
- Palette curate `Light` e `Dark` (inclusi temi `syntect` coordinati).
- Modalità `Auto` tramite `dark-light`, switch rapido in toolbar (`Auto` / `Light` / `Dark`) e persistenza.
- Zoom (`Ctrl + +`, `Ctrl + -`, `Ctrl + 0`, `Ctrl + rotellina`, pulsanti toolbar) con persistenza.

### [x] Step 4 — Selezione testo e copia
- Selezione fluida continua multi-blocco/paragrafo con click e trascinamento.
- `Ctrl + C` (copia selezione), `Ctrl + A` (seleziona tutto), doppio click (parola), triplo click (blocco).
- Menu contestuale (tasto destro -> Copia / Seleziona tutto).

### [x] Step 5 — Ricerca nel documento renderizzato
- Barra di ricerca inline (`Ctrl + F` / `Esc`).
- Evidenziazione di tutte le occorrenze + occorrenza attiva distinta.
- Contatore `X / Y`, navigazione `Invio` / `Shift + Invio`, auto-scroll, toggle case-sensitive.

### [x] Step 6 — Editor esterno, apertura file e UX
- Rilevamento automatico editor installati (VS Code, Cursor, Zed, Notepad++, Sublime Text, Notepad, ecc.) + percorso custom con file picker e argomenti (`D4`).
- Pulsante "Apri in editor" in toolbar e finestra impostazioni.
- Schermata vuota iniziale con "Apri file..." e lista file recenti (`F6`), più Drag & Drop (`F4`).
- Hot-reload automatico su modifica file con `notify` (`F1`).
- Sommario (TOC) laterale richiudibile (`F2`).
- Modalità Zen / toolbar nascondibile (`F11`) + barra di stato opzionale con conteggio parole e tempo di lettura (`F10`).

### [x] Step 7 — Rifinitura e test locale su Windows
- Icona applicativa generata ed embeddata nell'eseguibile Windows (via `winres` / `embed-resource`).
- Documento di test `sample.md` con tutte le funzionalità (GFM, codice, tabelle, task list, link, LaTeX, Mermaid).
- Build release su Windows con `RUSTFLAGS="-C target-feature=+crt-static"` e verifica dipendenze.

### [x] Step 8 — Esportazione PDF (`F9`) e Stampa (`D5`)
- Generazione PDF pulita e paginata del documento renderizzato (`printpdf` / PDF nativo leggero) accessibile da "Esporta PDF...".
- Funzione "Stampa" (`Ctrl + P`) che genera un PDF temporaneo e invoca la stampa/dialogo di sistema (su Windows via `ShellExecuteW` verb `"print"`, su macOS/Linux via `lp`/`open`).

### [x] Step 9 — GitHub Actions cross-platform
- Workflow `.github/workflows/release.yml` (tag `v*` + `workflow_dispatch`):
  - **Windows** (`x86_64-pc-windows-msvc`): `.exe` con `+crt-static`.
  - **macOS** (`aarch64-apple-darwin` + `x86_64-apple-darwin`): Universal `.app` via `lipo` + `.zip`/`.dmg`.
  - **Linux** (`x86_64-unknown-linux-gnu` su `ubuntu-22.04`): binario con dipendenze statiche e `dlopen` solo per X11/Wayland/OpenGL.
  - Verifica dipendenze (`dumpbin` / `otool -L` / `ldd`).
  - Upload artifact e creazione GitHub Release automatica sui tag.

---

## 3. Funzionalità Extra (`F1–F12`)

| ID | Funzionalità | Stato |
|---|---|---|
| **F1** | Hot-reload automatico | Implementata |
| **F2** | Sommario (TOC) laterale | Implementata |
| **F3** | Immagini locali (PNG, JPG, WebP, SVG) | Implementata |
| **F4** | Drag & Drop + Apri file | Implementata |
| **F5** | Copia blocco di codice | Implementata |
| **F6** | File recenti | Implementata |
| **F7** | Ancore interne e navigazione Indietro/Avanti | Implementata |
| **F8** | Immagini remote (HTTP/HTTPS, disattivabile) | Implementata |
| **F9** | Esportazione in PDF | Implementata |
| **F10** | Modalità Zen + conteggio parole/tempo di lettura | Implementata |
| **F11** | Larghezza colonna ergonomica + toggle larghezza piena | Implementata |
| **F12** | Diagrammi Mermaid / LaTeX (rendering nativo leggero) | Implementata |
