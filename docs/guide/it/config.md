---
title: "Configurazione, backup e aggiornamenti"
description: "Trova configurazione e log di Mousetroke, esporta e ripristina le impostazioni, ricarica le modifiche, aggiorna l'app o disinstallala."
order: 11
---

# Configurazione, backup e aggiornamenti

## Posizioni dei file

| File | Windows | Mac |
|---|---|---|
| Configurazione | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| Log di runtime | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

I log ruotano su `mousetroke.log.old` dopo aver superato 1 MB. **Informazioni → Posizioni dei file** mostra i percorsi effettivi. **Apri cartella** apre la cartella di configurazione; **Apri registro** apre il log di runtime, ed **Esporta diagnostica** salva versione, sistema, riepilogo delle impostazioni e log recente in un unico file accanto al log e lo copia negli appunti, da allegare quando segnali un problema. Sotto **Importa ed esporta**, **Mostra in Esplora file** su Windows o **Mostra nel Finder** su Mac rivela la configurazione.

## Edizione portatile (Windows)

Se vuoi tenere insieme programma e dati (su una chiavetta USB o in una cartella sincronizzata, oppure senza scrivere in `%APPDATA%`), scarica [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip) ed estrailo in una cartella scrivibile. Oltre a `mousetroke.exe`, l'archivio contiene un modello, `mousetroke.ini.sample`. Al primo avvio il programma lo copia in `mousetroke.ini`:

```ini
[mousetroke]
edition=portable
data=data
```

Quando `mousetroke.ini` si trova accanto a `mousetroke.exe` e contiene `edition=portable`, configurazione, statistiche, log di runtime, stato degli aggiornamenti e cache della finestra delle impostazioni vengono salvati nella cartella `data` accanto all'exe. `data=` può essere cambiato in un percorso relativo alla cartella dell'exe o in un percorso assoluto (per esempio `D:\Sync\mousetroke`). **Informazioni** mostra **Portatile** dopo il numero di versione, e **Posizioni dei file** mostra i percorsi effettivi.

