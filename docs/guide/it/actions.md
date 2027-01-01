---
title: "Azioni"
description: "Scegli un’azione predefinita dalla libreria o modifica tasti, finestre, app, URL, comandi, menu e Lua nelle azioni avanzate."
order: 5
---

# Azioni

Seleziona o crea un gesto, poi clicca **Scegli azione** sotto **Azione**. Cerca ciò che vuoi fare o esplora una categoria, compila i parametri necessari e clicca **Usa questa azione**. La [libreria delle azioni](action-library.md) elenca tutte le azioni predefinite e la loro disponibilità su Windows e Mac, inclusi testo letterale, data e ora, disposizione delle finestre e alimentazione. La categoria **Divertimento** contiene animazioni a schermo intero, come fuochi d’artificio, una bomba o una pioggia di soldi; vengono riprodotte solo sopra lo schermo e non influiscono su nessuna finestra. Selezionane una e clicca **Provalo** per vedere l’anteprima.

Le azioni esistenti mostrano **Cambia**. Le azioni predefinite che corrispondono a un’azione avanzata modificabile offrono anche **Converti in azione avanzata**; quelle native spiegano perché la conversione non è disponibile. **Invia una scorciatoia…**, in cima al selettore, registra subito una combinazione di tasti; la categoria **Avanzate** apre comandi, Lua e menu. Gli editor seguenti restano disponibili, anche da **Cambia tipo di azione**.

**Linux · Cattura e annota** — Sullo schermo del gesto, traccia un rettangolo, fai clic su una finestra o usa l’area del gesto. Copia subito oppure aggiungi annotazioni, applica il mosaico e campiona i colori prima di copiare o salvare in PNG. La cattura richiede `kde-spectacle` e «Salva con nome» richiede `kdialog`. Non è possibile fissare le immagini sullo schermo.

**Linux · Cattura e riconosci testo / Cattura e invia all’IA** — Cerchia un’area o traccia un rettangolo per copiare il testo o mostrarlo in un pannello. Solo le azioni con un modello inviano la selezione al servizio configurato. Il portafogli di KDE conserva la chiave. Pacchetti per le schermate e il riconoscimento locale

`sudo apt install kde-spectacle tesseract-ocr tesseract-ocr-eng tesseract-ocr-ita`

## Inviare tasti

Per creare questa azione clicca **Invia una scorciatoia…** in cima al selettore, registra o digita una combinazione e clicca **Usa questa azione**; poi modificala qui. Inserisci una [sequenza di tasti](key-sequences.md), oppure clicca **Registra**, premi la scorciatoia e clicca **Fatto**. Per esempio, `^c` copia su Windows; `#c` copia su Mac. **Guida alla sintassi** apre la guida dedicata alla sintassi.

Prima di inviare, Mousetroke attiva la finestra che era sotto il cursore all’inizio del gesto (su Mac la porta anche in primo piano) e i tasti vanno a quella finestra invece che al programma con il focus. Fanno eccezione i gesti sui bordi dello schermo: i loro tasti vanno all’app in primo piano. Per inserire testo letterale, scegli **Inserisci testo** nella [libreria delle azioni](action-library.md), oppure usa l'[input in modalità testo](key-sequences.md#testo-ed-escape) tramite Lua.

## Azioni sulla finestra

Scegli un'operazione, applicata al bersaglio del gesto:

| Operazione | Comportamento |
|---|---|
| Riduci a icona | Riduce a icona la finestra. |
| Ingrandisci / ripristina | Alterna tra dimensione ingrandita e ripristinata. |
| Chiudi | Chiede alla finestra di chiudersi. |
| Sempre in primo piano / annulla | Alterna sempre in primo piano su Windows; non supportato e disattivato nell'editor Mac. |

Il controllo delle finestre su Mac usa Accessibilità. **Ingrandisci / ripristina** preme il pulsante Zoom dell'app, quindi la dimensione risultante segue il comportamento di quell'app; non richiede lo schermo intero nativo e salta le finestre già ridotte a icona. Le applicazioni possono esporre operazioni finestra diverse.

## Aprire un'app

**App** accetta un eseguibile su Windows; **Sfoglia…** lo seleziona. Su Mac usa un ID bundle come `com.apple.Safari`, un percorso `.app` oppure un percorso di eseguibile. **Argomenti** è facoltativo. Su Mac gli argomenti vengono suddivisi gestendo le virgolette; usa percorsi completi per gli eseguibili da riga di comando.

**Se già in esecuzione** offre **Passa ad essa** o **Aprine un'altra**. Windows offre anche **Esegui come amministratore**. Mac non supporta l'elevazione dei privilegi né le opzioni di avvio con filtro finestra. Nell'editor delle azioni attuale non ci sono campi classe/titolo/espressione regolare.

## Aprire un URL

Compila **URL** e, facoltativamente, **Browser**. Lascia vuoto Browser per il browser predefinito. Windows accetta un eseguibile di browser; Mac accetta un ID bundle o un percorso dell'app di browser. I pulsanti **Inserisci** aggiungono il testo selezionato, il testo degli appunti, il nome dell'app, l'ID processo o il titolo della finestra come segnaposto.

Per la ricerca web sul testo selezionato, imposta l'URL su:

```text
https://www.google.com/search?q=%MS_SELECTED_TEXT%
```

