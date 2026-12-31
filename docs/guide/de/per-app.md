---
title: "App-spezifische Regeln"
description: "Apps hinzufügen, App-Gruppen, globale Gesten überschreiben, Apps ausschließen und die Vollbild-Pause global oder pro App einstellen."
order: 6
---

# App-spezifische Regeln

## Eine Anwendung hinzufügen

Klicken Sie in der Seitenleiste auf **App hinzufügen…**. Wählen Sie **Eigene Gesten für die App** oder **Gesten darin deaktivieren** und dann:

- Wählen Sie einen Eintrag unter **Wird ausgeführt**.
- Klicken Sie auf **Fenster auswählen** und dann auf das Fenster der Anwendung; Esc oder Rechtsklick bricht ab.
- Verwenden Sie **Durchsuchen…**, um die Anwendung zu wählen.
- Ziehen Sie eine Anwendung oder ihre Verknüpfung in das Einstellungsfenster. Der Mac akzeptiert `.app`-Pakete und ausführbare Dateien; seine Bereiche verwenden, wenn verfügbar, Bundle-IDs.

Windows-Regeln können einen exe-Namen oder einen vollständigen Pfad unabhängig von der Groß-/Kleinschreibung treffen. Mac-App-Identitäten sehen üblicherweise wie `com.apple.Safari` aus. Verwenden Sie die Auswahl, statt die Identität zu raten. Der App-Bereich erscheint in der Seitenleiste und kann eigene Mausgesten und Bildschirmränder haben.

## App-spezifische und globale Gesten

**Alle Apps** enthält die globalen Gesten. Eine app-spezifische Geste hat Vorrang vor der entsprechenden globalen Geste. Ist **Auch globale Gesten verwenden** aktiviert, bleiben globale Bindungen verfügbar, wenn die Bindungen der App nicht passen. Schalten Sie die Option aus, um nur die Gesten dieser App zu verwenden.

