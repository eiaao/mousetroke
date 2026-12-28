---
title: "Mausgesten"
description: "Maus-Zeichenfolgen und Formen aufnehmen, Maustasten, Rad und Tastaturtasten kombinieren und die Gestenerkennung justieren."
order: 3
---

# Mausgesten

## Eine gerichtete Zeichenfolge aufnehmen

Öffnen Sie **Alle Apps → Mausgesten → Neue Geste**. Benennen Sie sie und wählen Sie dann unter **Wie sie beginnt**: **Die rechte Maustaste gedrückt halten**, **Die mittlere Maustaste gedrückt halten**, **Die seitliche Taste 1 gedrückt halten** oder **Die seitliche Taste 2 gedrückt halten**. Die seitlichen Tasten entsprechen X1 und X2.

Halten Sie im Zeichenbereich die linke oder rechte Maustaste gedrückt, zeichnen Sie und lassen Sie los. Der Aufnahmebereich akzeptiert beide Tasten unabhängig von dem ausgewählten Auslöser. Gerade Segmente werden zu einer gerichteten Zeichenfolge wie `←` oder `↓→`; zeichnen Sie erneut, um sie zu ersetzen. Klicken Sie auf **Aktion auswählen**, suchen oder stöbern Sie in der [Aktionsbibliothek](action-library.md), wählen Sie eine Voreinstellung und legen Sie die nötigen Parameter fest. Eigene Tastenkürzel nehmen Sie oben in der Auswahl mit **Tastenkürzel senden…** auf; Befehle, Lua oder Menüs finden Sie unter **Erweitert**; siehe [Aktionen](actions.md). Probieren Sie die Geste außerhalb der Einstellungen mit der tatsächlichen Auslösertaste aus.

## Eine Form aufnehmen

Kurven wie C, O oder S sind Formgesten. Die Aufnahme erkennt eine Linie oder Form automatisch. Klicken Sie nötigenfalls nach dem Zeichnen auf **Als Form verwenden** oder **Als Linienzug verwenden**, oder wählen Sie **+ Schritt hinzufügen → Eine Form zeichnen**.

Zeichnen Sie dieselbe Form 2–3 Mal, mit gleichem Startpunkt und gleicher Richtung. Lassen Sie nach jedem Beispiel los. Zum Speichern ist mindestens ein gültiges Beispiel nötig; die Aufnahme behält bis zu fünf Beispiele und kann einzelne Beispiele entfernen. Beachten Sie die Meldungen zu Übereinstimmung und Konflikten. Formgesten werden beim Loslassen der Auslösertaste ausgeführt.

## Maustasten, Rad oder Tasten hinzufügen

Klicken Sie unter **Danach** auf **+ Schritt hinzufügen**. Sie können **Zeichenfolge zeichnen**, **Eine Form zeichnen**, eine Maustaste unter **Mit einer Maustaste klicken**, **Hoch** / **Runter** unter **Mausrad drehen** oder **Taste gedrückt halten** hinzufügen. Die letzte Option zeichnet die Taste auf, die Sie drücken.

Beginnen Sie zum Beispiel mit der rechten Taste und fügen Sie einen Linksklick hinzu, oder fügen Sie Rad nach oben hinzu, um bei gehaltener Auslösertaste wiederholt eine Lautstärkeaktion auszulösen. Schritte sind geordnet: Führen Sie sie in der angezeigten Reihenfolge aus, während Sie die Auslösertaste gedrückt halten. Entfernen Sie einen Schritt über seine ×-Schaltfläche.
Aktivieren Sie unter **Sondertasten halten** Strg, Umschalt oder Alt (auf dem Mac auch ⌘), um sie zusammen mit der Auslösertaste zu verwenden. Halten Sie sie vor oder nach dem Drücken der Auslösertaste; auch eine Zusatztaste plus einfacher Klick der Auslösertaste funktioniert (zum Beispiel **Umschalt + rechte Maustaste**). Linke und rechte Zusatztasten zählen als dieselbe Taste. In der Gestenliste beginnt die Beschreibung dieser Gesten mit der Zusatztaste, und am Symbol wird sie als kleines Badge angezeigt. Verwendet keine Geste die gehaltene Zusatztaste, werden Gesten ohne sie wie gewohnt erkannt.


### Linke Maustaste gedrückt halten + Tasten oder Maustasten

