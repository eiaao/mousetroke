---
title: "Libreria delle azioni"
description: "Scegli azioni pronte all’uso, imposta i parametri e consulta il catalogo completo per Windows e Mac."
order: 5.5
---

# Libreria delle azioni

**Linux** — pactl regola separatamente ogni flusso di riproduzione del processo della finestra di destinazione o dell’app scelta tra 0 e 100%. Le corrispondenze incerte vengono ignorate. I processi audio separati potrebbero non essere rilevati.

Le azioni predefinite descrivono ciò che vuoi fare, come chiudere una scheda o centrare una finestra. Mousetroke salva l’ID e i parametri dell’azione e sceglie l’implementazione per Windows o Mac quando la esegue. Le scorciatoie di browser ed editor dipendono comunque dal supporto dell’app che le riceve.

## Scegliere un’azione

1. Crea o seleziona un gesto, poi clicca **Scegli azione**, oppure **Cambia** su un’azione esistente.
2. Cerca per nome, descrizione, alias o notazione della scorciatoia, come `ctrl+w` su Windows o `cmd+w` / `⌘w` su Mac. La ricerca comprende tutte le categorie. Senza una ricerca puoi esplorare **Frequenti**, **Browser**, **Modifica**, **Testo**, **Finestre**, **Desktop e sistema**, **Screenshot**, **Media**, **Apri**, **Divertimento**, **Mousetroke** o **Avanzate**.
3. Scegli un risultato. Le azioni con parametri aprono un modulo: inserisci testo, scegli un formato di data o un servizio di ricerca, oppure indica un URL, un file, una cartella o un’app. Clicca **Usa questa azione** per confermare. Le azioni non disponibili sono disabilitate e indicano il limite della piattaforma; la categoria **Screenshot** mostra solo quelle disponibili.
4. Prova il gesto fuori dalle impostazioni. Se il nome del gesto è vuoto, riprende quello dell’azione selezionata. Le voci di menu usano lo stesso selettore.

All’apertura del selettore, il campo di ricerca riceve il focus. Usa le frecce su e giù per scorrere i risultati disponibili e Invio per sceglierne uno. Esc chiude prima il modulo dei parametri, poi il selettore. Nei campi di testo su più righe, Ctrl+Enter o Command+Enter conferma il modulo.

**Converti in azione avanzata** sostituisce un’azione predefinita con i tasti, l’operazione sulla finestra, l’URL, l’app, il comando o il tasto di sistema modificabili della piattaforma attuale. La conferma spiega che la conversione è irreversibile: il risultato non segue più le impostazioni predefinite della piattaforma o della lingua. Le azioni native per disposizione delle finestre, alimentazione, testo letterale, data e ora, copia come testo semplice, pausa e impostazioni restano predefinite; le loro schede spiegano perché non si possono convertire. **Invia una scorciatoia…**, in cima al selettore, registra subito una combinazione di tasti; la categoria **Avanzate**, in fondo all’elenco, offre comandi, Lua e menu. Il [riferimento delle azioni avanzate](actions.md) descrive anche gli editor esistenti.

## Testo, finestre e alimentazione

- **Inserisci testo** restituisce il testo letteralmente, inclusi spazi, interruzioni di riga, caratteri cinesi, emoji e caratteri come `^+#{ENTER}`. **Incolla e ripristina appunti** è il metodo predefinito: usa temporaneamente gli appunti e ne ripristina il **testo** precedente dopo una breve attesa. Se contengono immagini, HTML, elenchi di file o altri dati non testuali, oppure non è possibile controllarli, il testo viene digitato direttamente senza modificare gli appunti. `paste_delay_ms` compare solo con `paste`: l’interfaccia consente 50–5000 ms, con 150 ms come valore predefinito. **Digita caratteri** usa l’input Unicode senza gli appunti. Entrambi i metodi inviano l’input all’app che riceve la tastiera.
- **Inserisci data e ora** usa l’orologio locale del sistema e il metodo di uscita scelto. I formati includono data ISO, data cinese, data statunitense, ora e data con ora. Un modello personalizzato accetta `YYYY`, `MM`, `DD`, `HH`, `mm` e `ss`, distinguendo maiuscole e minuscole. Gli altri caratteri sono letterali; gli apici singoli proteggono il testo letterale e `''` inserisce un apice. Per esempio, `YYYY-MM-DD HH:mm:ss` produce una marca temporale. Gli apici non chiusi vengono rifiutati.
- **Copia selezione come testo semplice** invia Ctrl+C / Command+C, attende fino a 500 ms un cambiamento di versione degli appunti, poi sostituisce il contenuto copiato con il solo testo. Se la copia non termina o non contiene testo, segnala un errore e conserva il contenuto degli appunti. Prima di usarla, seleziona il testo e mantieni l’app in primo piano.
- Le azioni di disposizione usano lo stesso bersaglio del gesto delle altre azioni sulle finestre: la finestra sotto il cursore all’inizio del gesto. Windows usa il posizionamento nativo delle finestre; Mac usa Accessibilità e l’area utilizzabile dello schermo. Le dimensioni minime e le restrizioni delle app possono impedire di occupare esattamente metà schermo. Su Mac esci prima dallo schermo intero nativo. **Sposta sul monitor successivo** scorre gli schermi in un ordine stabile, conserva posizione relativa e stato di ingrandimento, e non fa nulla con un solo schermo.
- Dopo **Spegni schermo**, un input può riattivare gli schermi. **Metti in stop** richiede la normale sospensione del sistema, che l’account o i criteri del sistema possono negare. Se un’azione nativa fallisce, viene scritta una riga nel log e appare un breve messaggio sullo schermo. **Sospendi / riprendi gesti** usa lo stesso stato di pausa dell’icona nell’area di notifica e della scorciatoia; usa uno dei due per riprendere i gesti sospesi. **Apri impostazioni** apre la finestra abituale.

