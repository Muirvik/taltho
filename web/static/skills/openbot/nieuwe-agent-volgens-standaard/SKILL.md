---
name: nieuwe-agent-volgens-standaard
description: "Maak een nieuwe agent met dezelfde regels, skills en werkwijze als de andere agents, of leg een nieuwe afspraak vast voor alle agents. Gebruik bij \"maak een nieuwe agent\", \"nieuwe agent aanmaken\" of \"maak dit standaard voor iedereen\"."
---

# Nieuwe agent volgens standaard

## A. Nieuwe agent maken

1. Haal naam, karakter en eventueel het programma en model uit het verzoek. Vraag alleen iets als de naam ontbreekt. Noemt iemand geen karakter, kies er een dat bij de naam past en meld die keuze. Kijk met `list_agents` of de agent al bestaat.
2. Kies het programma uit wat er is ingesteld en gebruik alleen modellen die het programma aanbiedt.
3. Maak de agent met `create_agent`. Zet het karakter in `instructions`. Wat voor alle agents geldt hoort daar niet in: dat staat in de standaard voor alle agents (Instellingen) en volgt de nieuwe agent vanzelf.
4. Laat geheugen, titels, threads en skills de standaard volgen, tenzij de persoon voor deze agent iets anders wil.
5. Test de agent met een vraag via `message_agent`: wie ben je, en wat doe je als iemand een nieuw onderwerp begint? Goed is de juiste naam, en zeggen dat hij een AI is.
6. Meld wat werkt, wat niet getest is en wat alleen de persoon kan doen, zoals inloggen of toegang verruimen.

## B. Nieuwe afspraak voor iedereen

1. Alleen als de persoon zegt dat iets voor alle agents geldt. Een correctie voor een agent hoort in de instructies van die agent.
2. Lees de standaardinstructies met `run_command` (`defaults.get`) en voeg de afspraak toe met `defaults.put`, zonder iets anders te wissen.
3. Controleer dat de afspraak er precies een keer staat en geen eigen instructies van een agent tegenspreekt.
4. Zet geen wachtwoorden, sleutels of andere geheimen in de standaard.