Fügen Sie zum Beispiel einen Browser hinzu, erstellen Sie eine `↓→`-Geste mit rechter Taste und weisen Sie ihr dort eine andere Aktion zu. Andere Apps behalten die globale `↓→`-Aktion. Um ein vorhandenes Setup zu kopieren, verwenden Sie [Duplizieren](gestures.md#suchen-duplizieren-und-deaktivieren) im jeweiligen Bereich und bearbeiten Sie die Bindung. Um eine Zeichnung nur einmal aufzunehmen und ihr in jeder App eine eigene Aktion zu geben, nutzen Sie die [Gestenbibliothek](gesture-library.md).

Der Gesten-Editor zeigt an, wo die Bindung gespeichert ist. Klicken Sie in der Liste mit der rechten Maustaste auf die Geste und wählen Sie **Kopieren nach / Verschieben nach…**, wählen Sie die Ziel-Apps aus und klicken Sie dann auf **Kopieren** oder **Verschieben**. Sie können mehrere hinzugefügte Apps gleichzeitig als Ziel wählen oder im Dialog eine App hinzufügen. Kopien haben unabhängige Einstellungen; beim Verschieben wird die Bindung aus ihrem ursprünglichen Bereich entfernt. Hat ein Ziel bereits dieselbe Zeichnung, wählen Sie, ob sie übersprungen oder ersetzt werden soll. Der gesamte Vorgang lässt sich über die Meldung rückgängig machen. Eine Bindung, die in eine App mit deaktivierten Gesten kopiert wird, bleibt erhalten, wird dort aber erst ausgeführt, wenn Gesten aktiviert sind.

## Desktop

**Desktop** in der Seitenleiste enthält Gesten, die auf einer leeren Stelle des Desktops gezeichnet werden. Der Bereich funktioniert wie ein App-Bereich: Sie können eigene Gesten festlegen, **Auch globale Gesten verwenden** wählen oder **Gesten verwenden** ausschalten. Unter Windows gelten standardmäßig die globalen Gesten und die Bildschirmränder, dazu zwei Desktop-Gesten: Die Zeichnung für **Neuer Tab** erstellt einen neuen Ordner, und das Halten der rechten Taste beim Klicken mit der linken Taste benennt das ausgewählte Symbol um.

Auf dem Desktop werden Schließen, Minimieren, Maximieren und Anheften von Fenstern sowie Beenden und Erzwingen des Beendens einer App übersprungen, damit weder der Herunterfahren-Dialog erscheint noch der Datei-Explorer beendet wird.

Einstellungen aus einer früheren Version enthalten keinen **Desktop**, ebenso Einstellungen, in denen Sie ihn entfernt haben: Wählen Sie **Desktop** oben in der Liste **App hinzufügen…** oder verwenden Sie **Fenster auswählen** und klicken auf den Desktop. Unter Windows kommen beim Hinzufügen die beiden eingebauten Gesten dazu. Ist **Auch globale Gesten verwenden** ausgeschaltet, reagieren die übernommenen globalen Bildschirmränder auf dem Desktop nicht mehr; im **Desktop** selbst festgelegte Bildschirmränder funktionieren weiterhin.

Auf dem Mac lässt sich **Desktop** auf beiden Wegen hinzufügen und ist anfangs leer; bis dahin gelten dort gezeichnete Gesten für die vorderste App. Danach gelten sie auf freien Stellen des Schreibtischs und auf Symbolen, und Schreibtisch-Widgets behalten ihr eigenes Kontextmenü; Finder-Fenster zählen weiterhin zum Finder. Ein von Windows synchronisierter **Desktop** gilt auch auf dem Mac, seine beiden eingebauten Gesten senden aber Windows-Tasten; ändern Sie sie auf dem Mac in `#+n` (neuer Ordner) und `{ENTER}` (umbenennen). Tasteneingaben von Schreibtisch-Gesten wirken dort, wo die Geste beginnt. Beginnen Sie auf einem nicht ausgewählten Symbol, wird es zuerst ausgewählt. Beginnen Sie auf einem ausgewählten Symbol oder einer freien Stelle, werden die Tasten sofort gesendet, wenn der Schreibtisch den Fokus hat, und die Auswahl bleibt erhalten, auch bei mehreren Symbolen. Hat der Schreibtisch nicht den Fokus, etwa weil Sie ein Finder-Fenster verwenden, klickt Mousetroke zuerst einmal an der Startstelle und setzt den Zeiger wieder zurück: Eine freie Stelle ändert die Auswahl nicht, ein Symbol ist danach als einziges ausgewählt. Ist eine Sondertaste oder Maustaste gedrückt, die Startstelle verdeckt, drücken Sie währenddessen eine Taste oder Maustaste oder ist der Schreibtisch nicht innerhalb von 1 Sekunde bereit, wird nichts gesendet und Sie sehen „Klicken Sie zuerst auf den Schreibtisch und zeichnen Sie die Geste dann erneut“. Tastenfolgen, die nur aus Mausklicks oder Scrollen bestehen, brauchen den Fokus nicht und werden direkt ausgeführt. Der automatische Klick wurde unter macOS 27 getestet; funktioniert er unter einer älteren Version nicht, erscheint dieselbe Meldung.

Unter Linux lässt sich **Desktop** nur über die Liste **App hinzufügen…** hinzufügen; er ist anfangs leer und unterstützt keine Bildschirmränder.

## App-Gruppen

Fassen Sie eine Art von Apps in einer Gruppe zusammen; die Gesten der Gruppe gelten für alle Apps darin, und Sie müssen sie nicht für jede App einzeln einrichten. Klicken Sie oben in der Seitenleiste auf **Gruppe**, um eine anzulegen: Beginnen Sie mit den Vorschlägen **Browser**, **Code-Editoren**, **Office** und **Chat** (aufgelistet werden nur auf diesem Rechner erkannte Apps; Sie können Apps hinzufügen oder entfernen) oder legen Sie eine leere Gruppe an. Name und Symbol lassen sich ändern; als Symbol dient ein eingebautes oder das Symbol einer App der Gruppe. Eine Neuinstallation (erster Start, noch keine Konfigurationsdatei) bringt nur die Gruppen mit, für die auf diesem Rechner mindestens eine App erkannt wurde; ohne Office-App gibt es zum Beispiel keine Gruppe **Office**. Sie enthalten keine Gesten, das Verhalten ist also wie ohne Gruppen, und jede behält die vollständige Liste der vorgeschlagenen Apps, sodass eine später installierte ähnliche App automatisch dazugehört. Im Dialog zum Anlegen stehen die mitgelieferten Vorschläge unter **Vorgeschlagene Gruppen**: Vorschläge ohne erkannte App auf diesem Rechner werden ausgeblendet, bereits angelegte stehen am Ende (Sie können trotzdem noch eine anlegen).

Auf der Gruppenseite können Sie Apps hinzufügen und entfernen, **Gesten verwenden**, **Auch globale Gesten verwenden** und **Im Vollbild** einstellen und Gesten sowie Auslöseecken wie bei einer App hinzufügen. Eine App kann nur zu einer Gruppe gehören: Wechseln Sie unter **Gruppe** auf der App-Seite, oder fügen Sie sie auf einer Gruppenseite hinzu, um sie aus der alten Gruppe zu verschieben. Gruppen in der Seitenleiste lassen sich aufklappen und listen ihre Apps darunter auf; die Gruppenzeile zeigt die Anzahl der Gesten. Auch Apps ohne eigene Einstellungen werden aufgeführt; ein Klick darauf öffnet sie, um nur für sie Gesten hinzuzufügen. Beim Hinzufügen einer App lässt sich direkt eine Gruppe wählen; von einer Gruppenseite aus ist diese Gruppe vorausgewählt.

Als Gruppensymbol können Sie auch ein eigenes Bild verwenden: Klicken Sie in der Symbolauswahl auf **Bild hochladen…** (PNG, JPG, WebP, SVG oder ICO) und schneiden Sie durch Ziehen und Zoomen ein Quadrat zu. Das Bild wird zu einem kleinen Symbol verkleinert und in der Konfigurationsdatei gespeichert, sodass es beim Export mitkommt. In der Seitenleiste klappt ein Klick auf die ausgewählte Gruppe sie auf oder zu. Ein Rechtsklick auf eine Gruppe oder App öffnet ein Menü zum Anlegen einer Geste, Umbenennen, Ändern des Symbols, Hinzufügen von Programmen, Verschieben in eine Gruppe, Aktivieren oder Deaktivieren, Umschalten von **Auch globale Gesten verwenden** oder Löschen. Mit F2 benennen Sie die ausgewählte Gruppe oder App direkt in der Seitenleiste um. Sie können auch ziehen: Eine App auf einer Gruppe ablegen verschiebt sie hinein, außerhalb jeder Gruppe nimmt sie heraus, zwischen zwei Apps reiht sie dort ein; Gruppen lassen sich durch Ziehen umsortieren. Apps sind nach Namen sortiert, bis Sie sie ziehen; danach bleibt Ihre Reihenfolge, neue Apps kommen ans Ende. Die Reihenfolge betrifft nur die Seitenleiste. Esc bricht das Ziehen ab. Ein Rechtsklick auf eine leere Stelle der Liste fügt eine App hinzu oder legt eine Gruppe an.

Die Reihenfolge beim Abgleich ist App → Gruppe → **Alle Apps**: Zuerst gelten die eigenen Gesten der App, dann die der Gruppe, zuletzt die globalen. Schaltet eine App **Auch globale Gesten verwenden** aus, werden weder Gruppen- noch globale Gesten verwendet; schaltet eine Gruppe **Auch globale Gesten verwenden** aus, nutzen ihre Apps nur ihre eigenen Gesten und die der Gruppe. Schaltet eine Gruppe **Gesten verwenden** aus, reagieren Apps ohne eigene Einstellungen nicht auf Gesten, Apps mit eigenen Einstellungen folgen diesen. **Im Vollbild** richtet sich nach der Einstellung der App; wählt die App „Globale Einstellung“, zählt danach die Gruppe.

Beim Löschen einer Gruppe werden auch ihre Gesten gelöscht, die eigenen Einstellungen der Apps bleiben erhalten. Enthält die Gruppe Gesten, wird zuvor nachgefragt und die betroffenen Apps werden aufgelistet. Das Löschen lässt sich rückgängig machen.

Beim ersten Speichern einer Konfiguration mit Gruppen wird die bisherige als `config.v2.bak.json` gesichert. Versionen bis 0.3.10 können eine Konfiguration mit Gruppen nicht lesen; führen Sie nach der Nutzung von Gruppen kein Downgrade durch. Müssen Sie zurück, löschen Sie zuerst die Gruppen und wechseln dann zurück, oder verwenden Sie diese Sicherung.

## Gesten in einer App deaktivieren

Wählen Sie die App in der Seitenleiste und schalten Sie **Gesten verwenden** aus. Das schaltet eigene Gesten, globale Gesten und Rand-Auslöser aus. Rechte, mittlere und seitliche Tasten werden normal durchgereicht. Die gespeicherten Bindungen bleiben; stellt **Gesten verwenden** sie wieder her, sobald Sie es wieder einschalten. Die Papierkorb-Schaltfläche **Diese App entfernen** oben rechts auf der App-Seite entfernt den app-spezifischen Bereich.

Um nur eine Taste der App zu überlassen, müssen Sie nicht alle Gesten ausschalten. Wählen Sie auf der App- oder Gruppenseite unter **Deaktivierte Maustasten** die rechte, die mittlere oder die seitlichen Tasten aus. Wenn Ihr CAD-Programm zum Beispiel mit der mittleren Maustaste die Ansicht dreht, deaktivieren Sie diese Taste; Gesten mit der rechten Maustaste funktionieren weiter. Eine deaktivierte Taste geht direkt an die App: Gesten, die mit ihr beginnen (globale, die der Gruppe und die der App selbst), und „Bildschirmrand + diese Taste“ werden nicht ausgelöst. Gesten, die mit einer anderen Taste beginnen, etwa rechts + Mitte, sind nicht betroffen. In einer Gruppe deaktivierte Tasten gelten für alle Apps der Gruppe und lassen sich auf der App-Seite nicht wieder aktivieren; Apps, bei denen **Auch globale Gesten verwenden** ausgeschaltet ist, sind nicht betroffen.

Das ist nützlich für Remotedesktop, virtuelle Maschinen, 3D-Modellierung, Design-Werkzeuge und Spiele-Editoren, die Rechts-/Mittelklick-Ziehen verwenden. Die Liste **Ausschalten empfohlen** der Auswahl zeigt bekannte Apps aus diesen Kategorien, die auf diesem Rechner erkannt wurden, und kann sie alle auf einmal ausschalten.

Unter Windows können Sie im Suchfeld der Auswahl auch einen Programmdateinamen wie `photoshop.exe` eingeben; mehrere Namen trennen Sie durch Kommas oder Leerzeichen, um sie alle auf einmal auszuschalten. Verglichen wird der Dateiname, Groß- und Kleinschreibung spielt keine Rolle, und der Installationsort ist egal.

Sie können einer Geste auch die Aktion **Gesten in dieser App deaktivieren** zuweisen: Zeichnen Sie sie in einer App, um dort die Gesten auszuschalten. Per Geste lassen sie sich in dieser App nicht wieder einschalten; öffnen Sie die Einstellungen und schalten Sie **Gesten verwenden** wieder ein.

## Vollbild und erster Start

Die Vollbild-Autopause ist standardmäßig aktiviert: Die Engine vermeidet den Start von Gesten und Rand-Auslösern, solange die App im Vordergrund als Vollbild erkannt wird. Das gilt für Vollbildspiele, Video und Präsentationen; es ist vom manuellen Pausenzustand getrennt. Unter Windows prüft die Erkennung ein randloses Fenster, das seinen Monitor bedeckt, und schließt Desktop-/Shell-Fenster aus. Der Mac gleicht das Fenster der Vordergrund-App mit den Bildschirmgrenzen ab. Eine App, die wie Vollbild aussieht, kann sich auf den beiden Plattformen daher unterschiedlich verhalten.

In den Einstellungen lässt sich „Gesten im Vollbild pausieren“ global ausschalten. Unter „Im Vollbild“ bietet jede App „Globale Einstellung“, „Aktiv lassen“ und „Gesten pausieren“; eine ausdrückliche App-Einstellung hat Vorrang. Für globale Gesten in Chrome im Vollbild: Chrome hinzufügen, die Übernahme globaler Gesten aktiviert lassen und „Aktiv lassen“ wählen. Eigene Gesten sind dafür nicht nötig. Manuelle Pause und App-Ausschlüsse gelten weiterhin.

Für ein Fenster-Spiel oder Remotedesktop fügen Sie eine explizite Ausnahme hinzu. Um überall zu pausieren, verwenden Sie den [Befehl in Taskleiste/Menüleiste oder das Pause-Kürzel](getting-started.md#pausieren).

Die Anleitung des ersten Starts zeigt erkannte Apps, die häufig eigenes Maus-Ziehen brauchen. Markierte Einträge werden beim Abschließen deaktiviert. Prüfen Sie sie, bevor Sie fortfahren. Die Mac-Grundkonfiguration enthält außerdem deaktivierte Bereiche für die auf diesem Rechner installierten empfohlenen Ausschluss-Apps (nicht installierte werden weggelassen); diese haben keine app-spezifischen Bindungen. Sie können Ausschlüsse später über die Seitenleiste ändern.

Weiter: [Gestenbibliothek](gesture-library.md), [Aktionen](actions.md), [Konfigurations-Backup](config.md), [Fehlerbehebung](troubleshooting.md).
