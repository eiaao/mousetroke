---
title: "Gesti del mouse"
description: "Registra tracciati e forme del mouse, combina pulsanti, rotella e tasti della tastiera e regola il riconoscimento dei gesti."
order: 3
---

# Gesti del mouse

**Linux** — Tieni premuto Ctrl, Maiusc o Alt prima di premere il pulsante destro, centrale o laterale. Rilascia il tasto dopo il gesto per inviare le scorciatoie. Il pulsante sinistro si può combinare con gli altri pulsanti o la rotellina, ma non con la tastiera.

## Registrare un tracciato direzionale

Apri **Tutte le app → Gesti del mouse → Nuovo gesto**. Dagli un nome, poi scegli **Come inizia**: **Tenere premuto il pulsante destro**, **Tenere premuto il pulsante centrale**, **Tenere premuto il pulsante laterale 1** o **Tenere premuto il pulsante laterale 2**. I pulsanti laterali corrispondono a X1 e X2.

Nell'area di disegno, tieni premuto il pulsante sinistro o destro, disegna e rilascia. L'area di registrazione accetta entrambi i pulsanti, indipendentemente dall'attivatore scelto. I segmenti retti diventano un tracciato direzionale, come `←` o `↓→`; ridisegna per sostituirlo. Clicca **Scegli azione**, cerca o esplora la [libreria delle azioni](action-library.md), poi seleziona un’azione predefinita e compila i parametri necessari. Registra una scorciatoia personalizzata con **Invia una scorciatoia…** in cima al selettore e usa **Avanzate** per comandi, Lua o menu; consulta [Azioni](actions.md). Prova il gesto fuori dalle impostazioni con il pulsante di attivazione effettivo.

## Registrare una forma

Le curve come C, O o S sono gesti a forma. Il registratore rileva automaticamente una linea o una forma. Se serve, clicca **Usare come forma** o **Usare come tracciato** dopo aver disegnato, oppure scegli **+ Aggiungi un passaggio → Disegnare una forma**.

Disegna la stessa forma 2–3 volte, mantenendo lo stesso punto di partenza e la stessa direzione. Rilascia dopo ogni campione. Serve almeno un campione valido per salvare; il registratore conserva fino a cinque campioni e può rimuovere i singoli campioni. Fai attenzione ai suoi messaggi su coerenza e conflitti. I gesti a forma vengono eseguiti quando rilasci il pulsante di attivazione.

## Aggiungere pulsanti, rotella o tasti

Sotto **Poi**, clicca **+ Aggiungi un passaggio**. Puoi aggiungere **Disegnare un tracciato**, **Disegnare una forma**, un pulsante del mouse sotto **Cliccare con un pulsante del mouse**, **Su** / **Giù** sotto **Girare la rotella**, oppure **Tenere premuto un tasto**. L'ultima opzione registra il tasto della tastiera che premi.

Per esempio, parti dal pulsante destro e aggiungi un clic sinistro, oppure aggiungi la rotella verso l'alto per eseguire ripetutamente un'azione sul volume mentre tieni premuto l'attivatore. I passaggi sono ordinati: eseguili nell'ordine mostrato mantenendo premuto il pulsante di attivazione. Rimuovi un passaggio con il suo pulsante ×.
In **Tieni premuti i modificatori** seleziona Ctrl, Maiusc o Alt (e ⌘ su Mac) per usarli insieme al pulsante di attivazione. Su Linux, tieni premuti prima i modificatori. Su Windows e macOS puoi premerli anche dopo il pulsante di attivazione; funziona anche un modificatore più un semplice clic del pulsante di attivazione (ad esempio **Maiusc + pulsante destro**). I tasti modificatori sinistro e destro contano come lo stesso tasto. Nell'elenco dei gesti, questi gesti sono descritti iniziando dal modificatore e mostrano un piccolo badge sull'icona. Se nessun gesto usa il modificatore che tieni premuto, i gesti senza di esso vengono riconosciuti come al solito.


### Tenere premuto il pulsante sinistro + tasti o pulsanti del mouse

