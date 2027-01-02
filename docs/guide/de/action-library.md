---
title: "Aktionsbibliothek"
description: "Wählen Sie fertige Aktionen, legen Sie ihre Parameter fest und prüfen Sie den vollständigen Katalog für Windows und Mac."
order: 5.5
---

# Aktionsbibliothek

**Linux** — Die App-Lautstärke wird über pactl pro Wiedergabestream der Prozess-ID des Zielfensters oder der gewählten App auf 0–100 % eingestellt. Unklare Zuordnungen werden übersprungen. Separate Audioprozesse werden eventuell nicht erkannt.

Voreinstellungen beschreiben, was Sie tun möchten, etwa einen Tab schließen oder ein Fenster zentrieren. Mousetroke speichert die ID und die Parameter der Voreinstellung und wählt beim Ausführen die passende Umsetzung für Windows oder Mac. Browser- und Editor-Kürzel funktionieren weiterhin nur, wenn die empfangende App sie unterstützt.

## Eine Aktion auswählen

1. Erstellen oder wählen Sie eine Geste und klicken Sie auf **Aktion auswählen** oder bei einer vorhandenen Aktion auf **Ersetzen**.
2. Suchen Sie nach Name, Beschreibung, Alias oder Tastenkürzel, etwa `ctrl+w` unter Windows oder `cmd+w` / `⌘w` auf dem Mac. Die Suche umfasst alle Kategorien. Ohne Suchbegriff können Sie **Häufig**, **Browser**, **Bearbeiten**, **Text**, **Fenster**, **Desktop & System**, **Screenshots**, **Medien**, **Öffnen**, **Spaß**, **Mousetroke** oder **Erweitert** durchsehen.
3. Wählen Sie ein Ergebnis. Aktionen mit Parametern öffnen ein Formular: Geben Sie Text ein, wählen Sie ein Datumsformat oder einen Suchdienst, oder geben Sie eine URL an bzw. wählen Sie eine Datei, einen Ordner oder eine App. Bestätigen Sie mit **Diese Aktion verwenden**. Nicht verfügbare Aktionen sind deaktiviert; ein Hinweis erklärt die Plattformbeschränkung. Die Kategorie **Screenshots** zeigt nur verfügbare Aktionen.
4. Testen Sie die Geste außerhalb der Einstellungen. Ein leerer Gestenname übernimmt den Namen der gewählten Aktion. Menüeinträge verwenden denselben Auswahldialog.

Beim Öffnen erhält das Suchfeld den Fokus. Mit den Pfeiltasten nach oben und unten wechseln Sie zwischen verfügbaren Ergebnissen, mit Enter wählen Sie eines aus. Esc schließt zuerst das Parameterformular, dann den Auswahldialog. In mehrzeiligen Textfeldern bestätigt Ctrl+Enter oder Command+Enter das Formular.

**In erweiterte Aktion umwandeln** ersetzt eine Voreinstellung durch bearbeitbare Tasten, eine Fensteroperation, eine URL, eine App, einen Befehl oder eine Systemtaste für die aktuelle Plattform. Die Bestätigung erklärt, dass die Umwandlung nur in eine Richtung möglich ist: Das Ergebnis folgt nicht mehr den Plattform- oder Sprachvorgaben der Voreinstellung. Native Aktionen für Fensterlayouts, Energie, unveränderten Text, Datum und Uhrzeit, Kopieren als reinen Text, Pause und Einstellungen bleiben Voreinstellungen; ihre Karten erklären, warum die Umwandlung nicht verfügbar ist. **Tastenkürzel senden…** oben in der Auswahl nimmt eine Tastenkombination direkt auf; die Kategorie **Erweitert** am Listenende bietet Befehle, Lua und Menüs. Die [Referenz für erweiterte Aktionen](actions.md) beschreibt auch die bisherigen Editoren.

## Text, Fenster und Energie

- **Text einfügen** gibt den Text unverändert aus, einschließlich Leerzeichen, Zeilenumbrüchen, chinesischer Schrift, Emoji und Zeichen wie `^+#{ENTER}`. Standardmäßig verwendet **Einfügen und Zwischenablage wiederherstellen** vorübergehend die Zwischenablage und stellt den vorherigen **Text** nach einer kurzen Wartezeit wieder her. Enthält die Zwischenablage Bilder, HTML, Dateilisten oder andere Nicht-Text-Daten oder lässt sie sich nicht prüfen, wird der Text direkt eingegeben, ohne die Zwischenablage zu verändern. `paste_delay_ms` ist nur bei `paste` sichtbar: Die Oberfläche erlaubt 50–5000 ms, der Standard ist 150 ms. **Zeichen eingeben** verwendet Unicode-Eingabe ohne Zwischenablage. Beide Methoden senden an die App, die gerade Tastatureingaben erhält.
- **Datum und Uhrzeit einfügen** verwendet die lokale Systemzeit und die gewählte Ausgabemethode. Zur Auswahl stehen ISO-Datum, chinesisches Datum, US-Datum, Uhrzeit und Datum mit Uhrzeit. Ein eigenes Muster akzeptiert `YYYY`, `MM`, `DD`, `HH`, `mm` und `ss`; Groß- und Kleinschreibung sind wichtig. Andere Zeichen werden unverändert ausgegeben. Einfache Anführungszeichen schützen wörtlichen Text, `''` fügt ein Anführungszeichen ein. Beispielsweise ergibt `YYYY-MM-DD HH:mm:ss` einen Zeitstempel. Nicht geschlossene Anführungszeichen werden abgelehnt.
- **Auswahl als reinen Text kopieren** sendet Ctrl+C / Command+C, wartet bis zu 500 ms auf eine Versionsänderung der Zwischenablage und ersetzt den kopierten Inhalt dann durch seinen reinen Text. Wird das Kopieren nicht abgeschlossen oder enthält das Ergebnis keinen Text, erscheint eine Fehlermeldung und der Inhalt bleibt erhalten. Markieren Sie vorher Text und lassen Sie die betreffende App im Vordergrund.
- Layout-Aktionen verwenden dasselbe Gestenziel wie andere Fensteraktionen: das Fenster, das beim Start der Geste unter dem Cursor liegt. Windows verwendet die native Fensterpositionierung, Mac die Bedienungshilfen und den nutzbaren Bildschirmbereich. Mindestgrößen und App-Beschränkungen können eine genaue Halbierung verhindern. Verlassen Sie auf dem Mac zuerst den nativen Vollbildmodus. **Auf nächsten Bildschirm verschieben** durchläuft die Bildschirme in einer festen Reihenfolge und erhält relative Position und Maximierung; bei nur einem Bildschirm passiert nichts.
- Nach **Bildschirm ausschalten** lassen sich die Bildschirme durch Eingaben wieder aufwecken. **Ruhezustand** fordert den normalen Systemschlaf an; Konto- oder Systemrichtlinien können dies verhindern. Scheitert eine native Aktion, wird eine Protokollzeile geschrieben und kurz eine Bildschirmmeldung angezeigt. **Gesten pausieren / fortsetzen** verwendet denselben Pausenzustand wie das Infobereich-Menü und das Tastenkürzel; darüber können Sie pausierte Gesten wieder fortsetzen. **Einstellungen öffnen** öffnet das gewohnte Einstellungsfenster.