Wenn **Wie sie beginnt** auf **Die linke Maustaste gedrückt halten** steht, können Sie Tastaturtasten hinzufügen oder die rechte, mittlere oder seitliche Maustaste über **Mit einer Maustaste klicken**: ein Schritt (z. B. `B`) oder eine Folge (z. B. `E` und dann `W`, oder zweimal `1`). Halten Sie die linke Maustaste gedrückt, drücken Sie die Tasten und lassen Sie die Maustaste los, um die Aktion auszuführen. Sobald Sie eine Taste drücken, die eine Geste fortsetzt, zeigt ein Hinweis am unteren Bildschirmrand die bisherigen Tasten, oder den Namen der Geste, wenn nur noch eine Geste übrig ist und alle ihre Tasten gedrückt wurden. Drücken Sie danach eine Taste, die keine Geste fortsetzt, wird dieser Versuch abgebrochen, und das Loslassen der linken Maustaste bewirkt nichts. Normales Linksklicken, Ziehen und Textmarkieren bleiben unberührt: Solange die linke Maustaste gedrückt ist, werden nur Tasten abgefangen, die eine Geste fortsetzen, und Strg, Umschalt, Alt und Win nie. Drücken Sie nicht innerhalb von 3 Sekunden nach dem Drücken der linken Maustaste die erste Tastaturtaste, werden für dieses Halten keine Tastaturtasten abgefangen (Maustasten sind von dieser Grenze nicht betroffen). Das passt, wenn die linke Hand auf der Tastatur bleibt, zum Beispiel: Text durch Ziehen markieren, die linke Maustaste weiter gedrückt halten, `B` drücken und dann die Maustaste loslassen, um die Auswahl mit Bing zu suchen. Sie können auch nur die Maus benutzen: Weisen Sie **Die linke Maustaste gedrückt halten + mit der rechten Maustaste klicken** der Aktion „Kopieren“ zu, markieren Sie Text durch Ziehen, klicken Sie bei weiter gedrückter linker Maustaste mit der rechten Maustaste und lassen Sie los; die Auswahl wird kopiert, und es erscheint kein Kontextmenü.

Wenn Sie nach dem Drücken der linken Maustaste Tasten drücken oder Maustasten klicken, ohne die Maus zu bewegen, erhält das Programm beim Loslassen einen Linksklick; Halten auf einem Link oder einer Schaltfläche klickt sie also an. Für Aktionen ohne Bezug zur Auswahl, etwa Tab schließen oder nach oben scrollen, passt **Die rechte Maustaste gedrückt halten + mit der linken Maustaste klicken** besser: Dieser Linksklick wird nie an das Programm weitergegeben.

Beim Loslassen der linken Maustaste gibt Mousetroke das Loslassen zuerst an das Programm weiter und führt dann die Aktion aus. So werden Aktionen wie Alles auswählen oder Umbenennen nicht durch diesen Klick rückgängig gemacht. Aktionen, die den markierten Text verwenden (etwa Markierung suchen oder übersetzen oder eine URL bzw. ein Befehl mit `%MS_SELECTED_TEXT%`), lesen den Text vor dem Loslassen; eine Aktion, die nur kopiert oder ausschneidet (Strg+C oder Strg+X unter Windows, ⌘C oder ⌘X auf dem Mac), läuft ebenfalls vor dem Loslassen. Ist die Aktion ein Lua-Skript, ein Menü oder ein Kopieren zusammen mit weiteren Tasten, kann die Markierung verloren gehen, wenn Sie still auf bereits markiertem Text halten; verwenden Sie dann eine der genannten Aktionen.

Sie können auch einen einzelnen Mausrad-Schritt hinzufügen (Hoch oder Runter unter **Mausrad drehen**), etwa um bei gedrückter linker Taste die Lautstärke zu regeln: Linke Taste drücken, Maus nicht bewegen und scrollen – die Aktion läuft bei jeder Raste, beliebig oft. Haben Sie die Maus nach dem Drücken bewegt (etwa beim Scrollen während einer Textauswahl) oder ging in diesem Halten schon eine Raste an das Programm, scrollt das Rad wie gewohnt. Das Mausrad muss der einzige Schritt sein und lässt sich nicht mit Tasten kombinieren. Drücken und Loslassen der linken Taste erreichen das Programm weiterhin, beim Loslassen wird also an der gedrückten Stelle geklickt; am sichersten halten Sie über einer leeren Fläche oder dem Desktop.

Bei gerichteten Gesten führt **Sobald erkannt ausführen** ohne Warten auf das Loslassen aus. Das passt zu wiederholten Radaktionen. Formen warten immer auf das Loslassen. **Gestenname beim Zeichnen nicht anzeigen** blendet den Namen nur für diese Bindung aus.

## Erkennung und Erscheinungsbild

Unter **Einstellungen → Erkennung**:

| Einstellung | Wirkung |
|---|---|
| Wartezeit bis zur Behandlung als Klick | Standard 500 ms; Regler 150–1500 ms. So lange ohne Bewegung halten, um einen normalen Klick bzw. ein normales Ziehen durchzureichen. |
| Empfindlichkeit der Zeichenfolge | Standard 30 px; Regler 10–80 px. Kleinere Werte erkennen kürzere Striche, erleichtern aber versehentliche Gesten. |