Quando **Come inizia** è **Tenere premuto il pulsante sinistro**, puoi aggiungere tasti della tastiera, oppure i pulsanti destro, centrale o laterali da **Cliccare con un pulsante del mouse**: un passo (come `B`) o una sequenza (come `E` poi `W`, oppure `1` due volte). Tieni premuto il pulsante sinistro, premi i tasti e rilascia il pulsante per eseguire l’azione. Appena premi un tasto che prosegue un gesto, un suggerimento nella parte inferiore dello schermo mostra i tasti premuti finora, o il nome del gesto quando ne resta uno solo e tutti i suoi tasti sono stati premuti. Se poi premi un tasto che non prosegue alcun gesto, questo tentativo viene annullato e rilasciare il pulsante sinistro non fa nulla. Il normale clic sinistro, il trascinamento e la selezione del testo non sono influenzati: mentre il pulsante sinistro è premuto, vengono intercettati solo i tasti che proseguono un gesto, mai Ctrl, Maiusc, Alt e Win. Se non premi il primo tasto della tastiera entro 3 secondi dalla pressione del pulsante sinistro, per quella pressione non viene intercettato alcun tasto della tastiera (i pulsanti del mouse non sono soggetti a questo limite). È comodo per tenere la mano sinistra sulla tastiera, per esempio: trascinare per selezionare del testo, continuare a tenere premuto il pulsante sinistro, premere `B` e poi rilasciare il pulsante per cercare la selezione con Bing. Puoi anche usare solo il mouse: associa **Tenere premuto il pulsante sinistro + cliccare con il pulsante destro** a «Copia», trascina per selezionare del testo, continua a tenere premuto il pulsante sinistro, clicca con il pulsante destro e rilascia; la selezione viene copiata e non compare il menu contestuale.

Se dopo aver premuto il pulsante sinistro premi tasti o clicchi pulsanti del mouse senza muoverti, al rilascio l’app riceve un clic sinistro, quindi tenere premuto su un link o un pulsante lo attiva. Per le azioni non legate alla selezione, come chiudere una scheda o tornare in cima, è più adatto **Tenere premuto il pulsante destro + cliccare con il pulsante sinistro**: quel clic sinistro non viene mai passato all’app.

Quando rilasci il pulsante sinistro, Mousetroke passa prima il rilascio all’app e poi esegue l’azione, così azioni come seleziona tutto o rinomina non vengono annullate da quel clic. Le azioni che usano il testo selezionato (come cercare o tradurre la selezione, o un URL o un comando con `%MS_SELECTED_TEXT%`) leggono il testo prima del rilascio, e un’azione che si limita a copiare o tagliare (Ctrl+C o Ctrl+X su Windows, ⌘C o ⌘X su Mac) viene eseguita anch’essa prima del rilascio. Se l’azione è uno script Lua, un menu o una copia insieme ad altri tasti, tenendo premuto fermo su un testo già selezionato la selezione può andare persa; usa invece una delle azioni sopra.

Puoi anche aggiungere un solo passo con la rotella (Su o Giù in **Girare la rotella**), per esempio per regolare il volume tenendo premuto il pulsante sinistro: premi il pulsante sinistro senza muovere il mouse e ruota la rotella; l’azione viene eseguita a ogni scatto, tutte le volte che vuoi. Se dopo la pressione hai spostato il mouse (per esempio scorrendo mentre selezioni del testo) o uno scatto è già arrivato all’app durante questa pressione, la rotella scorre come al solito. La rotella deve essere l’unico passo e non si può combinare con i tasti. L’app riceve comunque la pressione e il rilascio del pulsante sinistro, quindi al rilascio viene fatto clic dove hai premuto; la scelta più sicura è tenere premuto su un’area vuota o sul desktop.

Per i gesti direzionali, **Esegui appena riconosciuto** esegue senza attendere il rilascio. I gesti con la rotella vengono già eseguiti a ogni scatto e non ne hanno bisogno. Le forme attendono sempre il rilascio. **Non mostrare il nome del gesto mentre disegni** nasconde il nome per quell'associazione.

## Riconoscimento e aspetto

Sotto **Preferenze → Riconoscimento**:

| Impostazione | Effetto |
|---|---|
| Quanto restare fermo perché diventi un clic | Predefinito 500 ms; cursore 150–1500 ms. Restare fermi per questo tempo senza muoversi fa passare un normale clic/trascinamento. |
| Pausa a metà gesto prima di annullarlo | Predefinito 10 s; cursore 1–10 s. Quando compare la scia, restare fermi per questo tempo annulla il gesto, come premere Esc mentre disegni: non viene eseguita alcuna azione e al rilascio non compare il menu contestuale. Muovere il mouse, girare la rotella o premere un altro pulsante o tasto fa ripartire il tempo; un leggero tremolio non conta come movimento. Le pressioni lunghe dei tasti laterali e quelle in cui è già stata eseguita un’azione con la rotella non vengono annullate. |
| Sensibilità del tracciato | Predefinito 30 px; cursore 10–80 px. Valori più bassi riconoscono tracciati più corti ma rendono più facili i gesti involontari. |

