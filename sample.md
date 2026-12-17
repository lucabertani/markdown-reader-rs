# Markdown Preview — Documento di Test

Benvenuto in **Markdown Preview**, un reader *veloce*, _pulito_ e ~~pesante~~ leggero scritto in **Rust** con rendering nativo.

Vai alla sezione [Tabelle](#tabelle), [Codice](#codice), [Matematica](#matematica) o [Diagrammi Mermaid](#diagrammi-mermaid).

## Caratteristiche Principali

- Rendering nativo senza Electron né WebView
- Temi **Auto**, **Light** e **Dark**
- Zoom fluido (`Ctrl + +`, `Ctrl + -`, `Ctrl + 0`, `Ctrl + rotellina`)
- Ricerca nel testo (`Ctrl + F`) e selezione multi-blocco (`Ctrl + C`, `Ctrl + A`)
- Apertura rapida in editor esterno (`Ctrl + E`)

### Lista numerata e Task list

1. Apri un file `.md` (CLI, `Ctrl + O` o Drag & Drop)
2. Modificalo nel tuo editor preferito
3. Guarda l'aggiornamento automatico (hot-reload)

- [x] Finestra con memoria di posizione e dimensione
- [x] Sommario laterale (`Ctrl + B`)
- [x] Esportazione PDF e stampa (`Ctrl + P`)
- [ ] Leggere questo esempio fino in fondo

## Citazione

> La semplicità è la massima sofisticazione.
> — Leonardo da Vinci

---

## Codice

Ecco un esempio Rust con syntax highlighting e pulsante **Copia**:

```rust
fn main() {
    let messaggio = "Ciao dal reader Markdown nativo!";
    for (i, parola) in messaggio.split_whitespace().enumerate() {
        println!("{i}: {parola}");
    }
}
```

## Tabelle

| Funzionalità | Scorciatoia | Stato |
|---|---|---|
| Apri file | `Ctrl + O` | Attivo |
| Cerca | `Ctrl + F` | Attivo |
| Sommario | `Ctrl + B` | Attivo |
| Modifica | `Ctrl + E` | Attivo |
| Stampa | `Ctrl + P` | Attivo |
| Modalità Zen | `F11` | Attivo |

## Matematica

Formula inline: $E = mc^2$ e $\alpha + \beta \leq \gamma$.

Formula in blocco:

$$
x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}
$$

## Diagrammi Mermaid

```mermaid
flowchart LR
    A[File .md] --> B(Parser GFM)
    B --> C{Tema}
    C -->|Light| D[Renderer Chiaro]
    C -->|Dark| E[Renderer Scuro]
```

```mermaid
sequenceDiagram
    participant Utente
    participant Reader
    participant Editor
    Utente->>Reader: Apre documento.md
    Utente->>Reader: Clicca Modifica
    Reader->>Editor: Avvia editor esterno
    Editor-->>Reader: Salva file (hot-reload)
```

## Link Esterni

Visita [Rust Language](https://www.rust-lang.org) per saperne di più.