## Screenshot, riconoscimento del testo e blocco sullo schermo

Tutte e quattro le azioni sono disponibili su Windows e su macOS 14 o versioni successive. «Cattura e annota» blocca l’intero schermo; dopo aver selezionato un’area o fatto clic su una finestra puoi annotare, prelevare colori e poi copiare o salvare come PNG. «Cattura e riconosci testo» legge il testo di un’area, mentre «Cattura e invia all’IA» invia lo screenshot al modello che hai configurato per spiegarlo, riassumerlo, tradurlo o estrarne una tabella. Tutte possono usare l’area disegnata con un gesto: disegna un cerchio o un riquadro e, al rilascio, il suo riquadro di delimitazione diventa la selezione. Se l’area è troppo piccola, la selezioni tu stesso. Per il testo puoi anche scegliere «Prima regola», e tutte e quattro si possono impostare per selezionare sempre a mano. «Cattura e fissa sullo schermo» per impostazione predefinita fissa sul posto l’area disegnata dal gesto, senza aprire la schermata di cattura; se l’area è troppo piccola o l’attivazione non disegna una traccia, la selezioni tu stesso e viene fissata al rilascio del mouse.

**Linux** · [Cattura e annota](actions.md) · `kde-spectacle` + `kdialog` — Le immagini vengono copiate in PNG. WASD sposta il punto di campionamento del colore. Ctrl+T riconosce e copia in locale il testo dell’immagine annotata; il testo oscurato non viene riconosciuto.

**Windows · macOS 14+ · Linux** · Comandi della schermata di cattura:

| Per fare | Azione |
|---|---|
| Selezionare | Trascina per selezionare un’area, oppure fai clic per scegliere la finestra sotto il mouse; trascina un bordo o un angolo per regolare e usa le frecce per rifinire (Ctrl per allargare, Shift per restringere); Ctrl+A seleziona il monitor corrente, R ripristina l’ultima selezione; WASD sposta il cursore di 1 pixel. Dopo aver disegnato le annotazioni la selezione non si può più trascinare né rifinire; regolala prima di annotare. Ctrl+A o R cambiano comunque la selezione e cancellano le annotazioni |
| Annotare | Scegli Rettangolo, Ellisse, Freccia, Penna, Evidenziatore, Testo, Mosaico o Sfocatura nella barra degli strumenti; tieni premuto Shift per disegnare un quadrato, un cerchio o una freccia a scatti di 45°; la rotellina cambia lo spessore e il colore si sceglie nel pannello |
| Modificare le annotazioni | Senza strumento selezionato, fai clic su un rettangolo, un’ellisse o una freccia per selezionarlo; poi trascinalo, ridimensionalo con le maniglie, cambia colore e spessore, oppure premi Delete per eliminarlo; con lo strumento Testo, fai clic su un testo esistente per continuare a modificarlo, oppure tieni premuto e trascina per spostarlo |
| Annullare, ripetere | Ctrl+Z, Ctrl+Y |
| Copiare | Invio, Ctrl+C o doppio clic sulla selezione; gli appunti ricevono sia una bitmap sia un PNG. Se la schermata è stata aperta dall’azione «Cattura e riconosci testo», questi comandi riconoscono il testo |
| Salvare | Ctrl+S per salvare con nome; Ctrl+Shift+S per salvare rapidamente nella cartella impostata nell’azione, oppure in «Immagini\Mousetroke» se è vuota |
| Riconoscere il testo | Ctrl+T o «Riconosci testo» nella barra degli strumenti |
| Fissare sullo schermo | (Windows · macOS 14+) F3 o la puntina nella barra degli strumenti |
| Prelevare un colore | La lente compare automaticamente durante la selezione; durante l’annotazione Alt la mostra o la nasconde; C copia il colore sotto il mouse, Shift passa da esadecimale a RGB |
| Uscire | Esc; il clic destro torna indietro di un livello alla volta: scarta ciò che stai disegnando, deseleziona, posa lo strumento, annulla la selezione e infine esce |

