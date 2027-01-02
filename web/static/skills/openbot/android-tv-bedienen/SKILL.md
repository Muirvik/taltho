---
name: android-tv-bedienen
description: "Bedien Android TV / Google TV-apparaten via het Android TV Remote v2-protocol en ADB over netwerk. Gebruik deze skill wanneer je menu's moet openen, knoppen moet sturen of systeem- en beeldinstellingen op een Android TV-box wilt uitlezen of aanpassen."
---

# Android TV bedienen

## Procedure

### 1. Verbinden en bedienen via Android TV Remote v2
- Koppel met het Android TV-apparaat via het Android TV Remote v2-protocol en sla het bedieningsscript herbruikbaar op.
- Gebruik altijd het **standaard feature-masker** bij het opzetten van de verbinding, zodat het apparaat de actieve app-naam (zoals `com.android.tv.settings`) live terugmeldt.
- Verstuur elke toetsaanslag als een volledige indruk- en loslaatpuls (**`START_LONG`** gevolgd door **`END_LONG`**). Gebruik geen `SHORT`-pulsen, omdat Android TV 14 korte pulsen negeert voor systeemknoppen zoals `KEYCODE_SETTINGS`.
- Controleer na een toetsaanslag of de gerapporteerde actieve app-naam daadwerkelijk is gewijzigd.
- Vraag de gebruiker om een snelle foto van het scherm wanneer je specifieke menu-items of posities moet zien, omdat het remote-protocol alleen de actieve app-naam en geen schermbeeld terugstuurt.

### 2. Overschakelen naar ADB over netwerk (poort 5555)
- Zodra de gebruiker ontwikkelaarsopties (*USB/Wireless debugging*) op het apparaat heeft aangezet, installeer indien nodig lokaal `adb` en maak verbinding via poort `5555` (`adb connect <ip>:5555`).
- Wacht na de eerste verbindingspoging tot de gebruiker op de tv de melding **"Allow USB debugging?"** (bij voorkeur met *Always allow from this computer*) heeft bevestigd, omdat ADB-commando's anders ongeautoriseerd blijven.
- Lees na autorisatie instellingen rechtstreeks uit via ADB en pas ze direct aan (bijvoorbeeld HDR/Dolby Vision-instellingen zoals `hdr_conversion_mode=1` voor `HDR_CONVERSION_PASSTHROUGH` in plaats van geforceerde conversie).
- Ruim tijdelijke bestanden (zoals eenmalige koppelbestanden of UI-dumps) direct na gebruik weer op.
- Zet het apparaat na het aanpassen van instellingen indien gewenst terug op het startscherm.

## Resultaat en controle
- Rapporteer kort, direct en evidence-first in het Nederlands: benoem wat de oorzaak of huidige waarde was, wat je hebt aangepast en wat de nieuwe live uitgelezen waarde is.
- Geef expliciet aan wat je **wel** live hebt kunnen verifiëren (zoals de actieve app-naam of de ADB-instellingswaarde) en wat **niet** te controleren is zonder schermbeeld (zoals het fysieke beeld op de tv).
- Leg technische termen (zoals ADB, feature-masker of passthrough) kort in één zin uit wanneer je ze introduceert.
- Vraag de gebruiker bij zichtbare wijzigingen (zoals beeldinstellingen) om te bevestigen of het resultaat op het tv-scherm klopt.
