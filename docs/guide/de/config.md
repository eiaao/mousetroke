---
title: "Konfiguration, Backup und Updates"
description: "Mousetroke-Konfiguration und Protokolle finden, Einstellungen exportieren und wiederherstellen, Änderungen neu laden, die App aktualisieren oder deinstallieren."
order: 11
---

# Konfiguration, Backup und Updates

## Dateispeicherorte

| Datei | Windows | Mac |
|---|---|---|
| Konfiguration | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| Laufzeitprotokoll | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

Protokolle wechseln nach dem Überschreiten von 1 MB zu `mousetroke.log.old`. **Über → Dateispeicherorte** zeigt die tatsächlichen Pfade an. **Ordner öffnen** öffnet den Konfigurationsordner; **Protokoll öffnen** das Laufzeitprotokoll, und **Diagnose exportieren** speichert Version, System, Einstellungsübersicht und letztes Protokoll als eine Datei neben dem Protokoll und kopiert sie in die Zwischenablage, damit Sie sie bei einer Fehlermeldung anhängen können. Unter **Import und Export** zeigt **Im Datei-Explorer anzeigen** unter Windows oder **Im Finder anzeigen** auf dem Mac die Konfiguration an.

## Portable Version (Windows)

Wenn Sie das Programm und seine Daten beieinander halten möchten (auf einem USB-Stick oder in einem synchronisierten Ordner, oder ohne in `%APPDATA%` zu schreiben), laden Sie [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip) herunter und entpacken Sie es in einen beschreibbaren Ordner. Neben `mousetroke.exe` enthält das Archiv die Vorlage `mousetroke.ini.sample`. Beim ersten Start kopiert das Programm sie nach `mousetroke.ini`:

```ini
[mousetroke]
edition=portable
data=data
```

Liegt `mousetroke.ini` neben `mousetroke.exe` und enthält `edition=portable`, werden Konfiguration, Statistik, Laufzeitprotokoll, Update-Status und der Cache des Einstellungsfensters im Ordner `data` neben der exe gespeichert. `data=` kann auf einen Pfad relativ zum Ordner der exe oder auf einen absoluten Pfad (zum Beispiel `D:\Sync\mousetroke`) geändert werden. **Über** zeigt hinter der Versionsnummer **Portable Version** an, und **Dateispeicherorte** zeigt die tatsächlichen Pfade.

- Die automatische Aktualisierung ersetzt nur `mousetroke.exe`; `mousetroke.ini` und Ihre Daten bleiben unberührt. Wenn Sie ein neueres Archiv über den Ordner entpacken, wird nur die Vorlage ersetzt, nicht Ihre bearbeitete `mousetroke.ini`. Nehmen Sie Änderungen in `mousetroke.ini` vor, nicht in der Vorlage.
- Der Ordner muss beschreibbar sein. In einem geschützten Verzeichnis wie `C:\Program Files` lassen sich keine Daten speichern, und die automatische Aktualisierung schlägt fehl.
- Wenn Sie **Gesten beim Windows-Start automatisch aktivieren** einschalten, wird weiterhin ein Autostart-Eintrag in die Registrierung geschrieben, und die erste Systembenachrichtigung registriert den App-Namen, den Benachrichtigungen benötigen. Beides gilt pro Benutzer und erfordert keine Administratorrechte.
- Beim Wechsel von der normalen zur portablen Version beenden Sie zuerst Mousetroke über den Infobereich (**Beenden**) und schließen Sie die Einstellungen. Kopieren Sie dann die Dateien aus `%APPDATA%\mousetroke` in den Ordner `data`, oder starten Sie die portable Version und nutzen **Import und Export**. Löschen Sie sowohl `mousetroke.ini` als auch `mousetroke.ini.sample`, um zur normalen Version zurückzukehren (wenn Sie nur `mousetroke.ini` löschen, wird sie beim nächsten Start aus der Vorlage neu erstellt). Nach dem Ändern oder Löschen von `mousetroke.ini` beenden Sie Mousetroke, schließen die Einstellungen und starten es erneut, damit die Änderung wirksam wird.
- Für einen Ordner, der zwischen mehreren Computern synchronisiert wird (zum Beispiel mit Syncthing), tragen Sie zusätzlich `local=%LOCALAPPDATA%\mousetroke` in `mousetroke.ini` ein. Statistik, Laufzeitprotokoll, Update-Status und der Cache des Einstellungsfensters landen dann auf jedem Computer lokal; synchronisiert werden nur `mousetroke.exe`, `mousetroke.ini` und `config.json`. Auf einem neuen Computer genügt es, `mousetroke.exe` aus dem synchronisierten Ordner zu starten. `%VARIABLEN%` werden aufgelöst; ist eine Variable nicht gesetzt, wird `local=` ignoriert. Bearbeiten Sie die Einstellungen trotzdem immer nur an einem Computer gleichzeitig.
- Lassen Sie Mousetroke auf zwei Computern nicht gleichzeitig dieselben Daten verwenden (zum Beispiel denselben `data`-Ordner auf einem synchronisierten Laufwerk); später gespeicherte Einstellungen überschreiben frühere.