## Screenshot, Text erkennen und auf dem Bildschirm anheften

Alle vier Aktionen sind unter Windows und ab macOS 14 verfügbar. „Screenshot mit Anmerkungen“ friert den ganzen Bildschirm ein; nach dem Aufziehen eines Bereichs oder dem Anklicken eines Fensters können Sie beschriften, Farben aufnehmen und das Ergebnis als PNG kopieren oder speichern. „Screenshot mit Texterkennung“ liest den Text in einem Bereich, „Screenshot an KI-Modell“ sendet den Screenshot an das eingerichtete Modell, das ihn erklärt, zusammenfasst, übersetzt oder eine Tabelle ausliest. Alle können den Bereich verwenden, den Sie mit einer Geste zeichnen: Zeichnen Sie einen Kreis oder ein Rechteck, und beim Loslassen wird dessen Umrahmung zur Auswahl. Ist der Bereich zu klein, wählen Sie ihn stattdessen selbst aus. Bei der Texterkennung gibt es außerdem „Erst anpassen“, und bei allen vier Aktionen können Sie einstellen, dass Sie den Bereich immer selbst auswählen. „Screenshot auf dem Bildschirm anheften“ heftet standardmäßig den von der Geste gezeichneten Bereich direkt an derselben Stelle an, ohne die Screenshot-Ansicht zu öffnen. Ist der Bereich zu klein oder zeichnet der Auslöser keine Spur, wählen Sie ihn selbst aus; beim Loslassen der Maus wird er angeheftet.

**Linux** · [Screenshot mit Anmerkungen](actions.md) · `kde-spectacle` + `kdialog` — Bilder werden als PNG kopiert. WASD verschiebt den Farbabtastpunkt. Strg+T erkennt und kopiert lokal den Text des Bildes mit Anmerkungen; verdeckter Text wird nicht erkannt.

**Windows · macOS 14+ · Linux** · Bedienung im Screenshot-Fenster:

| Ziel | Bedienung |
|---|---|
| Auswahl | Ziehen, um einen Bereich aufzuziehen, oder klicken, um das Fenster unter der Maus zu wählen; an Kanten oder Ecken ziehen zum Anpassen, mit den Pfeiltasten feinjustieren (mit Ctrl nach außen erweitern, mit Shift nach innen verkleinern); Ctrl+A wählt den aktuellen Monitor, R stellt die letzte Auswahl wieder her; WASD bewegt den Mauszeiger um 1 Pixel. Nach dem Beschriften lässt sich die Auswahl nicht mehr ziehen oder feinjustieren, passen Sie sie also vorher an; Ctrl+A oder R ersetzt die Auswahl weiterhin und verwirft die Beschriftungen |
| Beschriften | In der Werkzeugleiste Rechteck, Ellipse, Pfeil, Stift, Textmarker, Text, Mosaik oder Weichzeichnen wählen; mit gedrückter Shift-Taste entstehen Quadrate, Kreise und Pfeile in 45°-Schritten; mit dem Mausrad die Stärke ändern, im Bedienfeld die Farbe wählen |
| Beschriftungen ändern | Ohne gewähltes Werkzeug lassen sich Rechtecke, Ellipsen und Pfeile durch Anklicken auswählen, dann verschieben, über die Griffe in der Größe ändern, in Farbe und Stärke anpassen oder mit Delete löschen; mit dem Textwerkzeug lässt sich vorhandener Text durch Anklicken weiterbearbeiten und bei gedrückter Maustaste verschieben |
| Rückgängig, wiederholen | Ctrl+Z, Ctrl+Y |
| Kopieren | Enter, Ctrl+C oder Doppelklick auf die Auswahl; die Zwischenablage erhält Bitmap und PNG zugleich. Wurde der Bildschirm von der Aktion „Screenshot mit Texterkennung“ geöffnet, erkennen diese Bedienungen stattdessen Text |
| Speichern | Ctrl+S speichert unter; Ctrl+Shift+S speichert schnell in dem in der Aktion eingestellten Ordner, bei leerem Feld in „Bilder\Mousetroke“ |
| Text erkennen | Ctrl+T oder „Text erkennen“ in der Werkzeugleiste |
| Auf dem Bildschirm anheften | (Windows · macOS 14+) F3 oder die Stecknadel in der Werkzeugleiste |
| Farbe aufnehmen | Beim Auswählen erscheint automatisch eine Lupe, beim Beschriften blendet Alt sie ein oder aus; C kopiert die Farbe unter der Maus, Shift wechselt zwischen Hexadezimal und RGB |
| Beenden | Esc; Rechtsklick geht Schritt für Schritt zurück: Gezeichnetes verwerfen, Auswahl aufheben, Werkzeug ablegen, Bereichsauswahl abbrechen, zuletzt beenden |

