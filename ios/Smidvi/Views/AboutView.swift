// The page about the name, the smith and the app. The same text as web/static/settings/about.js.

import SwiftUI

struct AboutView: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dynamicTypeSize) private var type
    private var l: L10n { store.l10n }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 36) {
                Text(l.t("Smidvi betekent zoiets als: wij, de smeden.", "Smidvi means something like: we, the smiths."))
                    .font(.title3).foregroundStyle(SmidviPalette.ink)
                ForgeScene()
                    .frame(height: 260)
                    .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .padding(.top, -16)
                part(l.t("De naam", "The name")) {
                    words(l.t("Smiðr is Oudnoors voor smid, en ook voor een vakman die dingen maakt. Vi is wij in het Deens, Noors en Zweeds.", "Smiðr is Old Norse for a smith, and also for a craftsman who makes things. Vi is we in Danish, Norwegian and Swedish."))
                    words(l.t("In Zweedse plaatsnamen zoals Odensvi is -vi iets anders: daar was vroeger een heilige plaats.", "In Swedish place names such as Odensvi, -vi is something else: there used to be a sacred place."))
                    words(l.t("De twee woorden hebben we zelf aan elkaar gesmeed, dus je vindt Smidvi in geen woordenboek. Je zegt: smid-vie.", "We forged the two words together ourselves, so you will not find Smidvi in a dictionary. Say: smid-vee."))
                }
                part(l.t("Door jou gesmeed. Van jou.", "Forged by you. Run by you.")) {
                    pair(l.t("Een smid kan zijn eigen gereedschap maken.", "A smith can make their own tools."),
                         l.t("Jij bepaalt wie je agents zijn, wat ze mogen en welke AI erachter zit.", "You decide who your agents are, what they may do and which AI is behind them."))
                    pair(l.t("De smidse is van jou.", "The smithy is yours."),
                         l.t("Je gesprekken, bestanden, skills en routines staan op je eigen server. De AI die je koppelt, leest wel mee met wat je hem vraagt.", "Your chats, files, skills and routines are on your own server. The AI that you connect does read what you ask it."))
                    pair(l.t("Vi: je staat er niet alleen voor.", "Vi: you are not on your own."),
                         l.t("Jij werkt met een paar agents, elk met een eigen naam en taak.", "You work with a few agents, each with its own name and job."))
                    pair(l.t("Een rondtrekkende smid nam zijn kist mee.", "A travelling smith took the chest along."),
                         l.t("Smidvi werkt in de browser, als desktop-app en op je telefoon.", "Smidvi works in the browser, as a desktop app and on your phone."))
                    Divider()
                }
                part(l.t("Een smidskist van duizend jaar oud", "A smith’s chest, a thousand years old")) {
                    words(l.t("In oktober 1936 vond de boer Hugo Kraft op Gotland een eiken kist, op een veld dat voor het eerst werd geploegd. Er zat gereedschap in voor ijzer en voor hout. De eigenaar trok waarschijnlijk rond om dingen te maken en te repareren. De kist staat nu in het Historisch Museum in Stockholm.", "In October 1936 the farmer Hugo Kraft found an oak chest on Gotland, in a field that was being ploughed for the first time. It held tools for iron and for wood. Its owner probably travelled around to make and repair things. The chest is now in the Swedish History Museum in Stockholm."))
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: type.isAccessibilitySize ? 240 : 140), alignment: .topLeading)], alignment: .leading, spacing: 18) {
                        fact(l.t("Vindplaats", "Found at"), "Mästermyr, Gotland")
                        fact(l.t("Ouderdom", "Age"), l.t("rond het jaar 1000", "around the year 1000"))
                        fact(l.t("Kist", "Chest"), l.t("eikenhout, 90 bij 26 bij 24 cm", "oak, 90 by 26 by 24 cm"))
                        fact(l.t("Inhoud", "Contents"), l.t("ruim 200 stuks gereedschap en smeedwerk", "over 200 tools and forged pieces"))
                    }
                    .padding(18)
                    .background(SmidviPalette.wall, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .environment(\.colorScheme, .dark)
                }
                part(l.t("Het teken", "The mark")) {
                    SmidviIcon().frame(width: 112)
                    words(l.t("Onderaan staat het aambeeld, voor smiðr. De V van vi springt eruit omhoog, met de vonk van de slag ertussen.", "The anvil at the bottom stands for smiðr. The V of vi leaps up from it, with the spark of the blow in between."))
                    words(l.t("In de letters zit geen enkele liggende streep. Runen hadden die ook niet, want zo’n streep valt weg in de nerf van het hout.", "The letters have no level strokes. Runes had none either, because such a stroke gets lost in the grain of the wood."))
                }
                part(l.t("Bronnen en letters", "Sources and typefaces")) {
                    source("Wiktionary: smiðr", "https://en.wiktionary.org/wiki/smi%C3%B0r")
                    source("Wiktionary: vi", "https://en.wiktionary.org/wiki/vi")
                    source("Wikipedia: Vé", "https://en.wikipedia.org/wiki/V%C3%A9_(shrine)")
                    source("Wikipedia: Mästermyr chest", "https://en.wikipedia.org/wiki/M%C3%A4stermyr_chest")
                    source("Wikipedia: Runes", "https://en.wikipedia.org/wiki/Runes")
                    Text(l.t("Letters: Familjen Grotesk, met de SIL Open Font License.", "Typeface: Familjen Grotesk, under the SIL Open Font License."))
                        .font(.footnote).foregroundStyle(SmidviPalette.faint)
                }
            }
            .padding(.horizontal, 20).padding(.top, 8).padding(.bottom, 40)
            .frame(maxWidth: 680, alignment: .leading)
            .frame(maxWidth: .infinity)
        }
        .background(SmidviPalette.bg.ignoresSafeArea())
        .navigationTitle(l.t("Over Smidvi", "About Smidvi"))
    }

    private func part(_ title: String, @ViewBuilder _ content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(title).font(.display(24, relativeTo: .title2)).foregroundStyle(SmidviPalette.ink).accessibilityAddTraits(.isHeader)
            content()
        }
    }

    private func words(_ text: String) -> some View {
        Text(text).foregroundStyle(SmidviPalette.soft).lineSpacing(3).fixedSize(horizontal: false, vertical: true)
    }

    private func pair(_ smith: String, _ app: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Divider().padding(.bottom, 8)
            Text(smith).font(.display(17, relativeTo: .headline)).foregroundStyle(SmidviPalette.ink)
            words(app)
        }
        .accessibilityElement(children: .combine)
    }

    private func fact(_ name: String, _ value: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(name).font(.footnote).foregroundStyle(SmidviPalette.soft)
            Text(value).font(.display(18, relativeTo: .headline)).foregroundStyle(SmidviPalette.ink)
        }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private func source(_ name: String, _ address: String) -> some View {
        if let url = URL(string: address) { Link(name, destination: url).frame(minHeight: 44).foregroundStyle(SmidviPalette.accent) }
    }
}