## Konfiguration der Vollbild-Pause

`settings.pause_on_fullscreen` ist ein boolescher Wert mit Standard `true`. `fullscreen_policy` im App-Bereich akzeptiert `"inherit"` (Standard, globale Einstellung), `"allow"` (im Vollbild aktiv lassen) oder `"pause"` (im Vollbild pausieren). Beide Einstellungen gelten für Mausgesten und Rand-Auslöser. Fehlende Felder erhalten das bisherige Pausenverhalten.

`disabled_buttons` in einem App- oder Gruppenbereich listet die Maustasten auf, die direkt an die App gehen: `"right"`, `"middle"`, `"x1"` und `"x2"`. Standardmäßig ist die Liste leer. Version 0.4.14 und älter ignorieren das Feld und verwerfen es beim Speichern der Konfiguration.

`settings.scribble_bomb` ist ein boolescher Wert mit Standard `true`: Überschreitet eine Geste 50 Segmente und wird abgebrochen, wird am Cursor eine Bombe geworfen (höchstens einmal alle 30 Sekunden und nie, solange eine Vollbild-App im Vordergrund ist).

`settings.stall_cancel_ms` ist eine Zeit in Millisekunden mit Standard `10000`: Sobald die Spur erscheint, bricht so langes Stillhalten die Geste ab. In den Einstellungen heißt die Option **Pause mitten in der Geste bis zum Abbruch**. Mit `0` wird sie ausgeschaltet; das geht nur in der Konfigurationsdatei.

`settings.mac_reverse_wheel` ist ein boolescher Wert mit Standard `false` und wirkt nur unter macOS: Er kehrt das vertikale Scrollen normaler Mausräder um, Mausrad-Gesten ebenfalls; Trackpads und Magic Mouse bleiben unverändert. In den Einstellungen heißt die Option **Mausradrichtung umkehren**.

`settings.trail.glow` ist ein boolescher Wert mit Standard `true` und hat auf dem Mac keine Wirkung: Bei `false` entfällt das Leuchten um die Spur, und es wird nur eine einfarbige Linie in der eingestellten Breite gezeichnet. In den Einstellungen heißt die Option **Erscheinungsbild → Spur → Leuchten**.

`settings.trail.gray_unmatched` ist ein boolescher Wert mit Standard `false`: Bei `true` ist die Spur grau, solange sie zu keiner Geste passt, und erhält danach wieder die eingestellte Farbe. In den Einstellungen heißt die Option **Erscheinungsbild → Spur → Grau, bis erkannt**.

`settings.trail.gradient` lässt die Spur entlang ihres Verlaufs die Farbe wechseln: `"rainbow"` (Regenbogen) oder `"duo"` (zweifarbig); fehlt der Wert oder ist er unbekannt, bleibt die Spur einfarbig. Zweifarbig verläuft von `color_normal` zu `settings.trail.color_end` (`#RRGGBB`, Standard `#FF4D8D`) und wieder zurück, fortlaufend; die Deckkraft stammt aus `color_normal`. In den Einstellungen: **Erscheinungsbild → Spur → Farbe**. Version 0.4.14 und älter ignorieren beide Felder und verwerfen sie beim Speichern der Konfiguration.