**Windows** · Die Engines für „Text erkennen“:

- **Automatisch**: Verwendet WeChat, wenn die Texterkennung des lokalen WeChat verfügbar ist, und wechselt zur in Windows integrierten Erkennung, wenn die Erkennung über WeChat fehlschlägt.
- **In Windows integriert**: Nutzt die Texterkennung des Systems; die passende Sprache muss installiert sein. Fehlt sie, fügen Sie in den Windows-Einstellungen unter „Zeit & Sprache > Sprache & Region“ eine Sprache hinzu.
- **WeChat**: Ruft die Texterkennung des auf diesem Computer installierten WeChat 4.x auf. Dazu müssen Sie zuerst in WeChat bei einem Bild einmal „Text extrahieren“ verwenden, damit die Komponente heruntergeladen wird. Mousetroke liefert keine Dateien von WeChat mit; nach einem WeChat-Update kann es zeitweise nicht funktionieren, dann wechselt „Automatisch“ zur in Windows integrierten Erkennung.
- **KI-Modell**: Sendet den Screenshot an den eingerichteten Dienst. Hochgeladen wird nur, wenn Sie diese Engine wählen; „Automatisch“ verwendet sie nie. Das Bild wird vorher komprimiert; haben Sie den Bereich selbst ausgewählt, wird das beschriftete Bild gesendet.

Das Ergebnis erscheint standardmäßig in einem kleinen Fenster neben der Auswahl. Dort können Sie Text markieren, kopieren, übersetzen oder danach suchen. Steht „Nach dem Erkennen“ auf „Direkt kopieren“, wird es ohne Fenster in die Zwischenablage kopiert; vor dieser Version angelegte Texterkennungs-Aktionen kopieren weiterhin direkt. Ist als Engine „KI-Modell“ gewählt und kann das Modell übersetzen, wird es zuerst verwendet und die Übersetzung bleibt im Fenster; sonst öffnet sich der gewählte Übersetzungsdienst im Browser. Bei Anmerkungen erkennen WeChat und Windows den Text des Bildes mit Anmerkungen. Verdeckter Text wird nicht erkannt. Wird kein Text erkannt oder ist die Engine nicht verfügbar, bleibt die Zwischenablage unverändert und es erscheint nur eine Meldung. Weder das Bild noch der erkannte Text werden ins Protokoll geschrieben.

Auf dem Mac verwenden „Automatisch“ und WeChat die lokale Erkennung. KI-Erkennung und KI-Anfragen nutzen denselben Anbieter und speichern den API-Schlüssel im macOS-Schlüsselbund. Bei Auswahl von KI erhält der Dienst den Bildausschnitt. Suche und Webübersetzung senden Text an die ausgewählte Website. Die Erkennung benötigt die Berechtigung zur Bildschirmaufnahme, denn für die Texterkennung wird zuerst ein Bild des Bildschirms gemacht. macOS fragt bei der ersten Verwendung danach. Kreisen Sie den Text nach dem Erlauben einfach erneut ein, ein Neustart ist nicht nötig. Ohne Berechtigung wird nichts aufgenommen oder gelesen. Wenn Sie den Bereich selbst auswählen, starten Sie mit Eingabetaste, Doppelklick oder der Schaltfläche zur Texterkennung; mit den Pfeiltasten passen Sie an (⌥ vergrößert, ⇧ verkleinert), ⌘A wählt den ganzen Bildschirm, Esc beendet. Auf dem Mac kopieren Sie ein angeheftetes Bild mit ⌘C. Die Deckkraft ändern Sie mit ⌘ und dem Mausrad oder dem Regler im Kontextmenü. Wenn F3 Mission Control öffnet, drücken Sie Fn+F3.

Ein angeheftetes Bild bleibt an der Stelle des Screenshots und bleibt auch nach dem Schließen des Screenshot-Fensters bestehen; es lassen sich mehrere gleichzeitig anheften. Ziehen verschiebt, Ziehen an Rand oder Ecke oder das Mausrad zoomt, Ctrl+Mausrad ändert die Deckkraft, Doppelklick oder Esc schließt, Ctrl+C kopiert; das Kontextmenü bietet außerdem Speichern unter, Text erkennen und Originalgröße. Um nur einen Teil des Bildes zu zeigen, ziehen Sie bei gedrückter Shift-Taste an Rand oder Ecke, oder wählen Sie im Kontextmenü „Sichtbaren Bereich anpassen“ und ziehen Sie dann; Enter, Esc oder ein Klick außerhalb des Bildes beendet dies. Das Original bleibt erhalten: Ziehen Sie nach außen, oder wählen Sie im Kontextmenü „Ganzes Bild anzeigen“. Kopieren, Speichern unter und Text erkennen verwenden nur den sichtbaren Teil.

### Screenshot an KI-Modell

