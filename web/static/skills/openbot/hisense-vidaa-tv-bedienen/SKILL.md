---
name: hisense-vidaa-tv-bedienen
description: "Bedien een moderne Hisense VIDAA 2.0-tv op het lokale netwerk via mTLS/MQTT (volledige bediening), UPnP (volume/mute) of DIAL (apps). Gebruik deze skill bij verzoeken om de tv uit te lezen, te koppelen of aan te sturen."
---

## Procedure

### 1. Kies het juiste protocol voor de taak
- **Volledige bediening of uitgebreide status** (knoppen/`sendkey`, HDMI-bronnen/`sourcelist`, apps/`applist`, aan/uit): gebruik **mTLS + MQTT** op TCP-poort `36669`.
- **Alleen volume of mute** (zonder authenticatie): gebruik **UPnP `RenderingControl`** op TCP-poort `18400`.
- **Alleen app-status uitlezen, starten of stoppen** (zonder authenticatie): gebruik **DIAL** op TCP-poorten `3366` en `3367`.
- **Alleen-lezen tv-info**: gebruik DIAL (`3366/TCP`, `/dd.xml`), UPnP (`18400/TCP`, `/MediaServer/rendererdevicedesc.xml`) of AirPlay 2 (`7000/TCP`, `/info`).

### 2. Controleer bereikbaarheid van de tv
- Controleer de bereikbaarheid via de lokale ARP-tabel of een TCP-verbinding naar een open poort (`3366`, `7000`, `18400` of `36669`).
- Gebruik geen ICMP-ping om te bepalen of de tv online is, want de tv blokkeert ICMP-verkeer stilzwijgend.

### 3. Verbind via mTLS/MQTT voor volledige bediening (`36669/TCP`)
- Gebruik het `CN=VidaaAppAndroidV01`-clientcertificaat (`vidaa_client.pem` en `vidaa_client.key`) en het opgeslagen `accesstoken` / `refreshtoken` dat je bij het koppelen in je eigen map hebt bewaard (`vidaa_tv/tokens.json`).
- Gebruik nooit oudere 2018-clientcertificaten (`CN=remoteclientmobile`), want moderne VIDAA 2.0-tv's weigeren die na de TLS-handshake met `CONNACK rc=5` (*Not authorized*).
- Verleng een verlopen sessie met het opgeslagen `refreshtoken` voordat je een nieuwe pincodekoppeling start.
- Als opnieuw koppelen met een 4-cijferige pincode op het scherm nodig is: houd de MQTT-verbinding open terwijl je op de code van de gebruiker wacht, want een nieuwe verbinding genereert een nieuwe code en maakt de vorige ongeldig.
- Als de verbinding wordt geweigerd of wegvalt: vraag de gebruiker eventueel de VIDAA-app op de telefoon af te sluiten, omdat de tv meestal maar één actieve remotesessie tegelijk toelaat.
- Sla privésleutels en `tokens.json` altijd op met bestandsrechten `0600` om de sessiegegevens te beschermen.

### 4. Navigeer door het instellingenmenu via mTLS/MQTT
- Open het instellingenmenu door herhaald `KEY_LEFT` te sturen naar de linker zijbalk en `Settings` te selecteren met `KEY_OK`; de tv-status verandert dan naar `remote_setting`.
- Gebruik geen `KEY_MENU` om het instellingenmenu te openen, want de tv opent het menu daarmee niet.
- Probeer beeld- of geluidsinstellingen niet rechtstreeks via MQTT uit te lezen of te schrijven, want de MQTT-broker blokkeert de topics voor `picturesetting` en `soundsetting` (`SUBACK 0x80`).
- Navigeer niet blind door menu's maar laat de gebruiker meekijken via een foto of beschrijving, want `screen_capture_supported` is `0` en de tv geeft de visuele menupositie niet terug.

### 5. Gebruik UPnP voor volume en mute (`18400/TCP`)
- Lees de apparaatbeschrijving via `http://<tv-ip>:18400/MediaServer/rendererdevicedesc.xml` en stuur SOAP-verzoeken naar `RenderingControl` (`GetVolume`, `SetVolume`, `GetMute`, `SetMute`).

### 6. Gebruik DIAL voor apps (`3366/TCP` en `3367/TCP`)
- Haal de app-URL op via `http://<tv-ip>:3366/dd.xml` en stuur HTTP-verzoeken naar poort `3367` voor ondersteunde apps (zoals `YouTube`, `Netflix`, `AmazonInstantVideo`).
- Stuur bij DIAL-verzoeken voor `YouTube` altijd een `Origin`-header mee, anders weigert de tv het verzoek.

## Verwacht resultaat en controle
- Voer geen actieve wijzigingen op de tv uit (volume aanpassen, knoppen sturen, bron wisselen of apps starten/stoppen) zonder expliciet verzoek van de gebruiker.
- Controleer na elke wijziging het effect door de actuele status terug te lezen (bijv. via `GetVolume`, `sourcelist`, `applist` of de DIAL-appstatus).
- Geef een beknopt overzicht van de uitgevoerde actie, de actuele tv-status en eventuele aangemaakte of gewijzigde bestanden, en licht technische termen kort toe.