**Windows** · Motori di «Riconosci testo»:

- **Automatico**: usa WeChat quando il componente OCR del WeChat locale è disponibile e passa al motore integrato in Windows se il riconoscimento di WeChat non riesce.
- **Integrato in Windows**: usa il riconoscimento del testo del sistema, che richiede l’installazione della lingua corrispondente. Se manca, aggiungi una lingua in Impostazioni di Windows, sotto «Ora e lingua > Lingua e area geografica».
- **WeChat**: richiama il componente OCR del WeChat 4.x installato su questo computer. Prima devi usare una volta «Estrai testo» su un’immagine in WeChat per scaricare il componente. Mousetroke non include alcun file di WeChat; dopo un aggiornamento di WeChat potrebbe smettere di funzionare per un po’ e in tal caso «Automatico» passa al motore integrato in Windows.
- **Modello di IA**: invia lo screenshot al servizio che hai configurato. Viene caricato solo se scegli questo motore; «Automatico» non lo usa mai. L’immagine viene prima compressa e, se hai selezionato l’area a mano, viene inviata l’immagine con le annotazioni.

Per impostazione predefinita il risultato appare in un piccolo pannello accanto alla selezione, dove puoi selezionare il testo, copiare, tradurre o cercare. Se «Dopo la lettura» è impostato su «Copiare subito», va negli appunti senza mostrare il pannello; le azioni di riconoscimento create prima di questa versione continuano a copiare subito. Se il motore è «Modello di IA» e il modello può tradurre, viene usato per primo e la traduzione resta nel pannello; altrimenti il servizio di traduzione scelto si apre nel browser. Se aggiungi annotazioni, WeChat e Windows riconoscono il testo dell’immagine annotata. Il testo oscurato non viene riconosciuto. Se non viene trovato testo o il motore non è disponibile, gli appunti restano invariati e compare solo un avviso. Né l’immagine né il testo riconosciuto vengono scritti nel registro.

Su Mac, Automatico e WeChat usano il riconoscimento integrato. Il riconoscimento e le richieste con IA condividono il fornitore e salvano la chiave nel portachiavi di macOS. Se scegli l’IA, il servizio riceve la cattura dell’area. Ricerca e traduzione web inviano il testo al sito scelto. Il riconoscimento richiede l'autorizzazione Registrazione dello schermo, perché per riconoscere il testo si acquisisce prima un'immagine dello schermo. macOS la chiede al primo utilizzo. Dopo averla concessa basta cerchiare di nuovo il testo, senza riavviare. Senza autorizzazione non si acquisisce né si legge nulla. Quando selezioni l'area manualmente, premi Invio, fai doppio clic o usa il pulsante di riconoscimento; regola con le frecce (tieni premuto ⌥ per ampliare, ⇧ per ridurre), ⌘A seleziona l'intero schermo ed Esc esce. Sul Mac, premi ⌘C per copiare l’immagine fissata. Regola l’opacità con ⌘ e la rotellina o con il cursore nel menu contestuale. Se F3 apre Mission Control, premi Fn+F3.

Un’immagine fissata resta nel punto in cui è stato fatto lo screenshot e rimane anche dopo la chiusura della schermata di cattura; puoi fissarne più di una contemporaneamente. Trascina per spostare, trascina un bordo o un angolo o usa la rotellina per ingrandire o ridurre, Ctrl+rotellina per cambiare l’opacità, doppio clic o Esc per chiudere e Ctrl+C per copiare; il menu contestuale offre anche Salva con nome, Riconosci testo e Dimensioni effettive. Per mostrare solo una parte dell’immagine, tieni premuto Shift mentre trascini un bordo o un angolo, oppure scegli Regola area visibile nel menu contestuale e poi trascina; premi Enter o Esc o fai clic fuori dall’immagine per terminare. L’originale resta: trascina verso l’esterno per recuperarlo o scegli Mostra immagine intera nel menu contestuale. Copia, Salva con nome e Riconosci testo usano solo la parte visibile.

### Cattura e invia all’IA