- **Einrichten**: Wählen Sie beim ersten Mal Anbieter und Modell, geben Sie den API-Schlüssel ein und speichern Sie mit dem Test. „Screenshot an KI-Modell“ und die Texterkennung per KI-Modell verwenden dieselbe Einrichtung. Der Schlüssel wird verschlüsselt auf diesem PC gespeichert und nie mit exportiert oder synchronisiert.
- **Aufgabe**: Wählen Sie Erklären, Zusammenfassen, Übersetzen, Tabelle auslesen oder Lösen, oder formulieren Sie unter „Anweisung“ selbst.
- Auf dem Mac wird Markdown formatiert angezeigt. „Kopieren“ übernimmt die ursprüngliche Antwort.
- **Windows** · **Ergebnis**: Das Fenster zeigt eine Miniatur des Screenshots und dann die Antwort. Ein Klick auf die Miniatur vergrößert sie im Fenster, ein weiterer Klick oder Esc verkleinert sie wieder. Markdown wird formatiert angezeigt, **Kopieren** liefert den Originaltext des Modells; nur eine Tabelle wird so kopiert, dass Sie sie in Excel einfügen können. Nicht zufrieden? Klicken Sie auf **Neu erstellen** oder geben Sie vorher einen Zusatzwunsch ein. Frühere Ergebnisse blättern Sie oben rechts mit **‹ 2/3 ›** durch; beim Schließen des Fensters werden sie verworfen. Das Fenster lässt sich an einer freien Stelle ziehen und bleibt dann dort, wo Sie es ablegen.
- **Bild**: Es wird vor dem Senden automatisch komprimiert, die lange Seite hat höchstens 2560 Pixel. Gesendet wird sofort nach der Auswahl; ein Schritt zum Beschriften oder Verpixeln ist nicht vorgesehen. Wählen Sie daher nichts Vertrauliches mit aus.
- **Empfänger**: Screenshot und Anweisung gehen direkt an den eingerichteten Anbieter oder die eingerichtete Adresse, nicht über einen Server von Mousetroke. Bei einem Dienst auf diesem PC, etwa Ollama, geht der Screenshot nur an diesen; bei einem Cloud-Modell leitet der Dienst ihn weiter. Kosten und Datennutzung richten sich nach dem Anbieter; prüfen Sie dies, bevor Sie Vertrauliches senden.

## Katalog

Die folgenden Tabellen werden aus der Registrierung erzeugt und enthalten alle 118 Einträge. ✓ bedeutet, dass die Aktion auf dieser Plattform umgesetzt ist; die Verfügbarkeit hängt weiterhin von App, Hardware und nötigen Berechtigungen ab.

<!-- action-library:generated:start -->

### Browser

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Zurück<br>`browser.back` | Für Webbrowser. | — | ✓ | ✓ |
| Vorwärts<br>`browser.forward` | Für Webbrowser. | — | ✓ | ✓ |
| Aktualisieren<br>`browser.reload` | Für Webbrowser. | — | ✓ | ✓ |
| Ohne Cache neu laden<br>`browser.hard_reload` | Für Webbrowser. | — | ✓ | ✓ |
| Neuer Tab<br>`browser.new_tab` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Tab schließen<br>`browser.close_tab` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Geschlossenen Tab wieder öffnen<br>`browser.reopen_tab` | Für Webbrowser. | — | ✓ | ✓ |
| Vorheriger Tab<br>`browser.prev_tab` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Nächster Tab<br>`browser.next_tab` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Neues Fenster<br>`browser.new_window` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Neues privates Fenster<br>`browser.private_window` | Chrome, Edge und Safari; Firefox nutzt ein anderes Kürzel. | — | ✓ | ✓ |
| Adressleiste fokussieren<br>`browser.address_bar` | Für Webbrowser. | — | ✓ | ✓ |
| Auf Seite suchen<br>`browser.find` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Seite als Lesezeichen speichern<br>`browser.bookmark` | Für Webbrowser. | — | ✓ | ✓ |
| Vergrößern<br>`view.zoom_in` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Verkleinern<br>`view.zoom_out` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Zoom zurücksetzen<br>`view.zoom_reset` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |

### Bearbeiten

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Zum Anfang<br>`view.top` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Ans Ende<br>`view.bottom` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Eine Seite nach oben<br>`view.page_up` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Eine Seite nach unten<br>`view.page_down` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Kopieren<br>`edit.copy` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Ausschneiden<br>`edit.cut` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Einfügen<br>`edit.paste` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Einfügen und Eingabetaste<br>`edit.paste_enter` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Als reinen Text einfügen<br>`edit.paste_plain` | Apps mit Einfügen ohne Formatierung; Kürzel können abweichen. | — | ✓ | ✓ |
| Alles auswählen<br>`edit.select_all` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Rückgängig<br>`edit.undo` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Wiederholen<br>`edit.redo` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Speichern<br>`edit.save` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Eingabetaste<br>`key.enter` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Rücktaste<br>`key.backspace` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Entf<br>`key.delete` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Abbrechen (Esc)<br>`key.escape` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |
| Vollbild<br>`view.fullscreen` | Browser, Editoren und andere Apps mit diesem Tastenkürzel. | — | ✓ | ✓ |

