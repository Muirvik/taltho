import {t,el,div,note,actions,link} from './ui.js';

function card(title,text,...links){
  return el('article',{class:'set-guide-card'},el('h3',{},title),el('p',{},text),links.length?actions(...links):null);
}
function guideLink(label,href){return link(label,href);}
function step(n,title,text,...links){
  return el('li',{class:'set-guide-step'},
    div('set-guide-step-body',el('b',{},el('span',{class:'sr-only'},t('Stap {0}: ','Step {0}: ').replace('{0}',()=>n)),title),el('p',{},text)),
    links.length?div('set-guide-step-act',...links):null);
}
function guideSection(title,...items){
  return el('section',{class:'set-guide-section'},el('h2',{},title),...items);
}

// Explains the main parts and settings in plain language, including the first steps after connecting an AI.
export function guide(c){
  const steps=el('ol',{class:'set-guide-steps'},
    step(
      1,
      t('Koppel je AI','Connect your AI'),
      t('Voeg je Claude-, Codex- of andere account toe bij AI-accounts. Een AI-account is de login; een agent is de assistent die je ermee maakt.','Add your Claude, Codex or other account under AI accounts. An AI account is the login; an agent is the assistant you make with it.'),
      guideLink(t('AI-accounts openen','Open AI accounts'),'/accounts')),
    step(
      2,
      t('Maak een agent','Make an agent'),
      t('Kies een naam, rol en AI. Daarna open je een directe chat en kun je meteen beginnen.','Choose a name, role and AI. Then open a direct chat and start right away.'),
      guideLink(t('Nieuwe agent','New agent'),'/agent/new')),
    step(
      3,
      t('Stel je voorkeuren in','Set your preferences'),
      t('Kies taal, thema, meldingen en sneltoetsen. Bij elke instelling staat of hij voor deze browser, je account of de server geldt.','Choose language, theme, notifications and shortcuts. Each option says whether it applies to this browser, your account or the server.'),
      c.navlink('preferences',t('Voorkeuren','Preferences'))),
    step(
      4,
      t('Organiseer je werk','Organise your work'),
      t('Gebruik kanalen voor groepsgesprekken, threads voor losse onderwerpen, skills voor vaste werkwijzen en routines voor terugkerende taken.','Use channels for group conversations, threads for separate topics, skills for reusable ways of working and routines for recurring jobs.'),
      guideLink(t('Skills openen','Open skills'),'/skills'))
  );
  return [
    el('p',{class:'lead'},t('Welkom bij Smidvi. Deze pagina legt uit waarvoor de belangrijkste onderdelen en instellingen dienen, zodat je gericht kunt instellen wat je nodig hebt.','Welcome to Smidvi. This page explains what the main parts and settings are for, so you can set up what you need with confidence.')),
    guideSection(t('In vier stappen aan de slag','Get started in four steps'),steps),
    guideSection(t('Gesprekken: agents, kanalen en threads','Conversations: agents, channels and threads'),
      div('set-guide-grid',
        card(t('Agent','Agent'),t('Een agent is je AI-assistent met een eigen naam, rol, instructies en AI-account. Je opent een directe chat vanaf Agents links.','An agent is your AI assistant with its own name, role, instructions and AI account. Open a direct chat from Agents on the left.')),
        card('Thread',t('Een thread is een zijgesprek bij een agent voor één onderwerp of taak. Open hem met het threadpictogram in een directe chat. Je kunt een thread archiveren zonder het hoofdgesprek te verliezen.','A thread is a side conversation with an agent for one topic or task. Open it with the thread icon in a direct chat. Archive a thread without losing the main conversation.')),
        card(t('Kanaal','Channel'),t('Een kanaal is een groepsgesprek waarin jij en meerdere agents samenwerken. Maak een kanaal met de plus bij Kanalen en kies de deelnemers.','A channel is a group conversation where you and several agents work together. Make a channel with the plus next to Channels and choose its members.'),guideLink(t('Nieuw kanaal','New channel'),'/room/new')),
        card(t('Archiveren','Archive'),t('Oude threads staan onder Archief. Terugzetten kan altijd; wissen kan alleen na bevestiging.','Old threads live under Archive. You can always bring one back; deleting asks for confirmation.'))
      )
    ),
    guideSection(t('Werkwijze en geheugen: skills, routines en memory','Ways of working: skills, routines and memory'),
      div('set-guide-grid',
        card(t('Skills','Skills'),t('Een skill is een vaste werkwijze of checklist die een agent kan raadplegen. Je bepaalt per skill welke agents hem zien. Toevoegen bewaart alleen tekst en voert niets uit.','A skill is a reusable way of working or checklist an agent can consult. You choose which agents see each skill. Adding one only saves text; nothing is run.'),guideLink(t('Skills beheren','Manage skills'),'/skills')),
        card(t('Routines','Routines'),t('Een routine laat een agent op een vaste tijd of via een aanroep een taak uitvoeren. Je beheert ze onder Routines en kunt resultaten als melding ontvangen.','A routine lets an agent run a task at a set time or when called. Manage them under Routines and receive results as notifications.'),guideLink(t('Routines openen','Open routines'),'/routines')),
        card(t('Geheugen','Memory'),t('Hier staan feiten en voorkeuren die agents over chats heen onthouden. Een geheugencontrole geeft de agent een opdracht om te ordenen; de server wist zelf niets.','Here are facts and preferences agents remember across chats. A memory review asks the agent to tidy them; the server does not delete anything itself.'),guideLink(t('Geheugen openen','Open memory'),'/memory')),
        card(t('Kluis','Vault'),t('Bewaar wachtwoorden, sleutels en codes versleuteld in de Kluis. Agents gebruiken alleen verwijzingen, nooit de ruwe waarde. Een eenmalige code is alleen voor jou zichtbaar.','Store passwords, keys and codes encrypted in the Vault. Agents use references, never the raw value. A one-time code is visible only to you.'),guideLink(t('Kluis openen','Open vault'),'/vault'))
      )
    ),
    guideSection(t('Bestanden, SSH en samenwerking','Files, SSH and collaboration'),
      div('set-guide-grid',
        card(t('Bestanden','Files'),t('Upload bestanden en bekijk wat in chats en uploads staat. Bijlagen horen bij een gesprek; de opslagpagina laat zien hoeveel ruimte alles gebruikt.','Upload files and see what is in chats and uploads. Attachments belong to a conversation; the Storage page shows how much space everything uses.'),guideLink(t('Bestanden openen','Open files'),'/files')),
        card('SSH',t('Bewaar servers waarmee agents mogen verbinden. Test de verbinding voordat je een agent toegang geeft.','Keep servers that agents may connect to. Test the connection before granting an agent access.'),guideLink('SSH','/ssh')),
        card(t('Leden en rollen','Members and roles'),t('Nodig anderen uit en geef per agent toegang. Een viewer leest alleen mee; een member kan chatten binnen de toegestane agents. De eigenaar beheert alles.','Invite others and grant access per agent. A viewer only reads; a member can chat within allowed agents. The owner manages everything.')),
        card('MCP',t('MCP-toegang bepaalt welke extra tools en bronnen een agent via MCP mag gebruiken.','MCP access controls which extra tools and sources an agent may use through MCP.'))
      )
    ),
    guideSection(t('Belangrijke instellingen','Important settings'),
      div('set-guide-grid',
        card(t('Voorkeuren','Preferences'),t('Taal, thema, tekstgrootte, meldingen, aanwezigheid en live spraak. Deze keuzes gelden op dit apparaat of voor je account, zoals bij het onderdeel staat.','Language, theme, text size, notifications, presence and live voice. These choices apply to this device or your account, as stated on each option.'),c.navlink('preferences',t('Voorkeuren openen','Open preferences'))),
        card(t('Agents en standaarden','Agents and defaults'),t('Model en inspanning, tijdzone, gedrag en stemmen. Threads tegelijk is het maximale aantal taken op de server; 0 kiest automatisch. Parallel per agent bepaalt hoeveel taken één agent tegelijk doet; meer taken gebruiken meer geheugen.','Model and effort, time zone, behaviour and voices. Concurrent threads is the maximum number of jobs on the server; 0 picks automatically. Parallel per agent is how many jobs one agent may run at once; more jobs use more memory.'),c.navlink('defaults',t('Agentstandaarden openen','Open agent defaults'))),
        card(t('AI-aanbieders','AI providers'),t('Kies het standaardmodel, laat lokale modellen zoeken op adressen die alleen op deze computer bereikbaar zijn en beheer zelf toegevoegde AI-programma’s.','Choose the default model, discover local models on addresses reachable only from this computer and manage custom AI programs.'),c.navlink('providers',t('Aanbieders openen','Open providers'))),
        card(t('Persoonlijkheid, sites en browsers','Personality, sites and browsers'),t('Stel de persoonlijkheid en standaardtekst van agents in, kies welke websites agents in hun instructies krijgen en beheer aparte browserprofielen voor websitebezoek.','Set agent personality and default instructions, choose which websites agents receive in their instructions and manage separate browser profiles for website visits.'),c.navlink('personality',t('Persoonlijkheid openen','Open personality')),c.navlink('sites',t('Sites openen','Open sites'))),
        card(t('Beveiliging','Security'),t('Bekijk en beheer apparaten, wijzig je wachtwoord, koppel je telefoon, stel pushmeldingen in en bekijk systeemrechten.','Review and manage devices, change your password, pair your phone, set up push notifications and check system rights.'),c.navlink('device',t('Apparaten en beveiliging openen','Open devices and security'))),
        card(t('Opslag en onderhoud','Storage and maintenance'),t('Bekijk hoeveel ruimte gegevens innemen, stel opruimbeleid in, bekijk het auditlog, controleer updates en beheer import, overdracht en experimentele opties.','See how much space data uses, set retention rules, review the audit log, check updates and manage import, transfer and experimental options.'),c.navlink('storage',t('Opslag openen','Open storage'))),
        card(t('Samenwerking en toegang','Collaboration and access'),t('Beheer leden, rollen, uitnodigingen, MCP-toegang en audit. Leden zien alleen de agents en gesprekken die je toewijst.','Manage members, roles, invitations, MCP access and audit. Members only see the agents and conversations you grant.'),c.navlink('members',t('Leden openen','Open members')))
      )
    ),
    actions(link(t('Over Smidvi','About Smidvi'),'/about')),
    note(t('Alle keuzes zijn meteen van toepassing na opslaan, tenzij er een herstart of nieuwe taak nodig is. Je kunt deze uitleg later terugvinden bij Instellingen, Aan de slag.','Choices apply after saving unless a restart or new job is needed. You can find this guide again under Settings, Getting started.'))
  ];
}