Seleziona del testo in un'applicazione, poi esegui il gesto. Il testo viene codificato per l’URL nel modello; i modelli di ricerca e traduzione continuano a usare il servizio scelto anche se la selezione è un indirizzo. Solo quando il campo URL contiene esclusivamente `%MS_SELECTED_TEXT%`, Mousetroke apre direttamente gli indirizzi selezionati che iniziano con `http://`, `https://` o `www.`; `www.` riceve il prefisso `https://`. Gli indirizzi con estensioni comuni, come `github.com/eiaao`, vengono riconosciuti anche senza prefisso. Anche l’azione integrata “Ricerca web” apre direttamente un indirizzo selezionato invece di cercarlo.

## Eseguire un comando

Inserisci il comando nell'area di testo. **Inserisci** aggiunge le variabili. Windows lo esegue tramite un `cmd.exe /C` nascosto; Mac usa `/bin/zsh -c`. Si tratta di sintassi shell, quindi quota correttamente gli argomenti. Il testo sostituito non viene protetto per la shell; evita di passare ai comandi testo selezionato non attendibile.

Per esempio, il seguente comando Windows apre Gestione attività:

```text
taskmgr.exe
```

Su Mac, usa **Aprire un'app** con `com.apple.ActivityMonitor`.

## Media e sistema

L'editor offre **Riproduci / pausa**, **Traccia successiva**, **Traccia precedente**, **Alza il volume**, **Abbassa il volume**, **Silenzia**, **Aumenta luminosità** e **Riduci luminosità**.

La luminosità su Windows si regola per impostazione predefinita di 10 punti percentuali usando DDC/CI con fallback WMI. Per cambiare il passo (da 1 a 50), usa **Più luminoso** o **Meno luminoso** dalla [libreria delle azioni](action-library.md). La luminosità su Mac invia i tasti di luminosità per lo schermo integrato; DDC/CI esterno non è supportato. Su Mac, le funzioni Lua per la luminosità possono leggere e regolare lo schermo integrato. Vedi [bordi dello schermo](screen-edges.md).

## Mostrare un menu

Clicca **+ Aggiungi una voce**, inserisci il **Nome della voce di menu**, poi scegli un'azione dentro ogni voce. Clicca la freccia davanti a una voce, o l'azione sotto il suo nome, per espanderla o comprimerla; le nuove voci si espandono automaticamente. Usa **Sposta su**, **Sposta giù** ed **Elimina la voce di menu** per organizzarlo. Il menu compare nella posizione del gesto. L'editor non espone un campo per il numero di colonne e non offre un altro tipo di menu dentro una voce. Mac e Linux supportano una sola colonna; le impostazioni multi-colonna vengono segnalate come non supportate.

Fai clic sull’icona di una voce per cambiarla o nasconderla. Usa i separatori per raggruppare le voci. Quelle senza azione appaiono in grigio. Su Windows e Linux puoi regolare stile e dimensioni nelle preferenze. Su Mac si usa il menu di sistema. Quando apri le impostazioni, l’app richiede le icone mancanti o scadute ai siti usando solo il dominio di ciascun URL. Il sito può vedere il tuo indirizzo IP e l’ora della richiesta.

## Script Lua

Incolla uno script completo che definisce `ms_action`. L'editor rimanda a [Introduzione a Lua](lua-basics.md), al [riferimento API](lua-api.md) e agli [esempi](lua-examples.md). L'area di testo accetta Tab come due spazi.

<a id="variables"></a>

## Variabili

Usa questi segnaposto in **Aprire un URL → URL**, **Eseguire un comando** e **Aprire un'app → App / Argomenti**. Non vengono espansi nelle stringhe di invio tasti, nel sorgente Lua, nei nomi delle voci di menu né in Browser.

| Variabile | Valore |
|---|---|
| `%MS_SELECTED_TEXT%` | Selezione catturata quando l'azione la richiede; vuota se non disponibile. |
| `%MS_CLIPBOARD_TEXT%` | Testo attuale degli appunti, catturato su richiesta. |
| `%MS_PID%` | ID del processo bersaglio. |
| `%MS_EXE%` | Identità dell'eseguibile bersaglio: percorso su Windows; ID bundle o percorso dell'eseguibile su Mac. |
| `%MS_APP_NAME%` | Parte del nome file dell'identità, che su Mac può essere un ID bundle. |
| `%MS_WID%` | Identificatore della finestra della piattaforma come testo decimale. |
| `%MS_WIN_NAME%` | Titolo della finestra bersaglio; su Mac viene letto tramite Accessibilità quando serve. |
| `%MS_MOUSE_X%`, `%MS_MOUSE_Y%` | Coordinate sullo schermo dell'inizio del gesto. |
| `%MS_MOUSE_Y_FLIP%` | Coordinata inferiore dello schermo virtuale meno la coordinata Y dell'inizio del gesto. |
| `%MS_GESTURE_LEFT%`, `%MS_GESTURE_TOP%`, `%MS_GESTURE_RIGHT%`, `%MS_GESTURE_BOTTOM%` | Coordinate sullo schermo sinistra, superiore, destra e inferiore del riquadro che racchiude il tracciato del gesto (destra e inferiore incluse); presenti solo quando un gesto viene eseguito. |
| `%MS_TARGET_MODE%` | Sempre `UnderCursor`; mantenuto per i vecchi script. |

Le variabili del bersaglio non disponibili possono mancare; i segnaposto sconosciuti restano invariati. Solo il testo selezionato riceve la codifica URL automatica in un modello di URL. Le altre sostituzioni vengono inserite così come sono. Lua usa gli [argomenti di ingresso](lua-basics.md#argomenti-di-ingresso) e le funzioni di `ms` al posto dell'espansione dei segnaposto.
