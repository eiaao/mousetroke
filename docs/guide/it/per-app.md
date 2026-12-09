---
title: "Regole per app"
description: "Aggiungi app, personalizza gesti, escludi app e configura la pausa a schermo intero con eccezioni per app."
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

## Desktop (Windows)

**Desktop** nella barra laterale contiene i gesti disegnati su una parte vuota del desktop. Funziona come l'ambito di un'app: puoi dargli gesti propri, scegliere **Usa anche i gesti globali** o disattivare **Usa i gesti**. Per impostazione predefinita usa i gesti globali e i bordi dello schermo, più due gesti del desktop: il disegno di **Nuova scheda** crea una nuova cartella, e tenere premuto il tasto destro mentre si fa clic con il tasto sinistro rinomina l'icona selezionata. Questi due gesti attivano il desktop prima di inviare i tasti.

Sul desktop, chiudere, ridurre a icona, ingrandire o fissare una finestra, uscire da un'app e forzarne l'uscita vengono ignorati, così non possono aprire la finestra di spegnimento né terminare Esplora file.

Le impostazioni provenienti da una versione precedente non hanno **Desktop**, e nemmeno quelle in cui lo hai rimosso: scegli **Desktop** in cima all'elenco **Aggiungi app…**, oppure usa **Scegli una finestra** e clicca sul desktop. Aggiungendolo arrivano i due gesti integrati. Con **Usa anche i gesti globali** disattivato, i bordi dello schermo globali ereditati smettono di rispondere sul desktop; i bordi dello schermo impostati in **Desktop** stesso continuano a funzionare. Il Mac non distingue ancora il desktop; i gesti disegnati lì valgono per l'app in primo piano.

## Disattivare i gesti in un'app

Seleziona l'app nella barra laterale e disattiva **Usa i gesti**. Questo disattiva i gesti propri dell'app, i gesti globali e gli attivatori di bordo. I pulsanti destro, centrale e laterali passano normalmente. Le associazioni salvate restano; riattivando **Usa i gesti** si ripristinano. Il pulsante cestino **Rimuovi questa app**, in alto a destra nella pagina dell'app, elimina l'ambito specifico dell'app.

È utile per desktop remoto, macchine virtuali, modellazione 3D, strumenti di progettazione ed editor di giochi che usano il trascinamento col destro/centrale. L'elenco **Consigliato disattivarli** del selettore include applicazioni note di queste categorie. Le app installate rilevate si possono aggiungere tutte insieme.

## Schermo intero e prima esecuzione

La sospensione automatica a schermo intero è attiva per impostazione predefinita: il motore evita di avviare gesti e attivatori di bordo mentre l'app in primo piano viene rilevata a schermo intero. Copre giochi a schermo intero, video e presentazioni; è separata dallo stato di pausa manuale. Su Windows, il rilevamento controlla una finestra senza bordi che copre il suo monitor ed esclude le finestre desktop/shell. Su Mac confronta la finestra dell'app in primo piano con i limiti dello schermo. Un'app dall'aspetto a schermo intero può quindi comportarsi diversamente sulle due piattaforme.

Disattiva “Pausa i gesti a schermo intero” nelle preferenze per cambiare l’impostazione globale. In “A schermo intero”, ogni app offre “Segui impostazione globale”, “Mantieni attivi” e “Pausa i gesti”; la scelta esplicita per l’app ha priorità. Per usare i gesti globali in Chrome a schermo intero, aggiungi Chrome, mantieni l’eredità dei gesti globali e scegli “Mantieni attivi”. Non servono gesti specifici. La pausa manuale e le esclusioni restano valide.

Per un gioco in finestra o per il desktop remoto, aggiungi un'esclusione esplicita. Per mettere in pausa ovunque, usa il [comando dall'area di notifica/barra dei menu o il tasto di pausa](getting-started.md#pausa).

La guida iniziale mostra le app rilevate che di norma richiedono un proprio trascinamento del mouse. Le voci spuntate vengono disattivate al termine. Controllale prima di continuare. La configurazione integrata di Mac include anche ambiti disattivati per le app la cui esclusione è consigliata; questi non hanno associazioni specifiche. Puoi modificare le esclusioni in seguito dalla barra laterale.

Successivo: [libreria dei gesti](gesture-library.md), [azioni](actions.md), [backup della configurazione](config.md), [risoluzione dei problemi](troubleshooting.md).