- **Configurazione**: la prima volta scegli fornitore e modello, inserisci la chiave API ed esegui il test per salvare. «Cattura e invia all’IA» e il riconoscimento del testo con il modello di IA condividono questa configurazione. La chiave è salvata cifrata su questo PC e non viene mai inclusa nelle impostazioni esportate o sincronizzate.
- **Cosa deve fare**: scegli spiegare, riassumere, tradurre, estrarre una tabella o risolvere, oppure scrivilo con parole tue in «Istruzioni».
- Su Mac il pannello mostra il Markdown formattato. «Copia» conserva la risposta originale.
- **Windows** · **Risultato**: il pannello mostra una miniatura dello screenshot e poi la risposta. Fai clic sulla miniatura per ingrandirla nel pannello; un altro clic o Esc la riduce. Il Markdown viene mostrato formattato e **Copia** restituisce il testo originale del modello; solo una tabella viene copiata in una forma da incollare in Excel. Se non ti convince, fai clic su **Rigenera** o scrivi prima una richiesta aggiuntiva. Sfoglia i risultati precedenti con **‹ 2/3 ›** in alto a destra; vengono eliminati alla chiusura del pannello. Puoi trascinare il pannello da un’area vuota e resta dove lo lasci.
- **Immagine**: viene compressa automaticamente prima dell’invio, con al massimo 2560 pixel sul lato lungo. Viene inviata appena finisci di selezionare, senza un passaggio per annotare o oscurare: non includere contenuti riservati.
- **Dove va**: lo screenshot e la richiesta vanno direttamente al fornitore o all’indirizzo configurato, senza passare da un server di Mousetroke. Con un servizio su questo PC, come Ollama, lo screenshot viene inviato solo a quel servizio; se scegli un modello cloud, è il servizio a inoltrarlo. Costi e uso dei dati dipendono dal fornitore: verificali prima di inviare contenuti riservati.

## Catalogo

Le tabelle seguenti sono generate dal registro e includono tutte le 118 voci. ✓ indica che l’azione è implementata sulla piattaforma; la disponibilità dipende comunque dall’app, dall’hardware e dalle autorizzazioni necessarie.

<!-- action-library:generated:start -->

### Browser

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Indietro<br>`browser.back` | Funziona nei browser web. | — | ✓ | ✓ |
| Avanti<br>`browser.forward` | Funziona nei browser web. | — | ✓ | ✓ |
| Aggiorna<br>`browser.reload` | Funziona nei browser web. | — | ✓ | ✓ |
| Ricarica senza cache<br>`browser.hard_reload` | Funziona nei browser web. | — | ✓ | ✓ |
| Nuova scheda<br>`browser.new_tab` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Chiudi scheda<br>`browser.close_tab` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Riapri scheda chiusa<br>`browser.reopen_tab` | Funziona nei browser web. | — | ✓ | ✓ |
| Scheda precedente<br>`browser.prev_tab` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Scheda successiva<br>`browser.next_tab` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Nuova finestra<br>`browser.new_window` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Nuova finestra privata<br>`browser.private_window` | Chrome, Edge e Safari; Firefox usa una scorciatoia diversa. | — | ✓ | ✓ |
| Vai alla barra degli indirizzi<br>`browser.address_bar` | Funziona nei browser web. | — | ✓ | ✓ |
| Trova nella pagina<br>`browser.find` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Aggiungi pagina ai preferiti<br>`browser.bookmark` | Funziona nei browser web. | — | ✓ | ✓ |
| Ingrandisci<br>`view.zoom_in` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Riduci<br>`view.zoom_out` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Reimposta zoom<br>`view.zoom_reset` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |

### Modifica

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Vai in cima<br>`view.top` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Vai in fondo<br>`view.bottom` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Pagina su<br>`view.page_up` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Pagina giù<br>`view.page_down` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Copia<br>`edit.copy` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Taglia<br>`edit.cut` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Incolla<br>`edit.paste` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Incolla e Invio<br>`edit.paste_enter` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Incolla come testo semplice<br>`edit.paste_plain` | App con incolla senza formattazione; la scorciatoia può variare. | — | ✓ | ✓ |
| Seleziona tutto<br>`edit.select_all` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Annulla<br>`edit.undo` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Ripeti<br>`edit.redo` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Salva<br>`edit.save` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Invio<br>`key.enter` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Backspace<br>`key.backspace` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Delete<br>`key.delete` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Annulla (Esc)<br>`key.escape` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |
| Schermo intero<br>`view.fullscreen` | Browser, editor e altre app che supportano questa scorciatoia. | — | ✓ | ✓ |

