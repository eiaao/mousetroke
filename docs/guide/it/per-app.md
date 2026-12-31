---
title: "Regole per app"
description: "Aggiungi app, gruppi di app, personalizza gesti, escludi app e configura la pausa a schermo intero con eccezioni per app."
order: 6
---

# Regole per app

## Aggiungere un'applicazione

Clicca **Aggiungi app…** nella barra laterale. Scegli **Gesti solo per essa** o **Disattiva i gesti al suo interno**, poi:

- Seleziona una voce sotto **In esecuzione**.
- Clicca **Scegli una finestra**, poi clicca la finestra dell'applicazione; Esc o il clic destro annulla.
- Usa **Sfoglia…** per scegliere l'applicazione.
- Trascina un'applicazione o il suo collegamento nella finestra delle impostazioni. Mac accetta bundle `.app` ed eseguibili; i suoi ambiti usano gli ID bundle quando disponibili.

Le regole Windows possono corrispondere a un nome di eseguibile o a un percorso completo, senza distinzione tra maiuscole e minuscole. Le identità delle app su Mac di norma hanno l'aspetto di `com.apple.Safari`. Usa il selettore invece di indovinare l'identità. L'ambito dell'app compare nella barra laterale e può avere i propri gesti del mouse e bordi dello schermo.

## Gesti specifici per app e gesti globali

**Tutte le app** contiene i gesti globali. Un gesto specifico per un'app ha priorità sul gesto globale corrispondente. Con **Usa anche i gesti globali** attivo, le associazioni globali restano disponibili quando quelle dell'app non corrispondono. Disattivalo per usare solo i gesti di quell'app.

