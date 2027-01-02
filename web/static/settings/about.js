// The page about the name, the smith and the app. Facts come from the sources at the bottom of it.
import {t,el,div,note} from './ui.js';

const out=(name,href)=>el('a',{href,target:'_blank',rel:'noopener noreferrer'},name);
const part=(title,...items)=>el('section',{class:'about-part'},el('h2',{},title),...items);
const fact=(value,name)=>div('about-fact',el('dt',{},name),el('dd',{},value));
const pair=(smith,app)=>el('li',{},el('p',{},smith),el('p',{},app));
const paint=(name,cls)=>el('li',{class:cls},el('i',{}),name);

export function about(){
  const scene=window.__smidviScene?.();
  const word=div('about-word');
  word.setAttribute('role','img');word.setAttribute('aria-label','Smidvi');
  return [
    el('p',{class:'lead about-lead'},t('Smidvi betekent zoiets als: wij, de smeden.','Smidvi means something like: we, the smiths.')),
    div('about-scene',scene,word),
    part(t('De naam','The name'),
      el('p',{},t('Smiðr is Oudnoors voor smid, en ook voor een vakman die dingen maakt. Vi is wij in het Deens, Noors en Zweeds.','Smiðr is Old Norse for a smith, and also for a craftsman who makes things. Vi is we in Danish, Norwegian and Swedish.')),
      el('p',{},t('In Zweedse plaatsnamen zoals Odensvi is -vi iets anders: daar was vroeger een heilige plaats.','In Swedish place names such as Odensvi, -vi is something else: there used to be a sacred place.')),
      el('p',{},t('De twee woorden hebben we zelf aan elkaar gesmeed, dus je vindt Smidvi in geen woordenboek. Je zegt: smid-vie.','We forged the two words together ourselves, so you will not find Smidvi in a dictionary. Say: smid-vee.'))),
    part(t('Door jou gesmeed. Van jou.','Forged by you. Run by you.'),
      el('ul',{class:'about-pairs'},
        pair(t('Een smid kan zijn eigen gereedschap maken.','A smith can make their own tools.'),t('Jij bepaalt wie je agents zijn, wat ze mogen en welke AI erachter zit.','You decide who your agents are, what they may do and which AI is behind them.')),
        pair(t('De smidse is van jou.','The smithy is yours.'),t('Je gesprekken, bestanden, skills en routines staan op je eigen server. De AI die je koppelt, leest wel mee met wat je hem vraagt.','Your chats, files, skills and routines are on your own server. The AI that you connect does read what you ask it.')),
        pair(t('Vi: je staat er niet alleen voor.','Vi: you are not on your own.'),t('Jij werkt met een paar agents, elk met een eigen naam en taak.','You work with a few agents, each with its own name and job.')),
        pair(t('Een rondtrekkende smid nam zijn kist mee.','A travelling smith took the chest along.'),t('Smidvi werkt in de browser, als desktop-app en op je telefoon.','Smidvi works in the browser, as a desktop app and on your phone.')))),
    part(t('Een smidskist van duizend jaar oud','A smith’s chest, a thousand years old'),
      el('p',{},t('In oktober 1936 vond de boer Hugo Kraft op Gotland een eiken kist, op een veld dat voor het eerst werd geploegd. Er zat gereedschap in voor ijzer en voor hout. De eigenaar trok waarschijnlijk rond om dingen te maken en te repareren. De kist staat nu in het Historisch Museum in Stockholm.','In October 1936 the farmer Hugo Kraft found an oak chest on Gotland, in a field that was being ploughed for the first time. It held tools for iron and for wood. Its owner probably travelled around to make and repair things. The chest is now in the Swedish History Museum in Stockholm.')),
      el('dl',{class:'about-facts'},
        fact('Mästermyr, Gotland',t('Vindplaats','Found at')),
        fact(t('rond het jaar 1000','around the year 1000'),t('Ouderdom','Age')),
        fact(t('eikenhout, 90 bij 26 bij 24 cm','oak, 90 by 26 by 24 cm'),t('Kist','Chest')),
        fact(t('ruim 200 stuks gereedschap en smeedwerk','over 200 tools and forged pieces'),t('Inhoud','Contents')))),
    part(t('Het teken','The mark'),
      div('about-mark',el('img',{class:'about-sign',src:'/icon.svg',alt:'',width:176,height:176}),
        div('about-text',
          el('p',{},t('Onderaan staat het aambeeld, voor smiðr. De V van vi springt eruit omhoog, met de vonk van de slag ertussen.','The anvil at the bottom stands for smiðr. The V of vi leaps up from it, with the spark of the blow in between.')),
          el('p',{},t('In de letters zit geen enkele liggende streep. Runen hadden die ook niet, want zo’n streep valt weg in de nerf van het hout.','The letters have no level strokes. Runes had none either, because such a stroke gets lost in the grain of the wood.')))),
      el('ul',{class:'about-paints'},paint(t('Roet','Soot'),'soot'),paint(t('Koper','Copper'),'copper'),paint(t('Linnen','Linen'),'linen'),paint(t('Noorderlicht','Northern lights'),'north'))),
    part(t('Bronnen en letters','Sources and typefaces'),
      el('p',{class:'about-sources'},out('Wiktionary: smiðr','https://en.wiktionary.org/wiki/smi%C3%B0r'),out('Wiktionary: vi','https://en.wiktionary.org/wiki/vi'),out('Wikipedia: Vé','https://en.wikipedia.org/wiki/V%C3%A9_(shrine)'),out('Wikipedia: Mästermyr chest','https://en.wikipedia.org/wiki/M%C3%A4stermyr_chest'),out('Wikipedia: Runes','https://en.wikipedia.org/wiki/Runes')),
      note(t('Letters: Familjen Grotesk, Inter en Geist Mono, met de SIL Open Font License.','Typefaces: Familjen Grotesk, Inter and Geist Mono, under the SIL Open Font License.'))),
  ];
}