`settings.label.background` ist die Hintergrundfarbe der Pfeile, des Gestennamens und anderer Hinweise im Format `#RRGGBBAA` (Standard `#14181CC8`). Die letzten beiden Stellen sind die Deckkraft: `00` bedeutet kein Hintergrund, unter 50 % erhält der Text eine Kontur. In den Einstellungen: **Erscheinungsbild → Gestenname → Hintergrund**. Version 0.4.18 und älter ignorieren dieses Feld und verwerfen es beim Speichern der Konfiguration.

`settings.label.outline` ist ein boolescher Wert, Standard `true`: Mit `false` erhält der Text nie eine Kontur, egal wie schwach der Hintergrund ist. In den Einstellungen: **Erscheinungsbild → Gestenname → Hintergrund → Textkontur**. Version 0.4.18 und älter ignorieren dieses Feld und verwerfen es beim Speichern der Konfiguration.

## Exportieren, Importieren und Wiederherstellen

Klicken Sie unter **Import und Export → Mousetroke-Konfigurationsdatei** auf **Exportieren…** und speichern Sie ein JSON-Backup.

**Importieren…** ist für Konfigurationen, die andere Personen teilen. Es öffnet eine Vorschau, die die Gesten der Datei nach App auflistet; die angehakten werden mit Ihrer aktuellen Konfiguration zusammengeführt, und standardmäßig wird nichts ersetzt, was Sie bereits haben. Gesten, die Befehle oder Skripte ausführen oder Programme öffnen, werden ausgeschaltet importiert, mit „(prüfen)“ hinter dem Namen, damit Sie sie prüfen können, bevor Sie sie einschalten. Gesten mit derselben Zeichnung wie eine an derselben Stelle bereits aktivierte werden standardmäßig nicht importiert; wenn Sie eine anhaken, ersetzt sie die vorhandene Geste. Einstellungen werden nur importiert, wenn Sie diese Option anhaken, und auch dann behält dieser Computer sein Sync-Konto und seine Sprache.

**Aus Backup wiederherstellen…** ersetzt die gesamte aktuelle Konfiguration, einschließlich der Einstellungen, durch ein von Ihnen exportiertes Backup. Das Sync-Konto dieses Computers bleibt erhalten. Sie können einen Import oder eine Wiederherstellung mit Strg+Z unter Windows oder ⌘+Z auf dem Mac rückgängig machen, solange die Einstellungen geöffnet sind.

Sichern Sie vor der manuellen JSON-Bearbeitung ein Backup. Für eine direkte Wiederherstellung beenden Sie die Engine und schließen die Einstellungen, ersetzen `config.json` durch das Backup und öffnen Mousetroke anschließend erneut. Geschlossene Einstellungen verhindern, dass ihr automatisches Speichern die wiederhergestellte Datei überschreibt.

## Von StrokesPlus.net importieren

Nur unter Windows verfügbar.

Klicken Sie unter **Import und Export → Von StrokesPlus.net importieren** auf **Datei wählen und Vorschau…** und wählen Sie die StrokesPlus.net-Einstellungsdatei `StrokesPlus.net.json`, um die Importseite zu öffnen. Die Aktionen sind nach App gruppiert; jede Zeile zeigt die Zeichnung, die umgewandelte Aktion und wie oft sie in StrokesPlus.net verwendet wurde. Klicken Sie auf eine Zeile, um die ursprünglichen Schritte oder das Skript zu sehen. Die Aktionen sind auf drei Tabs verteilt:

- **Bereit**: wird vollständig umgewandelt. Aktionen, die aktiviert sind und in StrokesPlus.net verwendet wurden, sind standardmäßig ausgewählt.
- **Prüfen**: wird umgewandelt, verhält sich aber möglicherweise nicht ganz gleich, zum Beispiel erfolgt ein Klick jetzt an der aktuellen Zeigerposition. Auch Aktionen, deren Zeichnung einer vorhandenen Geste oder einer anderen importierten entspricht, stehen hier. Diese werden ausgeschaltet importiert, mit „(prüfen)“ hinter dem Namen; prüfen Sie sie und schalten Sie sie dann ein.
- **Übersprungen**: wird nicht importiert, nach Grund gruppiert. Dazu gehören geänderte oder selbst geschriebene JavaScript-Skripte (nur unveränderte mitgelieferte Skripte von StrokesPlus.net werden umgewandelt), Aktionen, die Fenster- oder App-Vorgänge mit anderen Schritten mischen, eigenständige Hotkeys, Textbausteine, Makros, Ereignisaktionen, Auslöser über Bildschirmbereiche und App-Regeln, die nach Fensterklasse oder Titel abgleichen.