### Testo

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Inserisci testo<br>`text.type` | Campi di testo; incolla e ripristina gli appunti per impostazione predefinita. | Testo (`text`): obbligatorio<br>Metodo di inserimento (`method`): Incolla e ripristina appunti (`paste`) / Digita caratteri (`type`); predefinito: Incolla e ripristina appunti<br>Attesa dopo incolla (ms) (`paste_delay_ms`): predefinito: `150`; solo se Metodo di inserimento è Incolla e ripristina appunti | ✓ | ✓ |
| Inserisci data e ora<br>`text.datetime` | Campi di testo; usa data e ora locali. | Formato data e ora (`format`): 2026-10-24 (`date_iso`) / 2026年10月24日 (`date_local`) / 10/24/2026 (`date_us`) / 14:30 (`time`) / 2026-10-24 14:30 (`datetime`) / Personalizzato (`custom`); predefinito: 2026-10-24<br>Formato personalizzato (`custom_format`): predefinito: `YYYY-MM-DD`; solo se Formato data e ora è Personalizzato<br>Metodo di inserimento (`method`): Incolla e ripristina appunti (`paste`) / Digita caratteri (`type`); predefinito: Incolla e ripristina appunti<br>Attesa dopo incolla (ms) (`paste_delay_ms`): predefinito: `150`; solo se Metodo di inserimento è Incolla e ripristina appunti | ✓ | ✓ |
| Ricerca web<br>`text.search` | Usa il browser predefinito; seleziona prima il testo nell’app attuale. Se è un URL, viene aperto direttamente. | Motore di ricerca (`engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`) / Personalizzato (`custom`); Baidu con l’interfaccia in cinese semplificato; Google nelle altre lingue<br>URL personalizzato (`url`): predefinito: `https://www.google.com/search?q=%MS_SELECTED_TEXT%`; solo se Motore di ricerca è Personalizzato | ✓ | ✓ |
| Traduci il testo selezionato<br>`text.translate` | Usa il browser predefinito; seleziona prima il testo nell’app attuale. | Servizio di traduzione (`service`): Google Traduttore (`google`) / DeepL (`deepl`) / Traduttore Bing (`bing`); predefinito: Google Traduttore<br>Lingua di destinazione (`target_language`): Segui lingua dell’interfaccia (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); predefinito: Segui lingua dell’interfaccia | ✓ | ✓ |
| Apri l’URL selezionato<br>`text.open_selected_url` | Usa il browser predefinito; seleziona prima il testo nell’app attuale. | — | ✓ | ✓ |
| Copia selezione come testo semplice<br>`text.copy_plain` | App che copiano testo; rimuove la formattazione dagli appunti. | — | ✓ | ✓ |

### Finestre

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Riduci a icona<br>`window.minimize` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Ingrandisci / ripristina<br>`window.toggle_maximize` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Ingrandisci<br>`window.maximize` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Ripristina<br>`window.restore` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Chiudi finestra<br>`window.close` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Esci dall’app<br>`app.quit` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓ |
| Termina processo<br>`app.kill` | Forza la chiusura dell’app; il lavoro non salvato andrà perso. | — | ✓ | ✓ |
| Sempre in primo piano<br>`window.toggle_topmost` | Attiva o disattiva sempre in primo piano per la finestra di destinazione. | — | ✓ | macOS non consente di tenere in primo piano le finestre di altre app |
| Disponi nella metà sinistra<br>`window.snap_left` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Disponi nella metà destra<br>`window.snap_right` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Centra finestra<br>`window.center` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Sposta sul monitor successivo<br>`window.next_monitor` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Sposta sul monitor precedente<br>`window.prev_monitor` | Si applica alla finestra di destinazione del gesto. | — | ✓ | ✓<br>Richiede il permesso Accessibilità. |
| Nascondi l’app attuale<br>`app.hide` | Nascondi l’applicazione corrente. | — | Questa azione è supportata solo su macOS. | ✓ |

### Desktop e sistema

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Cambia app<br>`desktop.switch_app` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Visualizzazione attività / Mission Control<br>`desktop.task_view` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Mostra desktop<br>`desktop.show` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Desktop virtuale precedente<br>`desktop.prev` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Desktop virtuale successivo<br>`desktop.next` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Menu Start / Spotlight<br>`desktop.launcher` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Apri gestore file<br>`desktop.files` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Cronologia appunti<br>`desktop.clipboard_history` | Apri la cronologia degli appunti. | — | ✓ | Questa azione non è ancora disponibile. |
| Emoji e simboli<br>`desktop.emoji` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Centro notifiche<br>`desktop.notifications` | Apri il Centro Notifiche. | — | ✓ | Questa azione è supportata solo su Windows. |
| Blocca schermo<br>`system.lock` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Gestione attività / Monitoraggio Attività<br>`system.task_manager` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Finestra Uscita forzata<br>`system.force_quit_dialog` | Apri la finestra Uscita forzata applicazioni. | — | Questa azione è supportata solo su macOS. | ✓ |
| Impostazioni di sistema<br>`system.settings` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Calcolatrice<br>`system.calculator` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Spegni schermo<br>`system.display_off` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |
| Metti in stop<br>`system.sleep` | Azione di sistema; alcuni comportamenti dipendono dalle scorciatoie configurate. | — | ✓ | ✓ |

