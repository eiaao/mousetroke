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

`settings.scribble_bomb` ist ein boolescher Wert mit Standard `true`: Überschreitet eine Geste 50 Segmente und wird abgebrochen, wird am Cursor eine Bombe geworfen (höchstens einmal alle 30 Sekunden und nie, solange eine Vollbild-App im Vordergrund ist).

## Exportieren, Importieren und Wiederherstellen

Klicken Sie unter **Import und Export → Mousetroke-Konfigurationsdatei** auf **Exportieren…** und speichern Sie ein JSON-Backup. **Aus Datei importieren…** liest eine Mousetroke-Konfigurations-JSON und ersetzt die aktuelle Konfiguration, einschließlich der Einstellungen. Sie führt diese Datei nicht mit Ihren aktuellen Bindungen zusammen. Eine Zusammenführungsoption für die native Konfiguration gibt es in diesem Ablauf nicht. Sie können den Import mit Strg+Z unter Windows oder ⌘+Z auf dem Mac rückgängig machen, solange die Einstellungen geöffnet sind.

Sichern Sie vor der manuellen JSON-Bearbeitung ein Backup. Für eine direkte Wiederherstellung beenden Sie die Engine und schließen die Einstellungen, ersetzen `config.json` durch das Backup und öffnen Mousetroke anschließend erneut. Geschlossene Einstellungen verhindern, dass ihr automatisches Speichern die wiederhergestellte Datei überschreibt.

## Mit WebDAV synchronisieren

Die Einstellungen können eine Kopie der Konfiguration auf einem WebDAV-Server wie Jianguoyun (坚果云) ablegen. Öffne **Einstellungen → Konfigurationssynchronisierung (WebDAV)**, aktiviere sie und trage Serveradresse (standardmäßig `https://dav.jianguoyun.com/dav/`), Konto, App-Passwort und den Pfad der entfernten Datei ein. Teste dort die Verbindung und nutze dann **Import und Export → Konfigurationssynchronisierung**, um die aktuelle Konfiguration hochzuladen oder herunterzuladen und zu ersetzen. Jianguoyun-App-Passwörter legst du unter Kontoinformationen → Sicherheit an; verwende dieses Passwort, nicht dein Anmeldepasswort. Die Synchronisierung ist manuell und läuft nie im Hintergrund; Hochladen überschreibt die entfernte Datei, Herunterladen ersetzt die Konfiguration dieses Computers (Strg+Z bzw. ⌘+Z macht das bei offenen Einstellungen rückgängig). Die Zugangsdaten stehen im Klartext in `config.json` und fehlen im Diagnosebericht.  Die hochgeladene Kopie enthält Konto, App-Passwort und Synchronisierungseinstellungen nicht – jedes Gerät trägt seine eigenen ein; alles andere, Einstellungen inklusive, reist mit der Datei.

## Neuladen und Zurücksetzen

Die Engine überwacht den Datei-Zeitstempel der Konfiguration. Windows prüft etwa einmal pro Sekunde; der Mac prüft im Wartungszweig, der alle zwei Sekunden ausgeführt wird. Eine während einer Geste eingegangene Änderung wird nach dem Ende der Aufnahme angewendet. Ungültiges JSON lässt die zuvor aktive Konfiguration in Gebrauch und vermerkt einen Fehler im Protokoll.

Die aktuelle Einstellungen-Oberfläche hat keine Schaltfläche zum Zurücksetzen auf die Standardwerte. Um mit den integrierten Standardwerten zu beginnen, beenden Sie Mousetroke, schließen die Einstellungen, sichern `config.json` und entfernen oder benennen es um und öffnen Mousetroke erneut. Eine fehlende Datei wird mit plattformspezifischen Standardwerten initialisiert. Eine fehlerhafte Datei ist keine Anweisung zum Zurücksetzen.

## Updates

**Einstellungen → Automatisch nach Updates suchen** ist standardmäßig aktiviert und fragt GitHub einmal täglich ab. Schalten Sie es dort aus, um die automatische Prüfung zu stoppen. Verwenden Sie **Über → Nach Updates suchen** für eine manuelle Prüfung und **Was ist neu?** für Versionshinweise. Ein Menüeintrag für eine neue Version öffnet ebenfalls das Über-Fenster.

Unter Windows lädt **Jetzt aktualisieren** die ausführbare Datei herunter, prüft ihren SHA-256, ersetzt die laufende Kopie und startet neu. **Downloadseite öffnen** steht für die manuelle Installation zur Verfügung.

Auf dem Mac lädt **Jetzt aktualisieren** das DMG herunter, prüft SHA-256, Bundle-Identität, Version und die Signieranforderung, ersetzt die App und startet neu. Das alte Bundle wandert nach dem Beenden in den Papierkorb; schlägt das Ersetzen oder die Neustart-Übergabe fehl, wird es wiederhergestellt. **Manuell herunterladen** ist verfügbar, wenn der Installationsordner nicht beschreibbar ist oder das Update fehlschlägt. In-App-Updates vermeiden eine erneute Browser-Quarantäne-Aufforderung und bewahren die Installationsidentität, die für Berechtigungen verwendet wird. Ein frischer Download über den Browser braucht eventuell erneut **Trotzdem öffnen**.

## Deinstallation

Windows: Deaktivieren Sie **Gesten beim Windows-Start automatisch aktivieren** in den Einstellungen, wählen Sie im Infobereich **Beenden**, schließen Sie die Einstellungen und löschen Sie anschließend die ausführbare Datei sowie `%APPDATA%\mousetroke`, wenn Sie Einstellungen oder Protokolle nicht mehr brauchen. Bei der portablen Version genügt es, nach dem Ausschalten des Autostarts den gesamten Ordner zu löschen; zeigt `data=` auf einen anderen Ort, löschen Sie auch diesen Ordner separat.

Mac: Wählen Sie in der Menüleiste **Beenden**, schließen Sie die Einstellungen und löschen Sie `Mousetroke.app`. Um auch die Daten zu entfernen, löschen Sie `~/Library/Application Support/mousetroke` und `~/Library/Logs/mousetroke`. Entfernen Sie Mousetroke aus den Anmeldeobjekten in den Systemeinstellungen. Bewahren Sie ein exportiertes Backup auf, falls Sie später neu installieren möchten.

Siehe [Fehlerbehebung](troubleshooting.md) bei Konfigurationsfehlern und fehlenden Protokollen.