Per esempio, aggiungi un browser, crea un gesto `↓→` col pulsante destro e assegnagli lì un'azione diversa. Le altre app mantengono l'azione globale di `↓→`. Per copiare una configurazione esistente, usa [Duplica](gestures.md#trovare-copiare-e-disattivare) dentro il suo ambito e modifica l'associazione. Per registrare un tracciato una sola volta e dargli un'azione diversa in ogni app, usa la [libreria dei gesti](gesture-library.md).

L'editor dei gesti mostra dove è salvata l'associazione. Fai clic con il tasto destro sul gesto nell'elenco e scegli **Copia in / Sposta in…**, seleziona le app di destinazione, poi clicca **Copia** o **Sposta**. Puoi scegliere più app già aggiunte contemporaneamente o aggiungere un'app dalla finestra. Le copie hanno impostazioni indipendenti; lo spostamento rimuove l'associazione dall'ambito originale. Se una destinazione ha già lo stesso tracciato, scegli se saltarlo o sostituirlo. L'intera operazione può essere annullata dalla notifica. Un'associazione copiata in un'app con i gesti disattivati viene conservata, ma non verrà eseguita finché i gesti non vengono attivati per quell'app.

## Desktop

**Desktop** nella barra laterale contiene i gesti disegnati su una parte vuota del desktop. Funziona come l'ambito di un'app: puoi dargli gesti propri, scegliere **Usa anche i gesti globali** o disattivare **Usa i gesti**. Su Windows usa per impostazione predefinita i gesti globali e i bordi dello schermo, più due gesti del desktop: il disegno di **Nuova scheda** crea una nuova cartella, e tenere premuto il tasto destro mentre si fa clic con il tasto sinistro rinomina l'icona selezionata.

Sul desktop, chiudere, ridurre a icona, ingrandire o fissare una finestra, uscire da un'app e forzarne l'uscita vengono ignorati, così non possono aprire la finestra di spegnimento né terminare Esplora file.

Le impostazioni provenienti da una versione precedente non hanno **Desktop**, e nemmeno quelle in cui lo hai rimosso: scegli **Desktop** in cima all'elenco **Aggiungi app…**, oppure usa **Scegli una finestra** e clicca sul desktop. Su Windows, aggiungendolo arrivano i due gesti integrati. Con **Usa anche i gesti globali** disattivato, i bordi dello schermo globali ereditati smettono di rispondere sul desktop; i bordi dello schermo impostati in **Desktop** stesso continuano a funzionare.

Su Mac, **Desktop** si può aggiungere in entrambi i modi e all'inizio è vuoto; finché non lo aggiungi, i gesti disegnati lì valgono per l'app in primo piano. Una volta aggiunto, funzionano sulle aree vuote della scrivania e sulle icone, e i widget della scrivania mantengono il proprio menu contestuale; le finestre del Finder contano ancora come Finder. Un **Desktop** sincronizzato da Windows funziona anche su Mac, ma i suoi due gesti integrati inviano tasti di Windows; su Mac cambiali in `#+n` (nuova cartella) e `{ENTER}` (rinomina). I tasti dei gesti della scrivania agiscono dove inizia il gesto. Se inizi su un'icona non selezionata, viene prima selezionata. Se inizi su un'icona selezionata o su un'area vuota, i tasti vengono inviati subito quando la scrivania è attiva, e la selezione resta invariata, anche se multipla. Se la scrivania non è attiva, per esempio perché stai usando una finestra del Finder, Mousetroke fa prima un clic nel punto iniziale e riporta il puntatore dov'era: un'area vuota non cambia la selezione, un'icona diventa l'unica selezionata. Se è premuto un tasto modificatore o un pulsante del mouse, se il punto iniziale è coperto, se nel frattempo premi un tasto o un pulsante o se la scrivania non è pronta entro 1 secondo, non viene inviato nulla e appare «Fai prima clic sulla scrivania, poi traccia di nuovo il gesto». Le sequenze con soli clic o scorrimento non richiedono che la scrivania sia attiva e vengono eseguite direttamente. Il clic automatico è stato provato su macOS 27; se non funziona su una versione precedente, appare lo stesso messaggio.

Su Linux, **Desktop** si può aggiungere solo dall'elenco **Aggiungi app…**; all'inizio è vuoto e non supporta i bordi dello schermo.

## Gruppi di app

Metti un tipo di app in uno stesso gruppo: i gesti del gruppo valgono per tutte le app al suo interno, senza configurarli app per app. Fai clic su **Gruppo** in cima alla barra laterale per crearne uno: parti dai suggeriti **Browser**, **Editor di codice**, **Ufficio** e **Chat** (sono elencate solo le app rilevate su questo computer; puoi aggiungerne o toglierne) oppure crea un gruppo vuoto. Nome e icona si possono cambiare; l’icona può essere una integrata o quella di un’app del gruppo. Un’installazione nuova (primo avvio, ancora nessun file di configurazione) include solo i gruppi con almeno un’app rilevata su questo computer; senza app per l’ufficio, per esempio, non c’è il gruppo **Ufficio**. Non contengono gesti, quindi il comportamento è lo stesso che senza gruppi, e ognuno mantiene l’elenco completo delle app suggerite, così un’app simile installata in seguito ne fa parte automaticamente. Nella finestra di creazione, quelli integrati sono elencati sotto **Gruppi suggeriti**: quelli senza app rilevate su questo computer sono nascosti e quelli già creati compaiono in fondo (puoi comunque crearne un altro).

La pagina del gruppo permette di aggiungere e rimuovere le sue app, impostare **Usa i gesti**, **Usa anche i gesti globali** e **A schermo intero**, e aggiungere gesti e angoli di attivazione come per un’app. Un’app può appartenere a un solo gruppo: cambialo in **Gruppo** nella pagina dell’app, oppure aggiungila dalla pagina di un gruppo per spostarla dal vecchio gruppo. I gruppi nella barra laterale si espandono per elencare le loro app; la riga del gruppo mostra quanti gesti contiene. Compaiono anche le app senza impostazioni proprie: aprile per aggiungere gesti solo per loro. Quando aggiungi un’app puoi scegliere subito il gruppo; aggiungendola dalla pagina di un gruppo, quel gruppo è già selezionato.

Come icona del gruppo puoi usare anche una tua immagine: fai clic su **Carica immagine…** nella scelta dell’icona (PNG, JPG, WebP, SVG o ICO), poi trascina e usa lo zoom per ritagliare un quadrato. L’immagine viene ridotta a una piccola icona e salvata nel file di configurazione, quindi segue le configurazioni esportate. Nella barra laterale, fai clic sul gruppo selezionato per espanderlo o comprimerlo. Fai clic destro su un gruppo o un’app per un menu con nuovo gesto, rinomina, cambia icona, aggiungi app, sposta nel gruppo, attiva o disattiva, cambia **Usa anche i gesti globali**, o elimina. Premi F2 su un gruppo o un’app selezionati per rinominarli direttamente nella barra laterale. Puoi anche trascinare: rilascia un’app su un gruppo per spostarla dentro, fuori da ogni gruppo per toglierla, o tra due app per metterla lì; trascina i gruppi per riordinarli. Le app sono in ordine di nome finché non le trascini; poi resta il tuo ordine e le nuove vanno in fondo. L’ordine riguarda solo la barra laterale. Esc annulla il trascinamento. Fai clic destro su uno spazio vuoto dell’elenco per aggiungere un’app o creare un gruppo.

L’ordine di corrispondenza è app → gruppo → **Tutte le app**: prima i gesti propri dell’app, poi quelli del gruppo, infine quelli globali. Se un’app disattiva **Usa anche i gesti globali**, non vengono usati né i gesti del gruppo né quelli globali; se un gruppo disattiva **Usa anche i gesti globali**, le sue app usano solo i propri gesti e quelli del gruppo. Se un gruppo disattiva **Usa i gesti**, le app del gruppo senza impostazioni proprie non rispondono ai gesti, mentre quelle con impostazioni proprie seguono le loro. **A schermo intero** segue l’impostazione dell’app; quando l’app sceglie «Segui impostazione globale», si guarda poi il gruppo.

Eliminare un gruppo elimina anche i suoi gesti, ma le impostazioni proprie delle app restano. Se il gruppo contiene gesti, prima viene chiesta conferma, con l’elenco delle app interessate. L’eliminazione si può annullare.

Al primo salvataggio di una configurazione con gruppi, la precedente viene salvata come `config.v2.bak.json`. Le versioni 0.3.10 e precedenti non possono leggere una configurazione con gruppi: dopo aver usato i gruppi non tornare a una versione precedente. Se devi tornare indietro, elimina prima i gruppi oppure ripristina questo backup.

## Disattivare i gesti in un'app

Seleziona l'app nella barra laterale e disattiva **Usa i gesti**. Questo disattiva i gesti propri dell'app, i gesti globali e gli attivatori di bordo. I pulsanti destro, centrale e laterali passano normalmente. Le associazioni salvate restano; riattivando **Usa i gesti** si ripristinano. Il pulsante cestino **Rimuovi questa app**, in alto a destra nella pagina dell'app, elimina l'ambito specifico dell'app.

Per lasciare a un’app un solo pulsante non serve disattivare tutti i gesti. In **Pulsanti del mouse disattivati**, nella pagina dell’app o del gruppo, seleziona il pulsante destro, quello centrale o quelli laterali. Per esempio, se il tuo programma CAD ruota la vista con il pulsante centrale, disattivalo: i gesti con il pulsante destro continuano a funzionare. Un pulsante disattivato passa direttamente all’app: i gesti che iniziano con quel pulsante (globali, del gruppo e dell’app stessa) e «bordo dello schermo + quel pulsante» non vengono eseguiti. I gesti che iniziano con un altro pulsante, come destro + centrale, non cambiano. I pulsanti disattivati in un gruppo valgono per tutte le sue app e non si possono riattivare nella pagina di un’app; le app con **Usa anche i gesti globali** disattivato non sono interessate.

È utile per desktop remoto, macchine virtuali, modellazione 3D, strumenti di progettazione ed editor di giochi che usano il trascinamento col destro/centrale. L'elenco **Consigliato disattivarli** del selettore mostra le app note di queste categorie rilevate su questo computer e permette di disattivarle tutte insieme.

In Windows puoi anche digitare nella casella di ricerca del selettore il nome file di un programma, come `photoshop.exe`; separa più nomi con virgole o spazi per disattivarli tutti insieme. La corrispondenza usa il nome del file, ignora maiuscole e minuscole e vale ovunque il programma sia installato.

Puoi anche assegnare a un gesto l'azione **Disattiva i gesti in questa app**: disegnalo in un'app per disattivarvi i gesti. I gesti non possono riattivarli in quell'app; riapri le impostazioni e riattiva **Usa i gesti**.

## Schermo intero e prima esecuzione

La sospensione automatica a schermo intero è attiva per impostazione predefinita: il motore evita di avviare gesti e attivatori di bordo mentre l'app in primo piano viene rilevata a schermo intero. Copre giochi a schermo intero, video e presentazioni; è separata dallo stato di pausa manuale. Su Windows, il rilevamento controlla una finestra senza bordi che copre il suo monitor ed esclude le finestre desktop/shell. Su Mac confronta la finestra dell'app in primo piano con i limiti dello schermo. Un'app dall'aspetto a schermo intero può quindi comportarsi diversamente sulle due piattaforme.

Disattiva “Pausa i gesti a schermo intero” nelle preferenze per cambiare l’impostazione globale. In “A schermo intero”, ogni app offre “Segui impostazione globale”, “Mantieni attivi” e “Pausa i gesti”; la scelta esplicita per l’app ha priorità. Per usare i gesti globali in Chrome a schermo intero, aggiungi Chrome, mantieni l’eredità dei gesti globali e scegli “Mantieni attivi”. Non servono gesti specifici. La pausa manuale e le esclusioni restano valide.

Per un gioco in finestra o per il desktop remoto, aggiungi un'esclusione esplicita. Per mettere in pausa ovunque, usa il [comando dall'area di notifica/barra dei menu o il tasto di pausa](getting-started.md#pausa).

La guida iniziale mostra le app rilevate che di norma richiedono un proprio trascinamento del mouse. Le voci spuntate vengono disattivate al termine. Controllale prima di continuare. La configurazione integrata di Mac include anche ambiti disattivati per le app la cui esclusione è consigliata e che sono installate su questo computer (quelle non installate sono omesse); questi non hanno associazioni specifiche. Puoi modificare le esclusioni in seguito dalla barra laterale.

Successivo: [libreria dei gesti](gesture-library.md), [azioni](actions.md), [backup della configurazione](config.md), [risoluzione dei problemi](troubleshooting.md).