**Bereit** und **Prüfen** haben je **Alle auswählen** und **Keine auswählen**, die nur den jeweiligen Tab betreffen; **Vorschläge wiederherstellen** stellt die ursprüngliche Auswahl wieder her. **Nie verwendete ausblenden** ist standardmäßig aktiv; schalten Sie es aus, um nie verwendete Aktionen zu sehen und auszuwählen.

Ist **Zur Gestenbibliothek hinzufügen** angehakt, werden die Gestenformen zur Gestenbibliothek hinzugefügt, damit andere Apps sie wiederverwenden können; öffnen Sie die Option, um zu wählen, welche Zeichnungen hinzugefügt werden. App-Regeln werden zu Apps; eine Regel mit mehreren Programmnamen, getrennt durch `|`, wird zu einer Gruppe; die mitgelieferte Desktop-Regel von StrokesPlus.net wird zu **Desktop**; ignorierte Anwendungen werden zu Apps mit ausgeschalteten Gesten.

**Mit aktuellen Einstellungen zusammenführen** ergänzt Ihre vorhandenen Einstellungen. **Aktuelle Gesten ersetzen** leert zuerst Ihre Gesten, die Gestenbibliothek, Gruppen und App-Regeln und behält Ihre Einstellungen. Sie können den Import mit Strg+Z rückgängig machen, solange die Einstellungen geöffnet sind.

## Mit WebDAV synchronisieren

Die Einstellungen können eine Kopie der Konfiguration auf einem WebDAV-Server wie Jianguoyun (坚果云) ablegen. Aktiviere unter **Import und Export → Konfigurationssynchronisierung (WebDAV)** die Synchronisierung und trage Serveradresse (standardmäßig `https://dav.jianguoyun.com/dav/`), Konto, App-Passwort und den Pfad der entfernten Datei ein (standardmäßig `我的坚果云/mousetroke-config.json`; bei Jianguoyun muss die Datei in einem Synchronisierungsordner liegen, geschrieben als „Ordner/Datei“). Teste die Verbindung und lade dann im selben Bereich die aktuelle Konfiguration hoch oder lade sie herunter und ersetze sie. Jianguoyun-App-Passwörter legst du unter Kontoinformationen → Sicherheit an; verwende dieses Passwort, nicht dein Anmeldepasswort. Die Synchronisierung ist manuell und läuft nie im Hintergrund; Hochladen überschreibt die entfernte Datei, Herunterladen ersetzt die Konfiguration dieses Computers (Strg+Z bzw. ⌘+Z macht das bei offenen Einstellungen rückgängig). Die Zugangsdaten stehen im Klartext in `config.json` und fehlen im Diagnosebericht.  Die hochgeladene Kopie enthält Konto, App-Passwort und Synchronisierungseinstellungen nicht – jedes Gerät trägt seine eigenen ein; alles andere, Einstellungen inklusive, reist mit der Datei.

Die Serveradresse darf auch mit `http://` beginnen. Adressen im lokalen Netzwerk funktionieren sofort; bei einer Adresse im Internet erklärt Mousetroke beim ersten Mal die Risiken und verbindet sich erst nach deiner Bestätigung. http ist unverschlüsselt, Konto, App-Passwort und Konfiguration werden also im Klartext übertragen; verwende nach Möglichkeit https.

## Neuladen und Zurücksetzen

Die Engine überwacht den Datei-Zeitstempel der Konfiguration. Windows prüft etwa einmal pro Sekunde; der Mac prüft im Wartungszweig, der alle zwei Sekunden ausgeführt wird. Eine während einer Geste eingegangene Änderung wird nach dem Ende der Aufnahme angewendet. Ungültiges JSON lässt die zuvor aktive Konfiguration in Gebrauch und vermerkt einen Fehler im Protokoll.