### Screenshot

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Cattura e annota<br>`capture.snip` | Seleziona un’area o una finestra, disegna, oscura o preleva un colore, poi copia o salva. | Area da catturare (`selection`): Selezionare (`snip_manual`) / Area del gesto (`snip_gesture`); predefinito: Selezionare<br>Dopo la cattura (`result`): Annotare (`snip_edit`) / Copiare subito (`snip_copy`); predefinito: Annotare<br>Cartella di salvataggio rapido (`folder`): facoltativo; solo se Dopo la cattura è Annotare | ✓ | ✓<br>La registrazione dello schermo consente di catturare l’area selezionata. Il riconoscimento integrato avviene in locale. Solo scegliendo l’IA si invia la cattura dell’area al servizio configurato. Non occorre riavviare. |
| Cattura e fissa sullo schermo<br>`capture.pin` | L’immagine catturata resta in primo piano, comoda da consultare. | Area da catturare (`selection`): Area del gesto (`pin_gesture`) / Selezionare (`snip_manual`); predefinito: Area del gesto | ✓ | ✓<br>La registrazione dello schermo consente di catturare l’area selezionata. Il riconoscimento integrato avviene in locale. Solo scegliendo l’IA si invia la cattura dell’area al servizio configurato. Non occorre riavviare. |
| Cattura e riconosci testo<br>`capture.ocr` | Legge il testo in immagini e video per copiarlo, tradurlo o cercarlo. | Area da leggere (`selection`): Area del gesto (`ocr_gesture`) / Prima regola (`snip_gesture`) / Selezionare (`snip_manual`); predefinito: Area del gesto<br>Dopo la lettura (`result`): Mostrare pannello (`ocr_panel`) / Copiare subito (`ocr_copy`); predefinito: Mostrare pannello<br>Motore OCR (`engine`): Automatico (`ocr_auto`) / WeChat (`ocr_wechat`) / Integrato in Windows (`ocr_system`) / Modello di IA (`ocr_llm`); predefinito: Automatico<br>Servizio di traduzione (`service`): Google Traduttore (`google`) / DeepL (`deepl`) / Traduttore Bing (`bing`); predefinito: Google Traduttore; solo se Dopo la lettura è Mostrare pannello<br>Lingua di destinazione (`target_language`): Segui lingua dell’interfaccia (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); predefinito: Segui lingua dell’interfaccia; solo se Dopo la lettura è Mostrare pannello<br>Motore di ricerca (`search_engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`); Baidu con l’interfaccia in cinese semplificato; Google nelle altre lingue; solo se Dopo la lettura è Mostrare pannello | ✓ | ✓<br>Richiede l'autorizzazione Registrazione dello schermo, perché per riconoscere il testo si acquisisce prima un'immagine dello schermo. macOS la chiede al primo utilizzo. Dopo averla concessa basta cerchiare di nuovo il testo, senza riavviare. Senza autorizzazione non si acquisisce né si legge nulla. |
| Cattura e invia all’IA<br>`capture.llm` | Un modello di IA spiega, riassume, traduce o estrae una tabella. | Cosa deve fare (`task`): Spiega (`llm_explain`) / Riassumi (`llm_summarize`) / Traduci (`llm_translate`) / Estrai tabella (`llm_table`) / Risolvi (`llm_solve`); predefinito: Spiega<br>Istruzioni (`prompt`): facoltativo<br>Area da catturare (`selection`): Area del gesto (`snip_gesture`) / Selezionare (`snip_manual`); predefinito: Area del gesto<br>Al termine (`result`): Mostrare pannello (`ocr_panel`) / Copiare subito (`ocr_copy`); predefinito: Mostrare pannello | ✓ | ✓<br>Richiede l'autorizzazione Registrazione dello schermo, perché per riconoscere il testo si acquisisce prima un'immagine dello schermo. macOS la chiede al primo utilizzo. Dopo averla concessa basta cerchiare di nuovo il testo, senza riavviare. Senza autorizzazione non si acquisisce né si legge nulla. |
| Screenshot di sistema<br>`capture.region` | Seleziona un’area con lo strumento del sistema. | — | ✓ | ✓ |
| Screenshot di sistema a schermo intero<br>`capture.screen` | Salva l’intero schermo come immagine, senza selezionare nulla. | — | ✓ | ✓ |
| Apri lo strumento di cattura del sistema<br>`capture.tool` | Per screenshot ritardati e registrazione dello schermo. | — | ✓<br>La registrazione richiede Windows 11. | ✓ |