Unter **Erscheinungsbild** gibt es **Oberflächendesign** (System, Hell oder Dunkel; gilt sofort für das Einstellungsfenster). **Feedback beim Zeichnen** ist eine Live-Vorschau mit drei Registerkarten am oberen Rand: **Spur**, **Richtungspfeile** und **Gestenname**; die Leiste unten enthält Schalter und Optionen der aktuellen Registerkarte. Die drei Schalter sind voneinander unabhängig. Schalten Sie zum Beispiel nur die Pfeile aus, sehen Sie beim Zeichnen nur die Spur, und der Name erscheint, sobald eine Geste passt; **Gestenname** steuert zugleich den Hinweis **Nicht erkannt**, wenn nichts passt. Zahlen ändern Sie mit − und + oder geben sie direkt ein. Die Spur bietet Breite, Farbe, Deckkraft, **Leuchten** (nur Windows, standardmäßig an; ausgeschaltet bleibt eine einfarbige Linie in der eingestellten Breite), **Am Ende ausblenden** und **Grau, bis erkannt** (standardmäßig aus; eingeschaltet ist die Spur grau, solange sie zu keiner Geste passt). Bei eingeschaltetem **Gestenname** verschwindet die Spur beim Loslassen sofort, ohne Ausblenden. Pfeile und Gestenname teilen sich Größe (16–96 px, Standard 24 px; auf hochauflösenden Bildschirmen vergrößerbar), Farbe und Deckkraft. Die Anzeigedauer (0,3–3 s, Standard 0,6 s: wie lange Gestenname und Hinweis „Nicht erkannt“ nach einer Geste stehen bleiben) stellen Sie auf der Registerkarte **Gestenname** ein. Spur und Hinweistext haben jeweils eine Farbe und eine Deckkraft; ohne **Grau, bis erkannt** ändern sie bei Erkennung einer Geste die Farbe nicht. Die Spur kann ihre Farbe auch entlang des Verlaufs wechseln: Wählen Sie in ihrer Farbliste **Regenbogen** oder **Zweifarbig**, dann wiederholen sich die Farben mit der gezeichneten Strecke; mit einer normalen Farbe wird sie wieder einfarbig. Zuletzt kommt **Bombe bei Gekritzel werfen (Easter Egg)**, standardmäßig an: Wird eine Geste zu lang und abgebrochen, fällt eine Bombe auf den Cursor, höchstens einmal in 30 Sekunden und nie in Vollbild-Apps. Einen Schieberegler für die Formerkennungsschwelle gibt es hier nicht.

## Suchen, duplizieren und deaktivieren

Drücken Sie **Strg+F** unter Windows oder **⌘+F** auf dem Mac, um die aktuelle Liste nach Name, Zeichenfolge oder Aktion zu durchsuchen. Nutzen Sie **Mausgesten** / **Bildschirmränder** und die Filter nach Taste/Position; **Aus** zeigt deaktivierte Einträge.

Mit **Sortieren** oben rechts über der Liste lassen sich Gesten in eigener Reihenfolge, zuletzt hinzugefügt, nach Name, nach Zeichenfolge oder nach Häufigkeit anzeigen. Nur die eigene Reihenfolge ändert die Reihenfolge in der Konfiguration: Gesten ziehen, um sie zu verschieben, oder die ausgewählte mit Alt+↑/↓ (Mac: ⌥+↑/↓) bewegen; die Änderung lässt sich rückgängig machen. Während einer Suche geht das nicht; zuerst die Suche leeren. Die anderen Optionen ändern nur die Anzeige; nach Zeichenfolge stehen Gesten mit gleichem Anfang beieinander. Die Häufigkeit stammt aus der Statistik dieses Computers. Die Auswahl wird auf diesem Computer für alle Apps gespeichert.

Ein einfacher Klick wählt eine Geste in der Liste nur aus. Doppelklicken Sie darauf, drücken Sie die Eingabetaste oder klicken Sie rechts in der Zeile auf die Schaltfläche ✎, um den Editor zu öffnen. Ist der Editor geöffnet, wechselt ein Klick auf eine andere Geste zu dieser. Rechts in jeder Zeile steht, was die Aktion konkret tut, etwa die Domain einer Website, die Suchmaschine oder der Ordnername; zeigen Sie mit der Maus darauf, um den vollständigen Wert zu sehen. Die Suche berücksichtigt diesen Text ebenfalls.

Klicken Sie in der Liste mit der rechten Maustaste auf eine Geste und wählen Sie **Duplizieren**, oder wählen Sie sie aus und drücken Sie Strg+D / ⌘+D. Mit **Kopieren nach / Verschieben nach…** im Kontextmenü legen Sie eine Geste in anderen Apps ab; siehe [App-spezifische Regeln](per-app.md). Geben Sie der Kopie eine andere Zeichenfolge: Identische Zeichnungen im selben Bereich kollidieren; verlassen Sie sich bei der Auswahl einer Aktion also nicht auf die Reihenfolge in der Liste. Verwenden Sie den Schalter **Ein** / **Aus** des Editors oder die Leertaste in einer ausgewählten Listenzeile, um eine Bindung zu deaktivieren, ohne sie zu löschen. Deaktivierte Bindungen reservieren ihre Auslösertaste nicht mehr von selbst. **Umbenennen** im Kontextmenü oder F2 auf einer ausgewählten Geste benennt sie direkt in der Liste um.

Weiter: [Gestenbibliothek](gesture-library.md), [Bildschirmränder](screen-edges.md), [App-spezifische Regeln](per-app.md), [Syntax für Tasten senden](key-sequences.md).