In **Aspetto** trovi **Tema dell’interfaccia** (Sistema, Chiaro o Scuro; si applica subito alla finestra delle impostazioni). **Feedback durante il disegno** è un’anteprima dal vivo con tre schede in alto: **Scia**, **Frecce di direzione** e **Nome del gesto**; la barra in basso contiene l’interruttore e le opzioni della scheda corrente. I tre interruttori sono indipendenti. Per esempio, spegnendo solo le frecce durante il disegno vedi solo la scia e il nome compare quando il gesto corrisponde; **Nome del gesto** controlla anche il messaggio **Non riconosciuto** quando nulla corrisponde. I numeri si cambiano con − e + oppure si digitano. La scia ha spessore, colore, opacità, **Alone** (non su Mac, attivo per impostazione predefinita; se lo spegni resta una linea uniforme dello spessore scelto), **Sfuma al termine** e **Grigia se non riconosciuta** (disattivata per impostazione predefinita; se la attivi, la scia è grigia finché non corrisponde a un gesto). Con **Nome del gesto** attivo, al rilascio la scia sparisce subito, senza sfumare. Frecce e nome del gesto condividono dimensione (16–96 px, predefinita 24 px; aumentabile sugli schermi ad alta risoluzione), colore e opacità. La durata (0,3–3 s, predefinita 0,6 s: per quanto restano visibili il nome del gesto e il messaggio «non riconosciuto» dopo un gesto) si imposta nella scheda **Nome del gesto**. La scia e il testo hanno ciascuno un colore e un’opacità; se non attivi **Grigia se non riconosciuta**, non cambiano colore quando un gesto viene riconosciuto. La scia può anche cambiare colore lungo il percorso: scegli **Arcobaleno** o **Due colori** nel suo elenco di colori e i colori si ripetono con la distanza tracciata; scegli un colore normale per tornare alla tinta unita. Infine c’è **Lancia una bomba se scarabocchi (easter egg)**, attivo per impostazione predefinita: quando un gesto diventa troppo lungo e viene annullato, cade una bomba sul cursore, al massimo una volta ogni 30 secondi e mai nelle app a schermo intero. Qui non c’è un cursore per la soglia di riconoscimento delle forme.

## Trovare, copiare e disattivare

Premi **Ctrl+F** su Windows o **⌘+F** su Mac per cercare nell'elenco attuale per nome, tracciato o azione. Usa **Gesti del mouse** / **Bordi dello schermo** e i filtri per pulsante/posizione; **Disattivati** mostra le voci disattivate.

Con **Ordina**, in alto a destra sopra l’elenco, puoi vedere i gesti in ordine manuale, prima quelli aggiunti di recente, per nome, per tracciato o prima i più usati. Solo l’ordine manuale cambia l’ordine nella configurazione: trascina un gesto per spostarlo, oppure selezionalo e premi Alt+↑/↓ (⌥+↑/↓ su Mac); la modifica si può annullare. Durante una ricerca non si può riordinare: cancella prima la ricerca. Le altre opzioni cambiano solo la visualizzazione, e l’ordine per tracciato tiene vicini i gesti che iniziano allo stesso modo. Gli utilizzi vengono dalle statistiche di questo computer. La scelta viene ricordata su questo computer per tutte le app.

Un singolo clic seleziona soltanto un gesto nell'elenco. Fai doppio clic, premi Invio o fai clic sul pulsante ✎ a destra della riga per aprire l'editor. Mentre l'editor è aperto, facendo clic su un altro gesto passi a quello. A destra di ogni riga viene mostrato cosa fa davvero l'azione, ad esempio il dominio del sito web, il motore di ricerca o il nome della cartella; passa il mouse sopra per vedere il valore completo. Anche la ricerca considera questo testo.

Fai clic con il tasto destro su un gesto nell'elenco e scegli **Duplica**, oppure selezionalo e premi Ctrl+D / ⌘+D. **Copia in / Sposta in…** nel menu contestuale mette un gesto in altre app; vedi [sostituzioni per app](per-app.md). Dai alla copia un tracciato diverso: disegni identici nello stesso ambito vanno in conflitto, quindi non contare sull'ordine dell'elenco per scegliere un'azione. Usa l'interruttore **Attivo** / **Disattivato** dell'editor, oppure Spazio su una riga selezionata dell'elenco, per disattivare un gesto senza eliminarlo. Le associazioni disattivate non riservano più da sole il loro attivatore. **Rinomina** nel menu contestuale, o F2 su un gesto selezionato, lo rinomina direttamente nell’elenco.

Successivo: [libreria dei gesti](gesture-library.md), [bordi dello schermo](screen-edges.md), [sostituzioni per app](per-app.md), [sintassi di invio dei tasti](key-sequences.md).
