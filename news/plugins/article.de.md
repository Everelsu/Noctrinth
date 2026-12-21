---
title: Plugins, Designs und Quick CSS
summary: Noctrinth unterstützt jetzt CSS-Designs mit Live-Einstellungen, eigene Inhaltsquellen und isolierte Erweiterungen.
date: 2026-11-22T12:00:00+09:00
---

Unter **Einstellungen → Plugins** kannst du das Aussehen des Launchers ändern, Quellen zu **Entdecken** hinzufügen und Abläufe mit kleinen Erweiterungen automatisieren.

## Designs ohne JavaScript

Für ein Design genügen `plugin.json` und `theme.css`. Einstellungen der Typen `boolean`, `select`, `color`, `number` und `string` erscheinen automatisch auf der Plugin-Karte. Änderungen wirken sofort auf CSS-Variablen und `data-plugin-*`-Attribute.

Das erste offizielle Design im Katalog, **[Floating Bars](https://github.com/Everelsu/Noctrinth-Floating-Bars)**, trennt Titelleiste, Navigation und Seitenleiste in einzelne abgerundete Bereiche. Der Effekt, die Rundung und die Rahmenfarbe lassen sich ohne JavaScript einstellen.

Für kleine Anpassungen findest du **Quick CSS** ganz unten bei den installierten Plugins. Die Regeln gelten sofort für jedes Design.

## Erweiterungen und eigene Inhaltsquellen

Für Funktionen jenseits von CSS kann ein Plugin ein `entry`-Skript in einem isolierten **Web Worker** ausführen.

- **Oberfläche.** Füge Schaltflächen in der Seitenleiste, im Instanzkopf oder im Mod-Menü ein. Zeige Benachrichtigungen mit `noctrinth.notify` und Dialoge aus Launcher-Komponenten mit `noctrinth.ui.showModal` an.
- **Inhaltsquellen.** Ergänze Hangar, SpigotMC, PlanetMinecraft oder einen eigenen Spiegelserver neben Modrinth und CurseForge in der Quellenauswahl.
- **Instanz-API und Ereignisse.** Verwalte Instanzen und reagiere auf `instance:launch`, `instance:exit`, `instance:crash` und `download:complete`.

## Schutz bei Fehlern

- **Isolation.** Skripte haben keinen direkten Zugriff auf DOM oder Dateisystem. Sie kommunizieren über die Berechtigungen `domains`, `events`, `instances` und `ui` mit dem Launcher. Netzwerkanfragen werden gegen die Liste zugelassener Domains geprüft.
- **Integrität.** Vor der Installation prüft Noctrinth Archive aus dem offiziellen Katalog und weist beschädigte oder manipulierte Dateien zurück.
- **Abstürze.** Der Launcher begrenzt RPC-Aufrufe, deaktiviert abstürzende Plugins und zeigt den Fehler in den Einstellungen an. Zum Testen gibt es die **Plugin-Protokolle** und die Schaltfläche **Neu laden**.
- **Abgesicherter Modus.** Falls ein Design oder Quick CSS die Oberfläche blockiert, drücke **Strg+Umschalt+Alt+P** oder starte mit `--safe-mode`, um alle Plugins anzuhalten.

> Plugins stammen von Dritten. Noctrinth übernimmt keine Verantwortung für deren Sicherheit, Zuverlässigkeit, Datenverlust oder Schadcode. Installiere nur Plugins aus vertrauenswürdigen Quellen.

## Ausprobieren oder selbst entwickeln

- Der [Plugin-Katalog](../../../plugins/) bietet für jeden Eintrag eine direkte Installation über `noctrinth://plugin/install/<id>`.
- In der [Dokumentation](../../../docs/) findest du die Manifest-Referenz, eine Anleitung für CSS-Designs und SDK-Beispiele.
- Beginne mit der [Vorlage](https://github.com/Everelsu/Noctrinth-Plugin-Template) und sende einen Pull Request an [Noctrinth-Plugins](https://github.com/Everelsu/Noctrinth-Plugins).