### Text

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Text einfügen<br>`text.type` | Texteingaben in Apps; fügt ein und stellt die Zwischenablage wieder her. | Text (`text`): erforderlich<br>Eingabemethode (`method`): Einfügen und Zwischenablage wiederherstellen (`paste`) / Zeichen eingeben (`type`); Standard: Einfügen und Zwischenablage wiederherstellen<br>Wartezeit nach Einfügen (ms) (`paste_delay_ms`): Standard: `150`; nur bei Eingabemethode: Einfügen und Zwischenablage wiederherstellen | ✓ | ✓ |
| Datum und Uhrzeit einfügen<br>`text.datetime` | Texteingaben in Apps; nutzt lokale Datums- und Zeitangaben. | Datums- und Zeitformat (`format`): 2026-10-24 (`date_iso`) / 2026年10月24日 (`date_local`) / 10/24/2026 (`date_us`) / 14:30 (`time`) / 2026-10-24 14:30 (`datetime`) / Benutzerdefiniert (`custom`); Standard: 2026-10-24<br>Eigenes Format (`custom_format`): Standard: `YYYY-MM-DD`; nur bei Datums- und Zeitformat: Benutzerdefiniert<br>Eingabemethode (`method`): Einfügen und Zwischenablage wiederherstellen (`paste`) / Zeichen eingeben (`type`); Standard: Einfügen und Zwischenablage wiederherstellen<br>Wartezeit nach Einfügen (ms) (`paste_delay_ms`): Standard: `150`; nur bei Eingabemethode: Einfügen und Zwischenablage wiederherstellen | ✓ | ✓ |
| Websuche<br>`text.search` | Nutzt den Standardbrowser; zuerst Text in der aktuellen App auswählen. Eine ausgewählte URL wird direkt geöffnet. | Suchmaschine (`engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`) / Benutzerdefiniert (`custom`); Baidu bei vereinfachter chinesischer Oberfläche, sonst Google<br>Eigene URL (`url`): Standard: `https://www.google.com/search?q=%MS_SELECTED_TEXT%`; nur bei Suchmaschine: Benutzerdefiniert | ✓ | ✓ |
| Ausgewählten Text übersetzen<br>`text.translate` | Nutzt den Standardbrowser; zuerst Text in der aktuellen App auswählen. | Übersetzungsdienst (`service`): Google Übersetzer (`google`) / DeepL (`deepl`) / Bing Übersetzer (`bing`); Standard: Google Übersetzer<br>Zielsprache (`target_language`): Sprache der Oberfläche verwenden (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); Standard: Sprache der Oberfläche verwenden | ✓ | ✓ |
| Ausgewählte URL öffnen<br>`text.open_selected_url` | Nutzt den Standardbrowser; zuerst Text in der aktuellen App auswählen. | — | ✓ | ✓ |
| Auswahl als reinen Text kopieren<br>`text.copy_plain` | Apps mit Textkopie; entfernt Formatierungen aus der Zwischenablage. | — | ✓ | ✓ |

### Fenster

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Minimieren<br>`window.minimize` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Maximieren / Wiederherstellen<br>`window.toggle_maximize` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Maximieren<br>`window.maximize` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Wiederherstellen<br>`window.restore` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Fenster schließen<br>`window.close` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| App beenden<br>`app.quit` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓ |
| Prozess beenden<br>`app.kill` | Beendet die Ziel-App sofort; ungespeicherte Daten gehen verloren. | — | ✓ | ✓ |
| Immer im Vordergrund<br>`window.toggle_topmost` | Immer im Vordergrund für das Zielfenster umschalten. | — | ✓ | macOS unterstützt das dauerhafte Voranstellen fremder App-Fenster nicht |
| An linke Bildschirmhälfte anpassen<br>`window.snap_left` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| An rechte Bildschirmhälfte anpassen<br>`window.snap_right` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Fenster zentrieren<br>`window.center` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Auf nächsten Bildschirm verschieben<br>`window.next_monitor` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Auf vorherigen Bildschirm verschieben<br>`window.prev_monitor` | Gilt für das Zielfenster der Geste. | — | ✓ | ✓<br>Erfordert die Berechtigung Bedienungshilfen. |
| Aktuelle App ausblenden<br>`app.hide` | Aktuelle Anwendung ausblenden. | — | Diese Aktion wird nur unter macOS unterstützt. | ✓ |

### Desktop & System

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| App wechseln<br>`desktop.switch_app` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Taskansicht / Mission Control<br>`desktop.task_view` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Desktop anzeigen<br>`desktop.show` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Vorheriger virtueller Desktop<br>`desktop.prev` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Nächster virtueller Desktop<br>`desktop.next` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Startmenü / Spotlight<br>`desktop.launcher` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Dateimanager öffnen<br>`desktop.files` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Zwischenablageverlauf<br>`desktop.clipboard_history` | Zwischenablageverlauf öffnen. | — | ✓ | Diese Aktion ist noch nicht verfügbar. |
| Emojis und Symbole<br>`desktop.emoji` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Mitteilungszentrale<br>`desktop.notifications` | Mitteilungszentrale öffnen. | — | ✓ | Diese Aktion wird nur unter Windows unterstützt. |
| Bildschirm sperren<br>`system.lock` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Task-Manager / Aktivitätsanzeige<br>`system.task_manager` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Dialog „Sofort beenden“<br>`system.force_quit_dialog` | Dialog zum sofortigen Beenden öffnen. | — | Diese Aktion wird nur unter macOS unterstützt. | ✓ |
| Systemeinstellungen<br>`system.settings` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Rechner<br>`system.calculator` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Bildschirm ausschalten<br>`system.display_off` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |
| Ruhezustand<br>`system.sleep` | Systemaktion; Verhalten hängt teils von Systemeinstellungen für Kürzel ab. | — | ✓ | ✓ |

