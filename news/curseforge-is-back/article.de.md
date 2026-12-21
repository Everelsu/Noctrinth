---
title: CurseForge ist zurück
summary: Mit Version 0.21.10 kommt die in 0.17.3 entfernte CurseForge-Integration zurück. Wir haben sie von Grund auf neu geschrieben.
date: 2026-10-21T12:00:00+09:00
---

In [0.17.3](https://github.com/Everelsu/Noctrinth/releases/tag/noctrinth-v0.17.3) haben wir die Suche, Installation, Projektseiten und Mod-Erkennung für CurseForge entfernt. Nur der Import aus anderen Launchern blieb erhalten. Ab 0.21.10 stehen diese Funktionen wieder zur Verfügung. Die neue Integration baut auf den bestehenden Funktionen des Launchers auf.

## So funktioniert es

Unter „Entdecken“ wechselst du über den Ergebnissen zwischen **Modrinth und CurseForge**. CurseForge hat eigene Kategorien und Filter. Jede Projektseite enthält eine Beschreibung, Versionen mit eigenen Änderungslisten, eine Galerie und einen Stern für die Favoriten.

Mods, Ressourcenpakete, Shader und Modpacks installierst du im selben Fenster wie bei Modrinth. Der Launcher zeigt passende Instanzen, warnt vor inkompatiblen Versionen und prüft Abhängigkeiten. Bei Modpacks wählt er gleich die richtige Spielversion und den Loader aus. Du kannst den Fortschritt verfolgen und die Installation abbrechen.

## Was sich geändert hat

- **Installation.** Früher erschien der Fehler „Unknown instance“, Filter für Version und Loader gingen verloren und die Suche versagte auf späteren Seiten. Updates löschten die alte Datei vor dem Download der neuen. Jetzt nutzt CurseForge dieselben Dialoge und Prüfungen wie Modrinth.
- **Erkennung.** Seit 0.17.3 blieben manuell hinzugefügte und importierte Mods namenlos. Jetzt erkennt der Launcher sie am Fingerabdruck der Datei und zeigt Name, Symbol, Autor und Projektlink an.
- **Updates.** Wie die CurseForge-App prüft der Launcher die gesamte Instanz mit einer Anfrage. Zuvor prüfte er jede Mod einzeln. Update-Hinweise, „Alle aktualisieren“ und Versionswechsel mit Änderungslisten funktionieren wie bei Modrinth.
- **Einstellungen.** Der Schalter aus den Anzeigeeinstellungen hat einen eigenen Bereich bekommen. Dort kannst du die Integration abschalten, den Startkatalog wählen und die Dateierkennung, die Suche in anderen Launchern und die Update-Kanäle festlegen. Zur Auswahl stehen stabile Versionen, zusätzlich Betas oder alle Versionen.

Der Launcher speichert Antworten von CurseForge zwischen. Die Dateiliste lädt erst beim Öffnen der Versionen. Projektdaten lädt er nur vorab, wenn der Mauszeiger auf einer Karte verweilt.

## Weitere Änderungen

- Mit der Übernahme von Modrinth 0.21.10 sind die Einstellungen in Anzeige, Konto, Instanzvorgaben und System gegliedert. Mods lassen sich bei laufendem Spiel installieren und deaktivieren.
- Unter Dateien erscheinen Symbole, Namen, Versionen und Autoren von Mods, Ressourcenpaketen und Shadern. Screenshots haben eine erste Vorschau.
- In den leeren Protokollen sitzt jetzt eine Nachteule anstelle des Modrinth-Froschs. Vielleicht zeichne ich sie noch einmal neu.

Alle weiteren Änderungen stehen in den [Versionshinweisen zu 0.21.10](../../../changelog/#v0.21.10). Probleme mit CurseForge kannst du [auf GitHub melden](https://github.com/Everelsu/Noctrinth/issues).