- L'aggiornamento automatico sostituisce solo `mousetroke.exe`; `mousetroke.ini` e i tuoi dati non vengono toccati. Estraendo un archivio più recente sulla cartella viene sostituito solo il modello, non il tuo `mousetroke.ini` modificato. Fai le modifiche in `mousetroke.ini`, non nel modello.
- La cartella deve essere scrivibile. In una posizione protetta come `C:\Program Files` i dati non possono essere salvati e l'aggiornamento automatico fallisce.
- Attivare **Attiva i gesti all'avvio di Windows** scrive comunque una voce di avvio nel registro, e la prima notifica di sistema registra il nome dell'app necessario alle notifiche. Entrambe le operazioni riguardano l'utente corrente e non richiedono privilegi di amministratore.
- Per passare dall'edizione normale a quella portatile, prima scegli **Esci** dall'area di notifica per chiudere Mousetroke e chiudi le impostazioni, poi copia i file di `%APPDATA%\mousetroke` nella cartella `data`; oppure avvia l'edizione portatile e usa **Importa ed esporta**. Elimina sia `mousetroke.ini` sia `mousetroke.ini.sample` per tornare all'edizione normale (se elimini solo `mousetroke.ini`, viene ricreato dal modello al prossimo avvio). Dopo aver modificato o eliminato `mousetroke.ini`, esci da Mousetroke, chiudi le impostazioni e riavvialo perché la modifica abbia effetto.
- Se la cartella è sincronizzata tra più computer (per esempio con Syncthing), aggiungi anche `local=%LOCALAPPDATA%\mousetroke` a `mousetroke.ini`. Statistiche, registro, stato degli aggiornamenti e cache della finestra delle impostazioni restano così su ciascun computer; vengono condivisi solo `mousetroke.exe`, `mousetroke.ini` e `config.json`. Su un nuovo computer basta avviare `mousetroke.exe` dalla cartella sincronizzata. Le `%VARIABILI%` vengono espanse; se una variabile non esiste, `local=` viene ignorato. Modifica comunque le impostazioni su un solo computer alla volta.
- Non far usare a Mousetroke su due computer gli stessi dati contemporaneamente (per esempio la stessa cartella `data` su un'unità sincronizzata): le impostazioni salvate dopo sovrascrivono le precedenti.

## Configurazione della pausa a schermo intero

`settings.pause_on_fullscreen` è booleano, con valore predefinito `true`. `fullscreen_policy` nell’ambito dell’app accetta `"inherit"` (predefinito, impostazione globale), `"allow"` (mantieni attivi) o `"pause"` (pausa a schermo intero). Entrambe le impostazioni riguardano gesti del mouse e attivatori sui bordi. I campi assenti mantengono il comportamento precedente.

`disabled_buttons`, nell’ambito di un’app o di un gruppo, elenca i pulsanti del mouse che passano direttamente all’app: `"right"`, `"middle"`, `"x1"` e `"x2"`. Per impostazione predefinita è vuoto. La versione 0.4.14 e le precedenti lo ignorano e lo eliminano quando salvano la configurazione.

`settings.scribble_bomb` è booleano, con valore predefinito `true`: quando un gesto supera i 50 segmenti e viene annullato, una bomba viene lanciata sul cursore (al massimo una volta ogni 30 secondi e mai con un’app a schermo intero in primo piano).

`settings.stall_cancel_ms` è un tempo in millisecondi, con valore predefinito `10000`: quando compare la scia, restare fermi per questo tempo annulla il gesto. Nelle preferenze l’opzione è **Pausa a metà gesto prima di annullarlo**. Con `0` si disattiva; è possibile solo nel file di configurazione.

`settings.mac_reverse_wheel` è booleano, con valore predefinito `false`, e ha effetto solo su macOS: inverte lo scorrimento verticale delle normali rotelle del mouse e anche i gesti con la rotella; trackpad e Magic Mouse restano invariati. Nelle preferenze l’opzione è **Inverti la direzione della rotella del mouse**.

`settings.trail.glow` è booleano, con valore predefinito `true`, e non ha effetto su Mac: con `false` l’alone attorno alla scia sparisce e viene disegnata solo una linea uniforme dello spessore configurato. Nelle preferenze l’opzione è **Aspetto → Scia → Alone**.

`settings.trail.gray_unmatched` è booleano, con valore predefinito `false`: con `true` la scia è grigia finché non corrisponde a un gesto, poi riprende il colore configurato. Nelle preferenze l’opzione è **Aspetto → Scia → Grigia se non riconosciuta**.

`settings.trail.gradient` fa cambiare colore alla scia lungo il percorso: `"rainbow"` (arcobaleno) o `"duo"` (due colori); se manca o ha un altro valore, la scia è a tinta unita. Con due colori va da `color_normal` a `settings.trail.color_end` (`#RRGGBB`, predefinito `#FF4D8D`) e ritorna, in ciclo; l’opacità è quella di `color_normal`. Nelle preferenze si trova in **Aspetto → Scia → Colore**. Le versioni 0.4.14 e precedenti ignorano entrambi i campi e li eliminano quando salvano la configurazione.

`settings.label.background` è il colore di sfondo delle frecce, del nome del gesto e degli altri messaggi, nel formato `#RRGGBBAA` (predefinito `#14181CC8`). Le ultime due cifre sono l’opacità: `00` significa nessuno sfondo e sotto il 50% il testo riceve un contorno. Nelle preferenze si trova in **Aspetto → Nome del gesto → Sfondo**. Le versioni 0.4.18 e precedenti ignorano questo campo e lo eliminano quando salvano la configurazione.

`settings.label.outline` è un valore booleano, predefinito `true`: con `false` il testo non riceve mai un contorno, per quanto tenue sia lo sfondo. Nelle preferenze si trova in **Aspetto → Nome del gesto → Sfondo → Contorno del testo**. Le versioni 0.4.18 e precedenti ignorano questo campo e lo eliminano quando salvano la configurazione.

## Esportare, importare e ripristinare

Sotto **Importa ed esporta → File di configurazione di Mousetroke**, clicca **Esporta…** e salva un backup JSON.

**Importa…** serve per le configurazioni condivise da altre persone. Apre un’anteprima che elenca i gesti del file per app; quelli che selezioni vengono uniti alla tua configurazione attuale e, per impostazione predefinita, nulla di ciò che hai già viene sostituito. I gesti che eseguono comandi o script, o aprono programmi, vengono importati disattivati, con «(da verificare)» dopo il nome, così puoi controllarli prima di attivarli. I gesti con lo stesso disegno di uno già attivo nello stesso punto non vengono importati per impostazione predefinita; se ne selezioni uno, sostituisce il gesto esistente. Le preferenze non vengono importate a meno che tu non selezioni quell’opzione, e anche in quel caso questo computer mantiene il proprio account di sincronizzazione e la lingua.

**Ripristina da backup…** sostituisce l’intera configurazione attuale, preferenze comprese, con un backup che hai esportato. L’account di sincronizzazione di questo computer viene mantenuto. Puoi annullare un’importazione o un ripristino con Ctrl+Z su Windows o ⌘+Z su Mac mentre le impostazioni sono aperte.

Prima di modificare il JSON a mano, esporta un backup. Per un ripristino diretto, chiudi il motore e le impostazioni, sostituisci `config.json` con il backup, poi riapri Mousetroke. Tenere le impostazioni chiuse evita che il salvataggio automatico sovrascriva il file ripristinato.

## Importare da StrokesPlus.net

Disponibile solo su Windows.

In **Importa ed esporta → Importa da StrokesPlus.net** fai clic su **Scegli file e anteprima…** e scegli il file delle impostazioni di StrokesPlus.net, `StrokesPlus.net.json`, per aprire la pagina di importazione. Le azioni sono raggruppate per app; ogni riga mostra il disegno, l’azione convertita e quante volte è stata usata in StrokesPlus.net. Fai clic su una riga per vedere i passaggi o lo script originali. Le azioni sono divise in tre schede:

- **Pronto**: si converte completamente. Le azioni attive e già usate in StrokesPlus.net sono selezionate per impostazione predefinita.
- **Da verificare**: si converte, ma potrebbe non comportarsi esattamente allo stesso modo, per esempio un clic ora avviene nella posizione attuale del puntatore. Qui compaiono anche le azioni il cui disegno coincide con quello di un gesto esistente o di un altro gesto importato. Questi elementi vengono importati disattivati, con «(da verificare)» dopo il nome; controllali, poi attivali.
- **Esclusi**: non viene importato, raggruppato per motivo. Comprende gli script JavaScript modificati o scritti da te (si convertono solo gli script non modificati forniti con StrokesPlus.net), le azioni che mescolano operazioni su finestre o app con altri passaggi, le scorciatoie autonome, le espansioni di testo, le macro, le azioni di evento, gli attivatori per area dello schermo e le regole per app che riconoscono classe o titolo della finestra.

**Pronto** e **Da verificare** hanno ciascuna **Seleziona tutto** e **Deseleziona tutto**, che agiscono solo su quella scheda; **Ripristina suggerimenti** riporta la selezione iniziale. **Nascondi mai usati** è attivo per impostazione predefinita; disattivalo per vedere e selezionare le azioni mai usate.

Con **Aggiungi alla libreria dei gesti** selezionato, le forme dei gesti vengono aggiunte alla libreria dei gesti, così le altre app possono riutilizzarle; aprilo per scegliere quali disegni aggiungere. Le regole per app diventano app; una regola che elenca più nomi di programma con `|` diventa un gruppo; la regola per il desktop fornita con StrokesPlus.net diventa **Desktop**; le applicazioni ignorate diventano app con i gesti disattivati.

**Unisci alle impostazioni attuali** aggiunge a quanto hai già. **Sostituisci i gesti attuali** svuota prima i tuoi gesti, la libreria dei gesti, i gruppi e le regole per app, e mantiene le preferenze. Puoi annullare l’importazione con Ctrl+Z finché le impostazioni sono aperte.

## Sincronizzare con WebDAV

Le impostazioni possono tenere una copia della configurazione su un server WebDAV come Jianguoyun (坚果云). In **Importa ed esporta → Sincronizzazione della configurazione (WebDAV)** attivala e inserisci l'indirizzo del server (`https://dav.jianguoyun.com/dav/` per impostazione predefinita), l'account, una password per le app e il percorso del file remoto (`我的坚果云/mousetroke-config.json` per impostazione predefinita; su Jianguoyun il file deve stare in una cartella di sincronizzazione, scritto come «cartella/file»). Prova la connessione, poi nella stessa sezione carica la configurazione attuale oppure scaricala e sostituiscila. Le password per le app di Jianguoyun si creano in Informazioni sull'account → Sicurezza; usa quella password, non quella di accesso. La sincronizzazione è manuale e non gira mai in background; il caricamento sovrascrive il file remoto e il download sostituisce la configurazione di questo computer (Ctrl+Z o ⌘+Z lo annulla mentre le impostazioni sono aperte). Le credenziali sono salvate in chiaro in `config.json` e non compaiono nel rapporto di diagnostica.  La copia caricata non include account, password per le app e impostazioni di sincronizzazione: ogni computer inserisce i propri, mentre tutto il resto, preferenze comprese, viaggia con il file.

L'indirizzo del server può iniziare anche con `http://`. Gli indirizzi della rete locale funzionano subito; per un indirizzo su Internet, la prima volta Mousetroke spiega i rischi e si connette solo dopo la tua conferma. http non è cifrato: account, password per le app e configurazione viaggiano in chiaro; quando puoi, usa https.

## Ricaricare e reimpostare

Il motore osserva il timestamp del file di configurazione. Windows controlla circa una volta al secondo; Mac controlla nel ramo di manutenzione pianificato ogni due secondi. Una modifica ricevuta durante un gesto viene applicata al termine della cattura. Un JSON non valido lascia in uso la configurazione attiva precedente e registra un errore nel log.

Finché il file di configurazione è leggibile, l'interfaccia delle impostazioni non ha un pulsante di ripristino dei valori predefiniti. Per ripartire dai valori integrati, chiudi Mousetroke e le impostazioni, fai un backup e rimuovi o rinomina `config.json`, poi riapri. Un file mancante viene inizializzato con i valori predefiniti specifici della piattaforma. Un file danneggiato non viene sovrascritto. Clicca **Usa i valori predefiniti e conserva il file originale** in alto nella finestra delle impostazioni per tornare ai valori predefiniti; il file danneggiato viene rinominato e conservato nella stessa cartella.

## Aggiornamenti

**Preferenze → Cerca aggiornamenti automaticamente** è attivo per impostazione predefinita e controlla su GitHub una volta al giorno. Disattivalo lì per fermare i controlli automatici. Usa **Informazioni → Cerca aggiornamenti** per un controllo manuale e **Novità** per le note di versione. Anche una voce di menu sulla nuova versione apre Informazioni. Se GitHub non è raggiungibile, il controllo passa automaticamente al mirror `dl.mousetroke.com`. Su Windows e Mac passa al mirror anche il download nell'app, con la stessa verifica SHA-256.

Su Windows, **Aggiorna ora** scarica l'eseguibile, verifica il suo SHA-256, sostituisce la copia in esecuzione e riavvia. **Apri la pagina di download** è disponibile per l'installazione manuale.

Su Mac, **Aggiorna ora** scarica il DMG, verifica SHA-256, identità del bundle, versione e requisito di firma, sostituisce l'app e riavvia. Il vecchio bundle va nel Cestino dopo l'arresto; una sostituzione o un passaggio di riavvio non riuscito lo ripristina. **Scarica manualmente** è disponibile se la cartella di installazione non è scrivibile o l'aggiornamento fallisce. Gli aggiornamenti dall'app evitano un altro avviso di quarantena del browser e preservano l'identità di installazione usata per le autorizzazioni. Un nuovo download dal browser può richiedere di nuovo **Apri comunque**.

Su Linux non viene scaricato né installato nulla automaticamente. Quando esce una nuova versione, compaiono una notifica e una voce nel menu dell'area di notifica. **Scarica il pacchetto** scarica il deb nel browser; fai doppio clic per installarlo, poi riapri Mousetroke dal menu delle applicazioni. Qui lo SHA-256 non viene verificato automaticamente; se serve, confrontalo con `SHA256SUMS.txt` nella pagina della versione.

## Disinstallazione

Windows: disattiva **Attiva i gesti all'avvio di Windows** nelle Preferenze, **Esci** dall'area di notifica, chiudi le impostazioni, poi elimina l'eseguibile e `%APPDATA%\mousetroke` se non ti servono più impostazioni o log. Per l'edizione portatile, dopo aver disattivato l'avvio con Windows, basta eliminare l'intera cartella; se `data=` punta a un'altra posizione, elimina separatamente anche quella cartella.

Mac: **Esci** dalla barra dei menu, chiudi le impostazioni ed elimina `Mousetroke.app`. Per rimuovere anche i dati, elimina `~/Library/Application Support/mousetroke` e `~/Library/Logs/mousetroke`. Rimuovi Mousetroke dagli elementi login nelle Impostazioni di Sistema. Conserva un backup esportato se potresti reinstallare.

Vedi la [risoluzione dei problemi](troubleshooting.md) per errori di configurazione e log mancanti.