### Media

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Riproduci / pausa<br>`media.play_pause` | Tasti multimediali di sistema; richiede il supporto del lettore. | — | ✓ | ✓ |
| Traccia precedente<br>`media.previous` | Tasti multimediali di sistema; richiede il supporto del lettore. | — | ✓ | ✓ |
| Traccia successiva<br>`media.next` | Tasti multimediali di sistema; richiede il supporto del lettore. | — | ✓ | ✓ |
| Alza il volume<br>`media.volume_up` | Tasti multimediali di sistema; richiede il supporto del lettore. | Passo per azione (%) (`step`): predefinito: `2` | ✓ | ✓ |
| Abbassa il volume<br>`media.volume_down` | Tasti multimediali di sistema; richiede il supporto del lettore. | Passo per azione (%) (`step`): predefinito: `2` | ✓ | ✓ |
| Silenzia<br>`media.mute` | Tasti multimediali di sistema; richiede il supporto del lettore. | — | ✓ | ✓ |
| Imposta volume<br>`media.set_volume` | Imposta il volume di uscita del sistema su un valore fisso. | Volume (%) (`level`): predefinito: `50` | ✓ | ✓ |
| Più luminoso<br>`display.brightness_up` | Luminosità di sistema; dipende da schermo e driver. | Passo per azione (%) (`step`): predefinito: `10` | ✓ | ✓ |
| Meno luminoso<br>`display.brightness_down` | Luminosità di sistema; dipende da schermo e driver. | Passo per azione (%) (`step`): predefinito: `10` | ✓ | ✓ |
| Più contrasto<br>`display.contrast_up` | Aumenta il contrasto dello schermo su cui si trova il mouse; funziona solo con schermi esterni compatibili con DDC/CI, non con lo schermo integrato del portatile. | Passo per azione (%) (`step`): predefinito: `10` | ✓ | Questa azione è supportata solo su Windows. |
| Meno contrasto<br>`display.contrast_down` | Riduce il contrasto dello schermo su cui si trova il mouse; funziona solo con schermi esterni compatibili con DDC/CI, non con lo schermo integrato del portatile. | Passo per azione (%) (`step`): predefinito: `10` | ✓ | Questa azione è supportata solo su Windows. |
| Alza il volume dell’app<br>`media.app_volume_up` | Alza il volume di una singola app (la sua voce nel mixer del volume) senza cambiare il volume di sistema. Può agire sull’app del gesto o su una app specifica che riproduce in background. | Quale app (`target`): App su cui agisce il gesto (`current_app`) / App scelta (`chosen_app`); predefinito: App su cui agisce il gesto<br>App (`app`): obbligatorio; solo se Quale app è App scelta<br>Passo per azione (%) (`step`): predefinito: `10` | ✓ | Questa azione non è ancora disponibile. |
| Abbassa il volume dell’app<br>`media.app_volume_down` | Abbassa il volume di una singola app (la sua voce nel mixer del volume) senza cambiare il volume di sistema. Può agire sull’app del gesto o su una app specifica che riproduce in background. | Quale app (`target`): App su cui agisce il gesto (`current_app`) / App scelta (`chosen_app`); predefinito: App su cui agisce il gesto<br>App (`app`): obbligatorio; solo se Quale app è App scelta<br>Passo per azione (%) (`step`): predefinito: `10` | ✓ | Questa azione non è ancora disponibile. |
| Imposta volume dell’app<br>`media.app_set_volume` | Imposta il volume di una singola app su un valore fisso, senza cambiare il volume di sistema. | Quale app (`target`): App su cui agisce il gesto (`current_app`) / App scelta (`chosen_app`); predefinito: App su cui agisce il gesto<br>App (`app`): obbligatorio; solo se Quale app è App scelta<br>Volume (%) (`level`): predefinito: `50` | ✓ | Questa azione non è ancora disponibile. |
| Silenzia/riattiva app<br>`media.app_mute` | Silenzia una app; eseguendo di nuovo si riattiva l’audio. Le altre app non sono influenzate. | Quale app (`target`): App su cui agisce il gesto (`current_app`) / App scelta (`chosen_app`); predefinito: App su cui agisce il gesto<br>App (`app`): obbligatorio; solo se Quale app è App scelta | ✓ | Questa azione è supportata solo su Windows. |
| Alza il volume del microfono<br>`media.mic_volume_up` | Alza il volume del dispositivo di registrazione predefinito del sistema. | Passo per azione (%) (`step`): predefinito: `10` | ✓ | ✓ |
| Abbassa il volume del microfono<br>`media.mic_volume_down` | Abbassa il volume del dispositivo di registrazione predefinito del sistema. | Passo per azione (%) (`step`): predefinito: `10` | ✓ | ✓ |
| Imposta volume del microfono<br>`media.mic_set_volume` | Imposta il volume del dispositivo di registrazione predefinito del sistema su un valore fisso. | Volume (%) (`level`): predefinito: `50` | ✓ | ✓ |
| Silenzia/riattiva microfono<br>`media.mic_mute` | Silenzia il microfono; eseguendo di nuovo si riattiva. | Al ripristino del suono imposta a (%) (`restore`): predefinito: `50` | ✓<br>Windows usa l’interruttore di silenziamento del microfono di sistema e non cambia il volume, quindi il valore di ripristino qui sotto non viene usato. | ✓<br>Se il dispositivo di ingresso ha un proprio interruttore di silenziamento, viene attivato o disattivato senza cambiare il volume. Per i dispositivi che non ce l’hanno, silenziando il volume di ingresso va a 0 e il volume precedente viene ricordato, e riattivando viene ripristinato; se non c’è un volume ricordato (ad esempio Mousetroke è stato riavviato), si usa il valore impostato qui sotto. |

