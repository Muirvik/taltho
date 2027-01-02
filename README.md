# Smidvi

![A smithy at night with a glowing anvil, and the name Smidvi above it](docs/smidvi.svg)

**Forged by you. Run by you.**

Website: [smidvi.com](https://smidvi.com)

Your own team of AI agents, on your own computer. You make agents, give each one an AI (Claude, ChatGPT/Codex, Antigravity, Qwen or OpenCode) plus optional backup models for automatic failover, and talk to them in the browser, in the desktop app or on your phone. Main agents can have sub-agents on separate or cheaper models and steer them on subtasks. They can also work with files, run programs, keep a memory, use skills, follow routines and work together in groups.

Smidvi is written in Rust: one server program, a web app and a desktop app. Your chats and keys stay on the computer where you install it.

[Nederlands](#nederlands) | [English](#english)

---

## Nederlands

**Taal kiezen** kan bij het aanmelden en in Instellingen > Voorkeuren > Taal. Kies Nederlands, English, Deutsch, Français of Español en druk op Opslaan. De webapp bewaart je keuze in deze browser en op je account. Een bestaande lokale keuze gaat voor. Op iPhone en iPad kun je de taal ook op het apparaat kiezen. Bij Systeem volgt de app de taal van het apparaat. Je eigen tekst en die van je agents blijven staan zoals geschreven.

### Kies waar Smidvi draait

| | Linux-pc | Server | Windows 11 | macOS |
|---|---|---|---|---|
| Installeren | Eén opdracht | Eén opdracht | Installatieprogramma | DMG-app |
| Op deze computer gebruiken | ✓ | ✓ | ✓ | ✓ |
| Thuis op je telefoon en andere computers | ✓ | ✓ | ✓ | ✓ |
| Buitenshuis, met een eigen webadres | ✓ | ✓ | nee | nee |
| Elke AI afgeschermd in een eigen Docker-computer | ✓ | ✓ | nee | ✓ (met Docker) |

### Linux-pc of server

**Nieuwe installatie** · Open een terminal als de gebruiker die Smidvi gaat draaien. Plak deze regel en druk op Enter. Kies 1 voor Engels, 2 voor Nederlands, 3 voor Duits, 4 voor Frans of 5 voor Spaans. Voor installatie zonder vragen kun je `--lang nl` meegeven. Heb je Smidvi al? Gebruik dan `smidvi update`. Had je nog het oude commando `smidvi-server`? Stap eenmalig over met `curl -fsSL https://raw.githubusercontent.com/Muirvik/smidvi/main/install.sh | bash -s -- update` (of voer na `smidvi-server update` eenmalig `smidvi-server status` uit); daarna werkt `smidvi` in een nieuwe terminal.

```bash
curl -fsSL https://raw.githubusercontent.com/Muirvik/smidvi/main/install.sh | bash -s -- --fresh
```

Het script stelt een paar vragen (Enter kiest steeds het eerste antwoord):

1. **Waar?** Je eigen pc of een server.
2. **Rechten?** *Afgeschermd*: elke agent werkt in een eigen, afgesloten Docker-computer. *Volledig*: de agents werken rechtstreeks op je computer, met jouw bestanden en programma's.
   Met volledige rechten kun je alsnog elke agent een eigen computer geven en volledige rechten per agent aanzetten (Instellingen, Apparaten en veiligheid). Hiervoor zijn Docker, de computer-image en `smidvi boxes` nodig.
3. **Bereik?** Een eigen webadres (https gaat vanzelf), je thuisnetwerk, of achter een webserver die je al hebt.

Controleer je keuzes. Kies 1 om te stoppen of 2 om te installeren. Houd de startlink privé. Open die: je maakt de eigenaar aan, koppelt een AI en maakt je eerste agent.

Je hebt een 64-bit Linux-computer nodig (x86-64) met ongeveer 12 GB vrije ruimte. Docker wordt op jouw akkoord geïnstalleerd als het ontbreekt. Zolang er geen kant-en-klare download is, bouwt het script Smidvi zelf uit de broncode. Dat duurt vaak 5 tot 20 minuten.

Daarna beheer je Smidvi met `smidvi`:

```bash
smidvi status      # draait hij, en op welk adres
smidvi link        # de startlink opnieuw tonen
smidvi backup      # back-up maken (korte onderbreking)
smidvi update      # bijwerken, met een back-up vooraf
smidvi uninstall   # stoppen, gegevens bewaren of alles wissen
```

Bij **Instellingen > Updates** zie je de serverversie en na controle de beschikbare versie. De desktop-app controleert haar eigen versie apart. Op Linux toont `smidvi update` na het ophalen van het pakket de huidige en de nieuwe versie, vóór de server stopt. Een vraagteken betekent dat de oude versie onbekend is. Ontbreekt een geldige doelversie, dan stopt de update.

Kies bij verwijderen optie 3 en typ `WIS` om de installatiemap, interne back-ups en bijbehorende Docker-volumes te wissen. Na een eerdere verwijdering met behoud van gegevens kan dit ook vanuit de bronmap met `bash install.sh uninstall --erase-data`. Externe back-ups, het Linux-account en los geïnstalleerde software blijven staan.

De back-up bevat de servergegevens, inclusief de kluissleutel. Bewaar de kopie privé. Werkmappen van afgeschermde agents staan in afzonderlijke Docker-volumes en vallen buiten deze kopie.

### Windows 11 en macOS

- **Windows 11:** zie [Smidvi op Windows](docs/windows.md). Smidvi werkt daar rechtstreeks op je computer, met volledige rechten.
- **macOS:** zie [Smidvi op macOS](docs/macos.md) voor de Apple Silicon-app (`Smidvi-*-arm64.dmg`).

### Verbinden met je Smidvi

Ga in Smidvi naar **Instellingen > Apparaat koppelen** en maak een koppelcode. Die werkt één keer, tien minuten lang.

- **Telefoon:** scan de QR-code met de camera. Op een iPhone kun je de eigen Smidvi-app uit `ios/` gebruiken, of in Safari *Deel > Zet op beginscherm* kiezen.
- **Desktop-app (Linux, Windows en macOS):** kies *Ik heb al een adres* en plak de koppellink.
- **Andere browser:** open het adres, kies *Koppelcode gebruiken* en typ de code.

Je kunt ook gewoon inloggen met je naam en wachtwoord. Gekoppelde apparaten zie je in Instellingen, en je kunt ze daar weer afmelden.

### Sub-agents en reservemodellen (failover)

- **Sub-agents:** maak onder een hoofdagent een of meer sub-agents aan (elk met een eigen, eventueel goedkoper of sneller AI-model). De hoofdagent ziet zijn sub-agents automatisch en kan ze via `start_thread` aansturen voor deeltaken; het resultaat komt terug in het gesprek.
- **Reservemodellen:** stel per agent (en per sub-agent) een volgorde van maximaal 8 reservemodellen in (AI, account en model/denkniveau). Valt het hoofdmodel uit door een fout, limiet of storing voordat er uitvoer is, dan schakelt Smidvi automatisch over naar het volgende reservemodel.
- **Karakter:** geef elke agent bij *Agent aanpassen* een eigen stem. Kies een van de zeven startkarakters, waaronder Sparringpartner, of schrijf het zelf, en bepaal hoeveel humor, tegenspraak en meegroeien erbij hoort. Rechten en veiligheid veranderen er niet door.

Een eigen iPhone- en iPad-app staat in `ios/`, zie [Smidvi op iPhone en iPad](docs/ios.md). Wil je zelf een andere app verbinden, kijk dan bij [een eigen app verbinden](docs/app.md). Agents zijn ook bereikbaar via het [AG-UI-protocol](docs/ag-ui.md) (`POST /ag-ui`, HTTP en SSE, versie 1.0).

### Dicteren en voorlezen

Kies de microfoon in je chat en daarna **Dicteren**. TinyASR gebruikt de taal van Smidvi (Nederlands, Engels, Duits, Frans of Spaans). Spreek maximaal een minuut, stop de opname en controleer de tekst. Je zet de tekst zelf in je concept. Web en desktop hebben in een directe chat ook **Spraakgesprek**. Pas na toestemming verstuurt dat de herkende tekst naar je agent. Je kunt de praatknop vasthouden of handenvrij praten.

De opname blijft op je apparaat. Voorlezen gebruikt een lokale stem. Web en desktop hebben HTTPS of localhost en microfoontoegang nodig. Bij het eerste gebruik haalt de app het taalpakket op bij je eigen Smidvi-server. Op iPhone en iPad zit het al in de app.

### Pool van accounts

Koppel meerdere accounts van dezelfde dienst (bijvoorbeeld twee keer Codex) en kies bij een agent **pool: alle accounts**. De agent gebruikt dan steeds een vrij account. Is een limiet bereikt of valt een account uit, dan gaat het gesprek verder op het volgende. Je ziet per account hoeveel van de limiet is gebruikt. De verdeling, een pauze en alle agents tegelijk omzetten regel je bij **Instellingen > Aanbieders**. Lees de voorwaarden van je aanbieder: OpenAI verbiedt het delen van accounts en het omzeilen van limieten.

Een pool werkt voor Claude, Codex, Antigravity, OpenCode en Qwen. Een eigen ACP-programma regelt zijn aanmelding zelf; gebruik daar een reservemodel. Ga je terug naar 0.4.0, geef agents met een pool dan eerst een vast account of zet de back-up terug, want die versie kent geen pool.

### Werken met agents

- **Workflows:** laat agents na elkaar werken in één gesprek. Bij een stap kun je eerst om akkoord vragen.
- **Email:** koppel een postvak (IMAP en SMTP met een app-wachtwoord) om te lezen, te antwoorden en een bericht aan een agent te geven. Agents lezen niet vanzelf mee en kunnen niets versturen. Outlook en Microsoft 365 laten geen wachtwoord meer toe en werken hier niet.
- **Menu aanpassen** staat bij het potlood onderaan de zijbalk. Sleep een knop of gebruik de pijltjestoetsen op de greep. Verberg knoppen met de schakelaars. Aanwijzen of toetsenbordfocus toont uitleg. Op iPhone en iPad houd je een knop ingedrukt voor uitleg en kies je Bewaar na het aanpassen. De indeling volgt je eigenaarsaccount op deze server. Gesprekken blijft bereikbaar.
- **Planning, Dashboard, Marktplaats en Gebruik** staan in het menu, op het web en in de app.

### Rechten per agent en per lid

Kies bij **Agent aanpassen** een afgeschermde werkruimte en laat **Volledige rechten** uit. Stel daar de grenzen in. Open daarna **Leden**, kies iemand en vink de gewenste agents aan. Per gekozen agent kun je de toegang verder beperken.

- **Bijlagen** regelt nieuwe bestanden in beide richtingen in de chat. Bestaande bestanden blijven bewaard. In een groepschat moeten alle deelnemende agents bijlagen toestaan.
- **Internet** geeft de werkruimte externe netwerktoegang. Sommige AI-diensten werken zonder internet niet. Een apart ingestelde lokale modelkoppeling kan blijven werken.
- **Thuisnetwerk** vereist internet en toestemming bij zowel de agent als het lid. Laat dit voor gewone chats uit. Bij volledige rechten werken de netwerkbeperkingen van de afgeschermde werkruimte niet.

Elk lid heeft per afgeschermde agent een eigen werkruimte. Een afgeschermde agent mag een lid een bestand terugsturen in het eigen gesprek. De overige beheerfuncties van de eigenaar blijven afgeschermd. De verwerking van beeld, documenten en geluid hangt af van de gekozen AI en de software in de werkruimte. Werk server, werkruimtedienst en Docker-image samen bij.

### Veiligheid

- Met volledige rechten kan een agent alles wat jij op die computer kunt. Kies dat alleen als je dat wilt.
- Zet Smidvi niet zonder https op het open internet. Kies in het script een eigen webadres, dan wordt https geregeld.
- Binnen je thuisnetwerk is de verbinding niet versleuteld. Gebruik dat alleen in een netwerk dat je vertrouwt.

---

## English

**Choose a language** at sign-in or under Settings > Preferences > Language. Choose English, Nederlands, Deutsch, Français or Español and select Save. The web app stores the selection in this browser and on your account. An explicit local choice takes priority. You can also choose on iPhone and iPad. System follows the device language. Messages and agent content remain unchanged.

### Choose where Smidvi runs

| | Linux PC | Server | Windows 11 | macOS |
|---|---|---|---|---|
| Install | One command | One command | Installer | DMG app |
| Use it on this computer | ✓ | ✓ | ✓ | ✓ |
| At home, on your phone and other computers | ✓ | ✓ | ✓ | ✓ |
| Away from home, with your own web address | ✓ | ✓ | no | no |
| Each AI shielded in its own Docker computer | ✓ | ✓ | no | ✓ (with Docker) |

### Linux PC or server

**New installation** · Open a terminal as the user who will run Smidvi. Paste this line and press Enter. Choose 1 for English, 2 for Dutch, 3 for German, 4 for French or 5 for Spanish. For unattended installs, use `--lang en`, `nl`, `de`, `fr` or `es`. Already installed? Use `smidvi update`. Still on the old `smidvi-server` command? Switch once with `curl -fsSL https://raw.githubusercontent.com/Muirvik/smidvi/main/install.sh | bash -s -- update` (or run `smidvi-server status` once after `smidvi-server update`); afterwards `smidvi` works in a new terminal.

```bash
curl -fsSL https://raw.githubusercontent.com/Muirvik/smidvi/main/install.sh | bash -s -- --fresh
```

The script asks a few questions (Enter always picks the first answer):

1. **Where?** Your own PC or a server.
2. **Rights?** *Shielded*: each agent works in its own closed Docker computer. *Full*: the agents work directly on your computer, with your files and programs.
   With full rights you can still give each agent its own computer and turn on full rights per agent (Settings, Devices and security). This needs Docker, the computer image and `smidvi boxes`.
3. **Reach?** Your own web address (https is automatic), your home network, or behind a web server you already have.

Check your choices. Choose 1 to stop or 2 to install. Keep the setup link private. Open it to create the owner, connect an AI and make your first agent.

You need a 64-bit Linux computer (x86-64) with about 12 GB of free space. If Docker is missing, the script offers to install it. As long as there is no ready-made download, the script builds Smidvi from source, which often takes 5 to 20 minutes.

Afterwards you manage Smidvi with `smidvi`:

```bash
smidvi status      # is it running, and at which address
smidvi link        # show the start link again
smidvi backup      # make a back-up (brief interruption)
smidvi update      # update, with a back-up first
smidvi uninstall   # cancel, keep data or erase everything
```

**Settings > Updates** shows the server version and, after checking, the available release. The desktop app checks its own version separately. On Linux, `smidvi update` shows the installed and target versions after fetching the package, before stopping the server. A question mark means the installed version is unknown. An invalid or missing target version stops the update.

Choose option 3 and type `ERASE` to remove the installation folder, internal backups and associated Docker volumes. After a keep-data uninstall, run `bash install.sh uninstall --erase-data` from the source directory. External backups, the Linux account and independently installed software remain.

The backup includes server data and the vault key. Keep it private. Shielded agents have separate Docker volumes for their work folders. Back those up separately.

### Windows 11 and macOS

- **Windows 11:** see [Smidvi on Windows](docs/windows.md). There Smidvi works directly on your computer, with full rights.
- **macOS:** see [Smidvi on macOS](docs/macos.md) for the Apple Silicon app (`Smidvi-*-arm64.dmg`).

### Connect to your Smidvi

In Smidvi, go to **Settings > Pair a device** and make a pairing code. It works once, for ten minutes.

- **Phone:** scan the QR code with the camera. On an iPhone you can use the native Smidvi app in `ios/`, or choose *Share > Add to Home Screen* in Safari.
- **Desktop app (Linux, Windows and macOS):** choose *I have an address* and paste the pairing link.
- **Another browser:** open the address, choose *Use a pairing code* and type the code.

You can also sign in with your name and password. Settings lists the paired devices, and you can sign them out there.

### Sub-agents and backup models (failover)

- **Sub-agents:** create one or more sub-agents under a main agent, each with its own (optionally cheaper or faster) AI model. The main agent sees its sub-agents automatically and can steer them on subtasks via `start_thread`, receiving the result back in the chat.
- **Backup models:** configure an ordered list of up to 8 backup models (AI, account, model and effort) per agent or sub-agent. If the primary model fails before producing output due to an error, rate limit or outage, Smidvi automatically fails over to the next backup model.
- **Character:** give each agent a voice of its own under *Edit agent*. Pick one of seven starters, including Thinking partner, or write your own, and set how much humour, disagreement and growing along it has. It does not change permissions or safety.

A native iPhone and iPad app lives in `ios/`, see [Smidvi on iPhone and iPad](docs/ios.md). To connect an app of your own instead, see [connecting your own app](docs/app.md). Agents are also available over the [AG-UI protocol](docs/ag-ui.md) (`POST /ag-ui`, HTTP and SSE, version 1.0).

### Dictation and read-aloud

Open the chat microphone and choose **Dictate**. TinyASR follows the app language (English, Dutch, German, French or Spanish). Speak for up to a minute, stop and check the transcript before inserting it into your draft. Web and desktop also offer **Voice conversation** in direct chats. With consent, hold to talk or use hands-free mode to send recognised text to the agent.

Audio stays on your device. Read-aloud uses a local voice. Web and desktop require HTTPS or localhost and microphone permission. They load the selected language pack from your Smidvi server on first use. iPhone and iPad bundle the models.

### Pool of accounts

Connect more than one account of the same service (for example two for Codex) and choose **pool: all accounts** for an agent. The agent then always uses a free account. When a limit is reached or an account fails, the chat goes on with the next one. You can see how much of each limit is used. Set the order, pause an account or move all agents at once under **Settings > Providers**. Read the terms of your provider: OpenAI does not allow sharing accounts or getting around limits.

A pool works for Claude, Codex, Antigravity, OpenCode and Qwen. Your own ACP program does its own sign-in; use a backup model there. Before going back to 0.4.0, give agents with a pool a fixed account or restore the backup, because that version has no pools.

### Work with agents

- **Workflows:** let agents work one after the other in one chat. A step can ask for your approval first.
- **Email:** connect a mailbox (IMAP and SMTP with an app password) to read, to answer and to hand a message to an agent. Agents do not read along and cannot send anything. Outlook and Microsoft 365 no longer accept a password and do not work here.
- **Arrange the menu** using the pencil at the foot of the sidebar. Drag a button or focus its handle and use the arrow keys. Use the switches to hide buttons. Hover or focus to see details. On iPhone and iPad, press and hold for details and tap Save after editing. Your layout follows your owner account on this server. Chats stays available.
- **Schedule, Dashboard, Marketplace and Usage** are in the menu, on the web and in the app.

### Permissions for each agent and member

In **Edit agent**, keep **Full rights** off and choose what the isolated workspace can do. Under **Members**, select a person and enable the agents they may use. Each selected agent has its own switches for that member.

- **Attachments** controls new files in both directions. Existing files are kept. Every agent in a group chat must allow attachments.
- **Internet** gives the workspace external network access. Some providers need this to answer. A separately configured local model connection can still work.
- **Local network** requires internet plus permission for both the agent and the member. Leave this off for ordinary chats. Workspace network restrictions do not apply to agents running with full rights.

Each member gets a separate workspace for each isolated agent. The agent can return files to that member in the same chat. Owner management tools stay private. Media and document support depends on the provider and software in the workspace. Update the server, workspace service and Docker image together.

### Safety

- With full rights an agent can do everything you can do on that computer. Choose that only if you want it.
- Do not put Smidvi on the open internet without https. Choose your own web address in the script and https is taken care of.
- Inside your home network the connection is not encrypted. Use it only in a network you trust.

---

## Build it yourself

For interface changes, follow [the translation guide](locales/README.md). Run `python3 locales/check.py` before packaging. The check uses the Python 3 standard library.

You need Docker, or Rust with the `wasm32-unknown-unknown` target, `wasm-bindgen-cli` 0.2.131 and `binaryen`.

```bash
cargo build --release -p smidvi      # the server
web/build.sh                        # the web app, in web/dist
cargo test                          # tests of the shared code and the server
node test/all.mjs target/release/smidvi   # the real server with a fake AI
target/release/smidvi check smidvi.toml    # validate the container configuration
```

The supplied `smidvi.toml` is for containers. It uses `/data` and `/srv/web` and listens on all interfaces. For a local installation, run `bash install.sh` and choose **Only on this computer**. Use `smidvi link` to see the one-time setup link. A manually configured server stores the code in `setup-code` in its data directory.

The desktop app is a separate crate in `desktop`. On Arch and CachyOS, name the source folder `smidvi`, copy `packaging/PKGBUILD` to the folder that holds it and run `makepkg -s` there. For Windows use `packaging/windows/build.sh`, and for macOS use `packaging/macos/build.sh`.

## License

[MIT](LICENSE)

## Speech assets

The shared files in [TinyASR](ios/Smidvi/TinyASR/) add about 139 MB to the server and app packages. The [runtime](https://github.com/dkaraush/tinyasr) and [Telegram Messenger models](https://huggingface.co/TelegramMessenger/TinyASR) are distributed under Apache 2.0. Silero VAD uses the MIT licence. See the bundled notices and licences. Build from the complete source tree. Run `sh packaging/check-speech.sh` after building the web app.

## Ready-made agents

The marketplace has 13 ready agents with instructions, skills and paused routines, taken from
the agent catalog of [Hermes Agent](https://github.com/NousResearch/hermes-agent) (MIT; some by
Damon Gardenhire, MIT). Their licence texts are in `web/static/agent-library.json`, which
`packaging/agent-library.py` builds from one fixed commit.