### Screenshots

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Screenshot mit Anmerkungen<br>`capture.snip` | Bereich oder Fenster auswählen, einzeichnen, verpixeln oder Farben aufnehmen, dann kopieren oder speichern. | Aufzunehmender Bereich (`selection`): Selbst auswählen (`snip_manual`) / Gestenbereich (`snip_gesture`); Standard: Selbst auswählen<br>Nach der Aufnahme (`result`): Bearbeiten (`snip_edit`) / Direkt kopieren (`snip_copy`); Standard: Bearbeiten<br>Schnellspeicherort (`folder`): optional; nur bei Nach der Aufnahme: Bearbeiten | ✓ | ✓<br>Die Bildschirmaufnahme erlaubt die Aufnahme des ausgewählten Bereichs. Die integrierte Erkennung läuft lokal. Nur bei Auswahl von KI wird der Ausschnitt an den eingestellten Dienst gesendet. Ein Neustart ist nicht nötig. |
| Screenshot auf dem Bildschirm anheften<br>`capture.pin` | Das aufgenommene Bild bleibt im Vordergrund, praktisch zum Vergleichen. | Aufzunehmender Bereich (`selection`): Gestenbereich (`pin_gesture`) / Selbst auswählen (`snip_manual`); Standard: Gestenbereich | ✓ | ✓<br>Die Bildschirmaufnahme erlaubt die Aufnahme des ausgewählten Bereichs. Die integrierte Erkennung läuft lokal. Nur bei Auswahl von KI wird der Ausschnitt an den eingestellten Dienst gesendet. Ein Neustart ist nicht nötig. |
| Screenshot mit Texterkennung<br>`capture.ocr` | Liest Text aus Bildern und Videos, zum Kopieren, Übersetzen oder Suchen. | Zu lesender Bereich (`selection`): Gestenbereich (`ocr_gesture`) / Erst anpassen (`snip_gesture`) / Selbst auswählen (`snip_manual`); Standard: Gestenbereich<br>Nach dem Erkennen (`result`): Fenster anzeigen (`ocr_panel`) / Direkt kopieren (`ocr_copy`); Standard: Fenster anzeigen<br>OCR-Engine (`engine`): Automatisch (`ocr_auto`) / WeChat (`ocr_wechat`) / In Windows integriert (`ocr_system`) / KI-Modell (`ocr_llm`); Standard: Automatisch<br>Übersetzungsdienst (`service`): Google Übersetzer (`google`) / DeepL (`deepl`) / Bing Übersetzer (`bing`); Standard: Google Übersetzer; nur bei Nach dem Erkennen: Fenster anzeigen<br>Zielsprache (`target_language`): Sprache der Oberfläche verwenden (`ui`) / 简体中文 (`zh-CN`) / 繁體中文 (`zh-TW`) / English (`en-US`) / español (`es-ES`) / Français (`fr-FR`) / Deutsch (`de-DE`) / 日本語 (`ja-JP`) / Português (Brasil) (`pt-BR`) / Русский (`ru-RU`) / Italiano (`it-IT`) / 한국어 (`ko-KR`); Standard: Sprache der Oberfläche verwenden; nur bei Nach dem Erkennen: Fenster anzeigen<br>Suchmaschine (`search_engine`): Bing (`bing`) / Google (`google`) / Baidu (`baidu`) / DuckDuckGo (`duckduckgo`); Baidu bei vereinfachter chinesischer Oberfläche, sonst Google; nur bei Nach dem Erkennen: Fenster anzeigen | ✓ | ✓<br>Benötigt die Berechtigung zur Bildschirmaufnahme, denn für die Texterkennung wird zuerst ein Bild des Bildschirms gemacht. macOS fragt bei der ersten Verwendung danach. Kreisen Sie den Text nach dem Erlauben einfach erneut ein, ein Neustart ist nicht nötig. Ohne Berechtigung wird nichts aufgenommen oder gelesen. |
| Screenshot an KI-Modell<br>`capture.llm` | Ein KI-Modell erklärt, fasst zusammen, übersetzt oder extrahiert Tabellen. | Aufgabe (`task`): Erklären (`llm_explain`) / Zusammenfassen (`llm_summarize`) / Übersetzen (`llm_translate`) / Tabelle extrahieren (`llm_table`) / Lösen (`llm_solve`); Standard: Erklären<br>Anweisung (`prompt`): optional<br>Aufzunehmender Bereich (`selection`): Gestenbereich (`snip_gesture`) / Selbst auswählen (`snip_manual`); Standard: Gestenbereich<br>Danach (`result`): Fenster anzeigen (`ocr_panel`) / Direkt kopieren (`ocr_copy`); Standard: Fenster anzeigen | ✓ | ✓<br>Benötigt die Berechtigung zur Bildschirmaufnahme, denn für die Texterkennung wird zuerst ein Bild des Bildschirms gemacht. macOS fragt bei der ersten Verwendung danach. Kreisen Sie den Text nach dem Erlauben einfach erneut ein, ein Neustart ist nicht nötig. Ohne Berechtigung wird nichts aufgenommen oder gelesen. |
| System-Screenshot<br>`capture.region` | Bereich mit dem Screenshot-Werkzeug des Systems auswählen. | — | ✓ | ✓ |
| System-Vollbild-Screenshot<br>`capture.screen` | Speichert den ganzen Bildschirm als Bild, ohne Auswahl. | — | ✓ | ✓ |
| Screenshot-Werkzeug des Systems öffnen<br>`capture.tool` | Für verzögerte Screenshots und Bildschirmaufnahmen. | — | ✓<br>Bildschirmaufnahmen erfordern Windows 11. | ✓ |

