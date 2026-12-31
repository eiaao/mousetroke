---
title: "Bildschirmecken und -ränder"
description: "Hot Corners, Randscrollen für Lautstärke und Helligkeit, Randklicks und Reib-Gesten unter Windows und Mac konfigurieren."
order: 4
---

# Bildschirmecken und -ränder

**Linux · Plasma** — Alle Ecken sind standardmäßig deaktiviert. Aktiviere die rechte untere Ecke, um dort mit dem Mauszeiger den Desktop einzublenden. Linux unterstützt nur die vier Ecken. Weitere Schritte sind nicht möglich. Auch das Ziehen mit dem Touchpad in eine aktivierte Ecke kann die Aktion auslösen. Helligkeitsgesten ändern die Helligkeit aller von Plasma unterstützten Bildschirme gleichzeitig.

## Die Standardeinstellungen ausprobieren

Unter **Alle Apps → Bildschirmränder** ist jede Ecken- oder Randbindung bearbeitbar.

| Auslöser | Windows-Standard | Mac-Standard |
|---|---|---|
| In die untere linke Ecke stoßen | Startmenü | Spotlight |
| In die untere rechte Ecke stoßen | Desktop anzeigen | Desktop anzeigen (F11) |
| In die obere linke Ecke stoßen | App wechseln (Alt+Tab) | Mission Control (Control+Up) |
| In die obere rechte Ecke stoßen | Taskansicht (Win+Tab) | Bindung anfangs deaktiviert |
| Am oberen Rand scrollen | Lauter / Leiser | Lauter / Leiser |
| Mittelklick am oberen Rand | Stumm | Stumm |
| Rechtsklick am oberen Rand | Wiedergabe / Pause | Wiedergabe / Pause |
| Am unteren Rand scrollen | Heller / Dunkler | Helligkeitsbindungen anfangs deaktiviert |
| Rechten Rand zweimal auf/ab reiben | Task-Manager-Bindung; zuerst **Sobald erkannt ausführen** aktivieren | Activity Monitor |

Eckenaktionen brauchen keine Taste: Stoßen Sie den Zeiger in die Ecke. Randscrollen und -klicks erfordern, dass der Zeiger den gewählten Rand berührt. Reiben bedeutet, entlang des Randes in den aufgezeichneten Richtungen zu fahren, statt das Rad zu drehen.

## Einen Rand-Auslöser konfigurieren

1. Wählen Sie **Bildschirmränder → Neuer Rand-Auslöser** im gewünschten App-Bereich oder in **Alle Apps**.
2. Wählen Sie unter **Wie sie beginnt** die Option **Bildschirmrand** und markieren Sie eine Seite oder Ecke im Diagramm.
3. Lassen Sie **Danach** für eine Eckenaktion leer oder fügen Sie mit **+ Schritt hinzufügen** Rad nach oben/unten, einen Mausklick oder eine Zeichenfolge entlang des Randes hinzu.
4. Wählen Sie eine [Aktion](actions.md). Für Lautstärke wählen Sie **Medien und System → Lauter** oder **Leiser**. Beim Scrollen wird die Aktion ohne weitere Einstellung bei jeder Raste ausgeführt; aktivieren Sie **Sobald erkannt ausführen** für klickfreies Reiben.

Für das Reiben fügen Sie **Zeichenfolge zeichnen** hinzu und zeichnen die wechselnden Richtungen auf. Ein nützliches Beispiel ist `↑↓↑↓` am rechten Rand. Testen Sie es mit einer harmlosen Aktion wie einem Lua-Hinweis, bevor Sie etwas Störendes zuweisen.

## Mehrere Bildschirme

Die äußeren Ränder und Ecken jedes Bildschirms können auslösen, also die Stellen, an denen der Mauszeiger beim Hinausschieben anhält. Die Grenze zwischen zwei Bildschirmen zählt nicht als Rand, damit beim Wechsel auf den anderen Bildschirm nichts versehentlich auslöst. Eine Ecke, die an einen anderen Bildschirm grenzt, zählt ebenfalls nicht als Ecke: Schließt sich rechts neben der oberen rechten Ecke ein weiterer Bildschirm an, gilt sie nur als oberer Rand.

## Helligkeit und Plattformunterschiede

**Heller** / **Dunkler** unter Windows beginnt mit dem Bildschirm unter dem Cursor, stellt standardmäßig um 10 Prozentpunkte ein und zeigt das Ergebnis an. Es versucht DDC/CI, dann WMI. Externe Displays müssen DDC/CI unterstützen und erlauben. Der WMI-Fallback verwendet das erste WMI-Helligkeitsgerät, meist ein eingebautes Panel; es wird nicht dem Bildschirm unter dem Cursor zugeordnet. Schlagen beide Wege fehl, erscheint eine Bildschirmmeldung. Für eine andere Schrittweite verwenden Sie **Heller** oder **Dunkler** aus der [Aktionsbibliothek](action-library.md).

**Medien und System → Heller** / **Dunkler** auf dem Mac sendet systemeigene Helligkeitstasten-Ereignisse für das eingebaute Display. Es wählt nicht den Bildschirm unter dem Cursor und unterstützt keine externen DDC/CI-Displays. Die Standardbindungen am unteren Rand sind deaktiviert. Die Lua-Helligkeits-APIs unterstützen auf dem Mac nur das eingebaute Display, keine externen Displays.

Auf dem Mac warnt Mousetroke, wenn eine System-Hot Corner eine konfigurierte Ecke überlappt. Ändern Sie eine der Zuweisungen, um konkurrierende Aktionen zu vermeiden. Systemkurzbefehle wie F11 oder Control+Up hängen von den macOS-Kurzbefehleinstellungen ab.

App-Ausschlüsse unterdrücken auch Rand-Auslöser; die Vollbilderkennung tut dies standardmäßig ebenfalls. Siehe [App-spezifische Regeln](per-app.md), wenn ein Rand in einer App funktioniert und in einer anderen nicht.