### Apri

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Apri sito web<br>`open.website` | Apre l’URL specificato nel browser predefinito. | URL (`url`): predefinito: `https://mousetroke.com/` | ✓ | ✓ |
| Apri cartella<br>`open.folder` | Apre il percorso specificato con l’app predefinita di sistema. | Percorso (`path`): obbligatorio | ✓ | ✓ |
| Apri file<br>`open.file` | Apre il percorso specificato con l’app predefinita di sistema. | Percorso (`path`): obbligatorio | ✓ | ✓ |
| Apri o attiva app<br>`open.app` | Apre l’app o attiva la finestra esistente. | App (`app`): obbligatorio<br>Esegui come amministratore (`elevate`): predefinito: `false`; solo Windows; se attivo, avvia sempre una nuova istanza come amministratore invece di passare a una finestra aperta | ✓ | ✓ |

### Divertimento

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Fuochi d’artificio<br>`fun.fireworks` | Lancia fuochi d’artificio sullo schermo del cursore, circa 4 secondi. | — | ✓ | ✓ |
| Coriandoli<br>`fun.confetti` | Getti di coriandoli dai due angoli in basso, circa 4 secondi. | — | ✓ | ✓ |
| Lancia una bomba<br>`fun.bomb` | Lancia una bomba che manda in pezzi lo schermo, circa 5 secondi. | — | ✓ | ✓<br>Su Mac lo schermo non viene catturato, quindi il desktop in sé non si spezza né si deforma. |
| Pioggia di soldi<br>`fun.money_rain` | Piovono buste rosse e monete d’oro, circa 4 secondi. | — | ✓ | ✓ |
| Cuori<br>`fun.hearts` | Una scia di cuori sale dal cursore, circa 4 secondi. | — | ✓ | ✓ |
| Buco nero<br>`fun.black_hole` | Un buco nero sul cursore inghiotte lo schermo e poi lo risputa, circa 3 secondi. | — | ✓ | ✓<br>Su Mac lo schermo non viene catturato, quindi il desktop in sé non si spezza né si deforma. |
| Neve<br>`fun.snow` | La neve scende sullo schermo, circa 10 secondi. | — | ✓ | ✓ |
| Schermo rotto<br>`fun.crack` | Lo schermo si crepa sul cursore e poi si ripara da solo, circa 3 secondi. | — | ✓ | ✓ |
| Pioggia di meteore<br>`fun.meteors` | Lo schermo si scurisce e qualche meteora lo attraversa, circa 5 secondi. | — | ✓ | ✓ |

### Mousetroke

| Azione / ID | Funzione e ambito d’uso | Parametri | Windows | Mac |
|---|---|---|---|---|
| Sospendi / riprendi gesti<br>`mousetroke.toggle_pause` | Sospende o riprende il riconoscimento gesti di Mousetroke. | — | ✓ | ✓ |
| Apri impostazioni<br>`mousetroke.settings` | Apre le impostazioni di Mousetroke. | — | ✓ | ✓ |
| Mostra elenco gesti<br>`mousetroke.cheatsheet` | Elenca i gesti dell’app attuale vicino al cursore; scegline uno per eseguirlo. | — | ✓ | ✓ |
| Disattiva i gesti in questa app<br>`mousetroke.disable_here` | Interrompe tutti i gesti nell’app sotto il puntatore. Per annullare, trova l’app nelle impostazioni e riattiva i gesti. | — | ✓ | ✓ |
| Mostra/nascondi pulsante flottante<br>`mousetroke.floater_toggle` | Mostra o nasconde il pulsante flottante delle funzioni sperimentali. Nasconderlo è temporaneo; riappare dopo il riavvio. | — | ✓ | Questa azione è supportata solo su Windows. |
| Mostra pulsante flottante<br>`mousetroke.floater_show` | Mostra il pulsante flottante delle funzioni sperimentali. | — | ✓ | Questa azione è supportata solo su Windows. |
| Nascondi pulsante flottante<br>`mousetroke.floater_hide` | Nasconde temporaneamente il pulsante flottante delle funzioni sperimentali; riappare dopo il riavvio. | — | ✓ | Questa azione è supportata solo su Windows. |

<!-- action-library:generated:end -->

Dopo aver modificato il registro o le traduzioni, imposta `UPDATE_ACTION_DOCS=1` ed esegui `cargo test -p mousetroke-core --test action_docs` per aggiornare i cataloghi di tutte e dieci le lingue. Esegui lo stesso comando senza la variabile per verificare che le tabelle salvate nel repository siano aggiornate.