### Medien

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Wiedergabe / Pause<br>`media.play_pause` | Medientasten des Systems; Unterstützung durch den Player erforderlich. | — | ✓ | ✓ |
| Vorheriger Titel<br>`media.previous` | Medientasten des Systems; Unterstützung durch den Player erforderlich. | — | ✓ | ✓ |
| Nächster Titel<br>`media.next` | Medientasten des Systems; Unterstützung durch den Player erforderlich. | — | ✓ | ✓ |
| Lauter<br>`media.volume_up` | Medientasten des Systems; Unterstützung durch den Player erforderlich. | Schrittweite (%) (`step`): Standard: `2` | ✓ | ✓ |
| Leiser<br>`media.volume_down` | Medientasten des Systems; Unterstützung durch den Player erforderlich. | Schrittweite (%) (`step`): Standard: `2` | ✓ | ✓ |
| Stumm<br>`media.mute` | Medientasten des Systems; Unterstützung durch den Player erforderlich. | — | ✓ | ✓ |
| Lautstärke festlegen<br>`media.set_volume` | Setzt die Ausgabelautstärke des Systems auf einen festen Wert. | Lautstärke (%) (`level`): Standard: `50` | ✓ | ✓ |
| Heller<br>`display.brightness_up` | Systemhelligkeit; hängt von Bildschirm und Treiber ab. | Schrittweite (%) (`step`): Standard: `10` | ✓ | ✓ |
| Dunkler<br>`display.brightness_down` | Systemhelligkeit; hängt von Bildschirm und Treiber ab. | Schrittweite (%) (`step`): Standard: `10` | ✓ | ✓ |
| Mehr Kontrast<br>`display.contrast_up` | Erhöht den Kontrast des Displays unter der Maus; funktioniert nur bei externen Displays mit DDC/CI, nicht bei eingebauten Laptop-Displays. | Schrittweite (%) (`step`): Standard: `10` | ✓ | Diese Aktion wird nur unter Windows unterstützt. |
| Weniger Kontrast<br>`display.contrast_down` | Verringert den Kontrast des Displays unter der Maus; funktioniert nur bei externen Displays mit DDC/CI, nicht bei eingebauten Laptop-Displays. | Schrittweite (%) (`step`): Standard: `10` | ✓ | Diese Aktion wird nur unter Windows unterstützt. |
| App-Lautstärke erhöhen<br>`media.app_volume_up` | Erhöht die Lautstärke einer einzelnen App (ihr Eintrag im Lautstärkemixer), ohne die Systemlautstärke zu ändern. Wirkt auf die App der Geste oder auf eine bestimmte App, die im Hintergrund läuft. | Welche App (`target`): App der Geste (`current_app`) / Gewählte App (`chosen_app`); Standard: App der Geste<br>App (`app`): erforderlich; nur bei Welche App: Gewählte App<br>Schrittweite (%) (`step`): Standard: `10` | ✓ | Diese Aktion ist noch nicht verfügbar. |
| App-Lautstärke verringern<br>`media.app_volume_down` | Verringert die Lautstärke einer einzelnen App (ihr Eintrag im Lautstärkemixer), ohne die Systemlautstärke zu ändern. Wirkt auf die App der Geste oder auf eine bestimmte App, die im Hintergrund läuft. | Welche App (`target`): App der Geste (`current_app`) / Gewählte App (`chosen_app`); Standard: App der Geste<br>App (`app`): erforderlich; nur bei Welche App: Gewählte App<br>Schrittweite (%) (`step`): Standard: `10` | ✓ | Diese Aktion ist noch nicht verfügbar. |
| App-Lautstärke festlegen<br>`media.app_set_volume` | Setzt die Lautstärke einer einzelnen App auf einen festen Wert, ohne die Systemlautstärke zu ändern. | Welche App (`target`): App der Geste (`current_app`) / Gewählte App (`chosen_app`); Standard: App der Geste<br>App (`app`): erforderlich; nur bei Welche App: Gewählte App<br>Lautstärke (%) (`level`): Standard: `50` | ✓ | Diese Aktion ist noch nicht verfügbar. |
| App stumm/laut umschalten<br>`media.app_mute` | Schaltet eine App stumm; beim erneuten Ausführen wird der Ton wieder eingeschaltet. Andere Apps sind nicht betroffen. | Welche App (`target`): App der Geste (`current_app`) / Gewählte App (`chosen_app`); Standard: App der Geste<br>App (`app`): erforderlich; nur bei Welche App: Gewählte App | ✓ | Diese Aktion wird nur unter Windows unterstützt. |
| Mikrofonlautstärke erhöhen<br>`media.mic_volume_up` | Erhöht die Lautstärke des Standard-Aufnahmegeräts des Systems. | Schrittweite (%) (`step`): Standard: `10` | ✓ | ✓ |
| Mikrofonlautstärke verringern<br>`media.mic_volume_down` | Verringert die Lautstärke des Standard-Aufnahmegeräts des Systems. | Schrittweite (%) (`step`): Standard: `10` | ✓ | ✓ |
| Mikrofonlautstärke festlegen<br>`media.mic_set_volume` | Setzt die Lautstärke des Standard-Aufnahmegeräts des Systems auf einen festen Wert. | Lautstärke (%) (`level`): Standard: `50` | ✓ | ✓ |
| Mikrofon stumm/laut umschalten<br>`media.mic_mute` | Schaltet das Mikrofon stumm; beim erneuten Ausführen wird es wieder eingeschaltet. | Beim Einschalten wiederherstellen auf (%) (`restore`): Standard: `50` | ✓<br>Windows verwendet den System-Schalter zum Stummschalten des Mikrofons und ändert die Lautstärke nicht, deshalb wird der Wiederherstellungswert unten nicht benötigt. | ✓<br>Hat das Eingabegerät einen eigenen Stummschalter, wird dieser umgeschaltet und die Lautstärke bleibt unverändert. Bei Geräten ohne Stummschalter wird beim Stummschalten die Eingangslautstärke auf 0 gesetzt und die bisherige Lautstärke gemerkt, beim Einschalten wird sie wiederhergestellt; ist keine Lautstärke gemerkt (z. B. weil Mousetroke neu gestartet wurde), wird der unten eingestellte Wert verwendet. |