Solange die Konfigurationsdatei lesbar ist, bieten die Einstellungen keine Schaltfläche zum Zurücksetzen auf die Standardwerte. Um mit den integrierten Standardwerten zu beginnen, beenden Sie Mousetroke, schließen die Einstellungen, sichern `config.json` und entfernen oder benennen es um und öffnen Mousetroke erneut. Eine fehlende Datei wird mit plattformspezifischen Standardwerten initialisiert. Eine fehlerhafte Datei wird nicht überschrieben. Klicken Sie oben im Einstellungsfenster auf **Standardwerte verwenden und Originaldatei behalten**, um zu den Standardwerten zurückzukehren; die fehlerhafte Datei bleibt umbenannt im selben Ordner.

## Updates

**Einstellungen → Automatisch nach Updates suchen** ist standardmäßig aktiviert und fragt GitHub einmal täglich ab. Schalten Sie es dort aus, um die automatische Prüfung zu stoppen. Verwenden Sie **Über → Nach Updates suchen** für eine manuelle Prüfung und **Was ist neu?** für Versionshinweise. Ein Menüeintrag für eine neue Version öffnet ebenfalls das Über-Fenster. Wenn GitHub nicht erreichbar ist, wechselt die Prüfung automatisch zum Mirror `dl.mousetroke.com`. Unter Windows und auf dem Mac gilt das auch für Downloads in der App, mit derselben SHA-256-Prüfung.

Unter Windows lädt **Jetzt aktualisieren** die ausführbare Datei herunter, prüft ihren SHA-256, ersetzt die laufende Kopie und startet neu. **Downloadseite öffnen** steht für die manuelle Installation zur Verfügung.

Auf dem Mac lädt **Jetzt aktualisieren** das DMG herunter, prüft SHA-256, Bundle-Identität, Version und die Signieranforderung, ersetzt die App und startet neu. Das alte Bundle wandert nach dem Beenden in den Papierkorb; schlägt das Ersetzen oder die Neustart-Übergabe fehl, wird es wiederhergestellt. **Manuell herunterladen** ist verfügbar, wenn der Installationsordner nicht beschreibbar ist oder das Update fehlschlägt. In-App-Updates vermeiden eine erneute Browser-Quarantäne-Aufforderung und bewahren die Installationsidentität, die für Berechtigungen verwendet wird. Ein frischer Download über den Browser braucht eventuell erneut **Trotzdem öffnen**.

Unter Linux wird nichts automatisch heruntergeladen oder installiert. Bei einer neuen Version erscheinen eine Benachrichtigung und ein Eintrag im Tray-Menü. **Paket herunterladen** lädt das deb im Browser herunter; zum Installieren doppelklicken, danach Mousetroke über das Anwendungsmenü wieder öffnen. SHA-256 wird hier nicht automatisch geprüft; bei Bedarf mit `SHA256SUMS.txt` auf der Release-Seite vergleichen.

## Deinstallation

Windows: Deaktivieren Sie **Gesten beim Windows-Start automatisch aktivieren** in den Einstellungen, wählen Sie im Infobereich **Beenden**, schließen Sie die Einstellungen und löschen Sie anschließend die ausführbare Datei sowie `%APPDATA%\mousetroke`, wenn Sie Einstellungen oder Protokolle nicht mehr brauchen. Bei der portablen Version genügt es, nach dem Ausschalten des Autostarts den gesamten Ordner zu löschen; zeigt `data=` auf einen anderen Ort, löschen Sie auch diesen Ordner separat.

Mac: Wählen Sie in der Menüleiste **Beenden**, schließen Sie die Einstellungen und löschen Sie `Mousetroke.app`. Um auch die Daten zu entfernen, löschen Sie `~/Library/Application Support/mousetroke` und `~/Library/Logs/mousetroke`. Entfernen Sie Mousetroke aus den Anmeldeobjekten in den Systemeinstellungen. Bewahren Sie ein exportiertes Backup auf, falls Sie später neu installieren möchten.

Siehe [Fehlerbehebung](troubleshooting.md) bei Konfigurationsfehlern und fehlenden Protokollen.