### Öffnen

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Website öffnen<br>`open.website` | Öffnet die URL im Standardbrowser. | URL (`url`): Standard: `https://mousetroke.com/` | ✓ | ✓ |
| Ordner öffnen<br>`open.folder` | Öffnet den Pfad mit der Standard-App des Systems. | Pfad (`path`): erforderlich | ✓ | ✓ |
| Datei öffnen<br>`open.file` | Öffnet den Pfad mit der Standard-App des Systems. | Pfad (`path`): erforderlich | ✓ | ✓ |
| App öffnen oder aktivieren<br>`open.app` | Öffnet die App oder aktiviert ihr vorhandenes Fenster. | App (`app`): erforderlich<br>Als Administrator ausführen (`elevate`): Standard: `false`; nur Windows; wenn aktiviert, wird immer eine neue Instanz als Administrator gestartet statt zu einem offenen Fenster zu wechseln | ✓ | ✓ |

### Spaß

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Feuerwerk<br>`fun.fireworks` | Zündet auf dem Bildschirm unter dem Mauszeiger ein Feuerwerk, etwa 4 Sekunden. | — | ✓ | ✓ |
| Konfetti<br>`fun.confetti` | Konfettiregen aus beiden unteren Ecken, etwa 4 Sekunden. | — | ✓ | ✓ |
| Bombe werfen<br>`fun.bomb` | Wirft eine Bombe, die den Bildschirm zerreißt, etwa 5 Sekunden. | — | ✓ | ✓<br>Auf dem Mac wird der Bildschirm nicht aufgenommen, daher bricht oder verzerrt sich der Desktop selbst nicht. |
| Geldregen<br>`fun.money_rain` | Rote Umschläge und Goldmünzen regnen herab, etwa 4 Sekunden. | — | ✓ | ✓ |
| Herzen<br>`fun.hearts` | Eine Reihe Herzen steigt vom Mauszeiger auf, etwa 4 Sekunden. | — | ✓ | ✓ |
| Schwarzes Loch<br>`fun.black_hole` | Ein schwarzes Loch am Mauszeiger verschluckt den Bildschirm und spuckt ihn wieder aus, etwa 3 Sekunden. | — | ✓ | ✓<br>Auf dem Mac wird der Bildschirm nicht aufgenommen, daher bricht oder verzerrt sich der Desktop selbst nicht. |
| Schnee<br>`fun.snow` | Schnee rieselt über den Bildschirm, etwa 10 Sekunden. | — | ✓ | ✓ |
| Gesprungener Bildschirm<br>`fun.crack` | Der Bildschirm bekommt am Mauszeiger Risse und heilt dann wieder, etwa 3 Sekunden. | — | ✓ | ✓ |
| Sternschnuppen<br>`fun.meteors` | Der Bildschirm wird dunkel und einige Sternschnuppen ziehen vorbei, etwa 5 Sekunden. | — | ✓ | ✓ |

### Mousetroke

| Aktion / ID | Funktion und Einsatzbereich | Parameter | Windows | Mac |
|---|---|---|---|---|
| Gesten pausieren / fortsetzen<br>`mousetroke.toggle_pause` | Pausiert oder aktiviert die Gestenerkennung in Mousetroke. | — | ✓ | ✓ |
| Einstellungen öffnen<br>`mousetroke.settings` | Öffnet die Mousetroke-Einstellungen. | — | ✓ | ✓ |
| Gestenliste anzeigen<br>`mousetroke.cheatsheet` | Listet die Gesten der aktuellen App am Mauszeiger auf; ein Klick führt die Geste aus. | — | ✓ | ✓ |
| Gesten in dieser App deaktivieren<br>`mousetroke.disable_here` | Deaktiviert alle Gesten in der App unter dem Mauszeiger. Zum Rückgängigmachen die App in den Einstellungen suchen und Gesten wieder einschalten. | — | ✓ | ✓ |
| Schwebende Schaltfläche ein-/ausblenden<br>`mousetroke.floater_toggle` | Blendet die schwebende Schaltfläche aus den experimentellen Funktionen ein oder aus. Das Ausblenden ist vorübergehend; nach einem Neustart erscheint sie wieder. | — | ✓ | Diese Aktion wird nur unter Windows unterstützt. |
| Schwebende Schaltfläche anzeigen<br>`mousetroke.floater_show` | Zeigt die schwebende Schaltfläche aus den experimentellen Funktionen. | — | ✓ | Diese Aktion wird nur unter Windows unterstützt. |
| Schwebende Schaltfläche ausblenden<br>`mousetroke.floater_hide` | Blendet die schwebende Schaltfläche aus den experimentellen Funktionen vorübergehend aus; nach einem Neustart erscheint sie wieder. | — | ✓ | Diese Aktion wird nur unter Windows unterstützt. |

<!-- action-library:generated:end -->

Setzen Sie nach Änderungen an der Registrierung oder den Übersetzungen `UPDATE_ACTION_DOCS=1` und führen Sie `cargo test -p mousetroke-core --test action_docs` aus, um die Kataloge aller zehn Sprachen zu aktualisieren. Ohne diese Variable prüft derselbe Befehl, ob die eingecheckten Tabellen aktuell sind.
