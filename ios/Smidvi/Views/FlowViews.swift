// Workflows and the marketplace, matching web/static/settings/flows.js.

import SwiftUI

/// Ready examples. The owner chooses the agents before anything is saved.
struct FlowExample: Identifiable {
    struct Step { let who: Int; let prompt: String; var ask = false }
    let name: String
    let about: String
    let steps: [Step]
    var id: String { name }

    static func all(_ l: L10n) -> [FlowExample] {
        [
            FlowExample(name: l.t("Schrijven en nakijken", "Write and review"), about: l.t("De eerste schrijft, de tweede controleert, de eerste verbetert.", "One writes, another checks, the first improves."), steps: [
                Step(who: 0, prompt: l.t("Schrijf een eerste versie op basis van de opdracht.", "Write a first version based on the request.")),
                Step(who: 1, prompt: l.t("Controleer de tekst op fouten, gaten en onduidelijkheden. Geef een korte lijst.", "Check the text for mistakes, gaps and unclear parts. Give a short list.")),
                Step(who: 0, prompt: l.t("Verwerk de opmerkingen en geef de definitieve versie.", "Process the remarks and give the final version."), ask: true)
            ]),
            FlowExample(name: l.t("Uitzoeken en samenvatten", "Research and summarise"), about: l.t("Zoekt bronnen, controleert ze en maakt een samenvatting.", "Finds sources, checks them and makes a summary."), steps: [
                Step(who: 0, prompt: l.t("Zoek betrouwbare bronnen over de opdracht en noteer de feiten met hun bron.", "Find reliable sources about the request and write down the facts with their source.")),
                Step(who: 1, prompt: l.t("Controleer of de bronnen de feiten ondersteunen. Streep weg wat niet klopt.", "Check that the sources support the facts. Drop what is wrong.")),
                Step(who: 0, prompt: l.t("Maak een samenvatting van één pagina met de conclusie bovenaan.", "Make a one page summary with the conclusion first."))
            ]),
            FlowExample(name: l.t("Bouwen met akkoord", "Build with approval"), about: l.t("Maakt een plan, wacht op jou, bouwt en test.", "Makes a plan, waits for you, builds and tests."), steps: [
                Step(who: 0, prompt: l.t("Maak een kort plan voor de opdracht, met risico’s. Voer nog niets uit.", "Make a short plan for the request, with risks. Do not carry out anything yet.")),
                Step(who: 0, prompt: l.t("Voer het plan uit.", "Carry out the plan."), ask: true),
                Step(who: 1, prompt: l.t("Test het resultaat en meld wat niet werkt.", "Test the result and report what does not work."))
            ])
        ]
    }

    func filled(_ agents: [Agent]) -> Workflow {
        Workflow(name: name, description: about, steps: steps.map { s in
            WorkflowStep(agent: (agents.indices.contains(s.who) ? agents[s.who] : agents.first)?.id ?? "", prompt: s.prompt, ask_first: s.ask)
        })
    }
}

/// A workflow in the editor. New ones have no id of the server yet.
private struct FlowDraft: Identifiable {
    let id = UUID()
    var flow: Workflow
}

struct WorkflowsView: View {
    @EnvironmentObject private var store: AppStore
    let openChat: (String) -> Void
    @State private var page: WorkflowsPage?
    @State private var failed = false
    @State private var draft: FlowDraft?
    @State private var starting: Workflow?
    @State private var wish = ""
    @State private var deleting: Workflow?
    private var l: L10n { store.l10n }

    var body: some View {
        let runs = page?.runs ?? []
        let live = runs.filter { $0.state.isOpen }
        let past = runs.filter { !$0.state.isOpen }.prefix(10)
        List {
            Hint(l.t("Een workflow laat agents na elkaar werken in één gesprek. Elke stap krijgt het antwoord van de vorige.", "A workflow lets agents work one after the other in one chat. Each step gets the answer of the one before it."))
                .listRowBackground(Color.clear)
            if store.agents.isEmpty {
                Hint(l.t("Maak eerst een agent.", "Make an agent first.")).listRowBackground(Color.clear)
            } else if let page {
                if !live.isEmpty { Section(l.t("Loopt nu", "Running now")) { ForEach(live) { run($0) } } }
                Section(l.t("Jouw workflows", "Your workflows")) {
                    if page.list.isEmpty { Hint(l.t("Nog geen workflow. Begin met een voorbeeld hieronder.", "No workflow yet. Start with an example below.")).listRowBackground(SmidviPalette.raised) }
                    ForEach(page.list) { card($0) }
                }
                Section(l.t("Voorbeelden", "Examples")) {
                    ForEach(FlowExample.all(l)) { x in
                        Button { draft = FlowDraft(flow: x.filled(store.agents)) } label: { PageRow(name: x.name, below: x.about) }
                            .listRowBackground(SmidviPalette.raised)
                    }
                }
                if !past.isEmpty { Section(l.t("Eerder", "Earlier")) { ForEach(past) { run($0) } } }
            } else if failed {
                Hint(l.t("De workflows zijn niet te laden. Trek omlaag om het opnieuw te proberen.", "The workflows could not be loaded. Pull down to try again.")).listRowBackground(Color.clear)
            } else {
                ProgressView().frame(maxWidth: .infinity).listRowBackground(Color.clear)
            }
        }
        .modifier(PageLook(title: l.t("Werkstromen", "Workflows")))
        .refreshable { await load() }
        .task {
            // A run goes on by itself, so the page keeps looking while it is open.
            while !Task.isCancelled {
                await load()
                try? await Task.sleep(for: .seconds(page?.runs.contains { $0.state == .working } == true ? 4 : 20))
            }
        }
        .toolbar {
            if !store.agents.isEmpty {
                ToolbarItem(placement: .topBarTrailing) {
                    Button { draft = FlowDraft(flow: Workflow(steps: [WorkflowStep(agent: store.agents[0].id)])) } label: { Image(systemName: "plus") }
                        .accessibilityLabel(l.t("Nieuwe workflow", "New workflow"))
                }
            }
        }
        .sheet(item: $draft) { d in FlowEditor(flow: d.flow) { await load() } }
        .alert(starting?.name ?? "", isPresented: Binding(get: { starting != nil }, set: { if !$0 { starting = nil } }), presenting: starting) { w in
            TextField(l.t("Waar gaat het over? (mag leeg)", "What is it about? (may be empty)"), text: $wish)
            Button(l.t("Starten", "Start")) { start(w) }
            Button(l.t("Annuleer", "Cancel"), role: .cancel) {}
        }
        .confirmationDialog(l.t("Workflow verwijderen? Lopende runs stoppen. De gesprekken blijven staan.", "Delete this workflow? Its runs stop. The chats stay."),
                            isPresented: Binding(get: { deleting != nil }, set: { if !$0 { deleting = nil } }), titleVisibility: .visible, presenting: deleting) { w in
            Button(l.t("Verwijderen", "Delete"), role: .destructive) {
                Task {
                    _ = await store.runAction(.named("delete_workflow", Asks.Id(id: w.id)))
                    await load()
                }
            }
        }
    }

    private func load() async {
        if case .workflows(let p) = try? await store.askRaw(.word("workflows")) { page = p } else { failed = true }
    }

    private func start(_ w: Workflow) {
        let input = wish.trimmingCharacters(in: .whitespacesAndNewlines)
        wish = ""
        Task {
            if case .workflowRun(let r) = await store.runAction(.named("run_workflow", Asks.Run(id: w.id, input: input))) {
                await store.refreshStart()
                openChat(r.chat)
            }
        }
    }

    private func go(_ r: WorkflowRun, _ on: Bool) {
        Task {
            _ = await store.runAction(.named("continue_workflow", Asks.GoOn(run: r.id, go: on)))
            await load()
        }
    }

    private func card(_ w: Workflow) -> some View {
        let gone = w.steps.contains { store.agent(for: $0.agent) == nil }
        return VStack(alignment: .leading, spacing: 8) {
            PageRow(name: w.name, below: [w.description, "\(w.steps.count) " + l.t("stappen", "steps"), w.last.map { l.t("laatst ", "last ") + SmidviFormat.relativeTime($0, locale: l.locale) } ?? ""].filter { !$0.isEmpty }.joined(separator: " · "))
            if gone { Text(l.t("Een agent uit deze workflow bestaat niet meer. Kies een andere.", "An agent of this workflow no longer exists. Choose another one.")).font(.footnote).foregroundStyle(SmidviPalette.warn) }
            HStack(spacing: 16) {
                Button(l.t("Starten", "Start")) { starting = w }.disabled(gone)
                Button(l.t("Stappen wijzigen", "Change steps")) { draft = FlowDraft(flow: w) }
                Spacer()
                Button(role: .destructive) { deleting = w } label: { Image(systemName: "trash") }.accessibilityLabel(l.t("Verwijderen", "Delete"))
            }
            .buttonStyle(.borderless)
            .font(.subheadline.weight(.medium))
        }
        .padding(.vertical, 4)
        .listRowBackground(SmidviPalette.raised)
    }

    private func run(_ r: WorkflowRun) -> some View {
        let at = min(Int(r.step), max(0, r.steps.count - 1))
        let step = r.steps.indices.contains(at) ? r.steps[at] : nil
        return VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(r.name).font(.body.weight(.medium))
                Spacer()
                StateBadge(text: r.state.title(l), good: r.state == .done)
            }
            Hint([l.t("Stap ", "Step ") + "\(at + 1)" + l.t(" van ", " of ") + "\(r.steps.count)", step.flatMap { store.agent(for: $0.agent)?.name } ?? "", SmidviFormat.relativeTime(r.at, locale: l.locale)].filter { !$0.isEmpty }.joined(separator: " · "))
            if !r.problem.isEmpty { Text(SmidviHelpers.routingNotice(r.problem, l: l)).font(.footnote).foregroundStyle(SmidviPalette.bad) }
            if r.state == .waiting, let step { Text(step.prompt).font(.footnote).foregroundStyle(SmidviPalette.soft).padding(.leading, 10).overlay(alignment: .leading) { Rectangle().fill(SmidviPalette.edge).frame(width: 2) } }
            if r.state == .waiting { Button(l.t("Akkoord, ga door", "Approve and go on")) { go(r, true) }.buttonStyle(.borderedProminent).tint(SmidviPalette.accentFill) }
            HStack(spacing: 16) {
                Button(l.t("Gesprek openen", "Open chat")) { openChat(r.chat) }
                if r.state == .failed { Button(l.t("Opnieuw proberen", "Try again")) { go(r, true) } }
                if r.state.isOpen { Button(l.t("Stoppen", "Stop"), role: .destructive) { go(r, false) } }
            }
            .buttonStyle(.borderless)
            .font(.subheadline.weight(.medium))
        }
        .padding(.vertical, 4)
        .listRowBackground(SmidviPalette.raised)
    }
}

/// A step with a name of its own, so that the fields move along when steps change places.
private struct StepDraft: Identifiable {
    let id = UUID()
    var step: WorkflowStep
}

private struct FlowEditor: View {
    @EnvironmentObject private var store: AppStore
    @Environment(\.dismiss) private var dismiss
    @State private var flow: Workflow
    @State private var steps: [StepDraft]
    private let done: () async -> Void
    @State private var saving = false

    init(flow: Workflow, done: @escaping () async -> Void) {
        _flow = State(initialValue: flow)
        _steps = State(initialValue: flow.steps.map { StepDraft(step: $0) })
        self.done = done
    }

    private var l: L10n { store.l10n }

    private var ready: Bool {
        !flow.name.trimmingCharacters(in: .whitespaces).isEmpty && steps.allSatisfy { !$0.step.prompt.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && store.agent(for: $0.step.agent) != nil }
    }

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    TextField(l.t("Naam", "Name"), text: $flow.name)
                    TextField(l.t("Waarvoor", "What for"), text: $flow.description)
                }
                .listRowBackground(SmidviPalette.raised)
                ForEach($steps) { $s in
                    let i = steps.firstIndex { $0.id == s.id } ?? 0
                    Section {
                        Picker(l.t("Agent", "Agent"), selection: $s.step.agent) {
                            if store.agent(for: s.step.agent) == nil { Text(l.t("Kies een agent", "Choose an agent")).tag(s.step.agent) }
                            ForEach(store.agents) { Text($0.name).tag($0.id) }
                        }
                        TextField(l.t("Wat moet deze agent doen?", "What should this agent do?"), text: $s.step.prompt, axis: .vertical).lineLimit(2...8)
                        Toggle(l.t("Eerst akkoord vragen", "Ask for approval first"), isOn: $s.step.ask_first).tint(SmidviPalette.accentFill)
                    } header: {
                        HStack {
                            Text(l.t("Stap ", "Step ") + "\(i + 1)")
                            Spacer()
                            if steps.count > 1 {
                                Menu {
                                    Button(l.t("Omhoog", "Up"), systemImage: "arrow.up") { steps.swapAt(i, i - 1) }.disabled(i == 0)
                                    Button(l.t("Omlaag", "Down"), systemImage: "arrow.down") { steps.swapAt(i, i + 1) }.disabled(i + 1 >= steps.count)
                                    Button(l.t("Verwijderen", "Delete"), systemImage: "trash", role: .destructive) { steps.removeAll { $0.id == s.id } }
                                } label: { Image(systemName: "ellipsis").frame(width: 44, height: 28) }
                                    .accessibilityLabel(l.t("Stap verplaatsen of verwijderen", "Move or delete step"))
                            }
                        }
                    }
                    .listRowBackground(SmidviPalette.raised)
                }
                if steps.count < 20 {
                    Button(l.t("Stap toevoegen", "Add step"), systemImage: "plus") { steps.append(StepDraft(step: WorkflowStep(agent: store.agents.first?.id ?? ""))) }
                        .listRowBackground(SmidviPalette.raised)
                }
            }
            .modifier(PageLook(title: flow.id.isEmpty ? l.t("Nieuwe workflow", "New workflow") : flow.name))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Annuleer", "Cancel")) { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Bewaar", "Save")) {
                        saving = true
                        flow.steps = steps.map(\.step)
                        Task {
                            if await store.runAction(.named("save_workflow", flow)) != nil {
                                await done()
                                dismiss()
                            }
                            saving = false
                        }
                    }
                    .disabled(!ready || saving)
                }
            }
        }
    }
}

struct MarketplaceView: View {
    @EnvironmentObject private var store: AppStore
    let openChat: (String) -> Void
    let choose: (AppSection) -> Void
    @State private var search = ""
    @State private var result: LibraryResult?
    @State private var draft: FlowDraft?
    @State private var reading: SkillPreview?
    @State private var ready: [AgentOffer] = []
    @State private var offer: AgentOffer?
    @State private var busy = false
    private var l: L10n { store.l10n }

    private var people: [Agent] {
        [
            Agent(name: l.t("Onderzoeker", "Researcher"), color: "#38a889", accessory: .glasses, role: l.t("Zoekt uit en noemt bronnen", "Finds out and names sources"), instructions: l.t("Zoek eerst in betrouwbare bronnen. Noem bij elk feit de bron en zeg wat je niet kon controleren.", "Look in reliable sources first. Name the source with each fact and say what you could not check.")),
            Agent(name: l.t("Redacteur", "Editor"), color: "#6c86ea", accessory: .bowTie, role: l.t("Maakt teksten helder", "Makes texts clear"), instructions: l.t("Schrijf kort en gewoon. Verander de betekenis niet en laat zien wat je wijzigde.", "Write short and plain. Do not change the meaning and show what you changed.")),
            Agent(name: l.t("Controleur", "Reviewer"), color: "#e5675c", accessory: .shades, role: l.t("Zoekt fouten in werk van anderen", "Looks for mistakes in the work of others"), instructions: l.t("Controleer het werk zoals een kritische collega. Meld alleen echte problemen, met bewijs en een voorstel.", "Check the work like a critical colleague. Report only real problems, with evidence and a proposal.")),
            Agent(name: "Planner", color: "#c9a227", accessory: .cap, role: l.t("Maakt van wensen een plan", "Turns wishes into a plan"), instructions: l.t("Splits een wens op in kleine stappen met een volgorde. Vraag door als een keuze van de eigenaar nodig is.", "Split a wish into small steps in order. Ask when the owner has to choose."))
        ]
    }

    var body: some View {
        let have = Set(store.skills.map { $0.name.lowercased() })
        List {
            if search.isEmpty {
                if !ready.isEmpty {
                    Section {
                        ForEach(ready) { o in
                            Button { offer = o } label: {
                                HStack(spacing: 12) {
                                    AgentFaceView(agent: face(o), size: 36)
                                    PageRow(name: o.name, below: category(o.category) + " · " + o.summary, side: store.agents.contains { $0.name.caseInsensitiveCompare(o.name) == .orderedSame } ? l.t("Toegevoegd", "Added") : "")
                                }
                            }
                            .listRowBackground(SmidviPalette.raised)
                        }
                    } header: {
                        Text(l.t("Kant-en-klare agents", "Ready-made agents"))
                    } footer: {
                        Text(l.t("Met instructies, skills en routines. De teksten zijn Engels. Lees ze voordat je een agent toevoegt.", "With instructions, skills and routines. The texts are in English. Read them before you add an agent."))
                    }
                }
                Section(l.t("Eenvoudige agents", "Simple agents")) {
                    ForEach(people, id: \.name) { p in
                        HStack(spacing: 12) {
                            AgentFaceView(agent: p, size: 36)
                            PageRow(name: p.name, below: p.role)
                            Button(l.t("Toevoegen", "Add")) { add(p) }.buttonStyle(.bordered).controlSize(.small).disabled(busy || store.brains.isEmpty)
                        }
                        .listRowBackground(SmidviPalette.raised)
                    }
                }
                if !store.agents.isEmpty {
                    Section(l.t("Werkstromen", "Workflows")) {
                        ForEach(FlowExample.all(l)) { x in
                            Button { draft = FlowDraft(flow: x.filled(store.agents)) } label: { PageRow(name: x.name, below: x.about) }.listRowBackground(SmidviPalette.raised)
                        }
                    }
                }
            }
            Section {
                if let r = result {
                    if !r.problem.isEmpty { Hint(ServerWords.plain(r.problem, l)).listRowBackground(SmidviPalette.raised) }
                    ForEach(r.skills.prefix(40)) { s in
                        Button { open(s) } label: {
                            PageRow(name: s.name, below: s.description, side: have.contains(s.name.lowercased()) ? l.t("Toegevoegd", "Added") : "")
                        }
                        .listRowBackground(SmidviPalette.raised)
                    }
                } else { ProgressView().frame(maxWidth: .infinity).listRowBackground(Color.clear) }
                Button(l.t("Mijn skills", "My skills")) { choose(.skills) }.listRowBackground(SmidviPalette.raised)
            } header: {
                Text(result.map { "\(SmidviFormat.number(UInt64($0.matched), locale: l.locale)) skills" } ?? "Skills")
            } footer: {
                Text(l.t("Lees een skill voordat je hem toevoegt: je agents volgen wat erin staat.", "Read a skill before you add it: your agents follow what it says."))
            }
        }
        .searchable(text: $search, prompt: l.t("Skills zoeken", "Search skills"))
        .modifier(PageLook(title: l.t("Marktplaats", "Marketplace")))
        .task(id: search) {
            if result != nil { try? await Task.sleep(for: .milliseconds(250)) }
            guard !Task.isCancelled else { return }
            if case .library(let r) = try? await store.askRaw(.skillLibrary(query: search.trimmingCharacters(in: .whitespaces), source: nil)), !Task.isCancelled { result = r }
        }
        .task {
            if case .agentLibrary(let list) = try? await store.askRaw(.agentLibrary) { ready = list }
        }
        .sheet(item: $offer) { o in offerSheet(o) }
        .sheet(item: $draft) { d in FlowEditor(flow: d.flow) { choose(.workflows) } }
        .sheet(isPresented: Binding(get: { reading != nil }, set: { if !$0 { reading = nil } })) {
            if let p = reading { sheet(p) }
        }
    }

    private func face(_ o: AgentOffer) -> Agent {
        Agent(name: o.name, color: o.color, accessory: o.accessory)
    }

    private func category(_ id: String) -> String {
        switch id {
        case "coaching": return l.t("Coaching", "Coaching")
        case "engineering": return l.t("Techniek", "Engineering")
        case "everyday": return l.t("Dagelijks", "Everyday")
        case "learning": return l.t("Leren", "Learning")
        case "operations": return l.t("Organisatie", "Operations")
        case "product": return l.t("Product", "Product")
        case "research": return l.t("Onderzoek", "Research")
        case "work": return l.t("Werk", "Work")
        default: return id
        }
    }

    private func take(_ o: AgentOffer) {
        let brain = (store.brains.first { $0.problem.isEmpty } ?? store.brains.first)?.id ?? ""
        busy = true
        Task {
            if case .agent(let made) = await store.runAction(.addLibraryAgent(id: o.id, brain: brain)) {
                await store.loadSkills()
                store.showToast(made.name + l.t(" is toegevoegd.", " was added."))
                offer = nil
                choose(.agents)
            }
            busy = false
        }
    }

    @ViewBuilder
    private func block(_ title: String, _ lines: [String]) -> some View {
        if !lines.isEmpty {
            VStack(alignment: .leading, spacing: 6) {
                Text(title).font(.headline)
                ForEach(lines, id: \.self) { Text("• " + $0).font(.subheadline) }
            }
        }
    }

    private func offerSheet(_ o: AgentOffer) -> some View {
        let parts: ([OfferPart]) -> [String] = { $0.map { $0.description.isEmpty ? $0.name : $0.name + ": " + $0.description } }
        return NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Hint(o.summary)
                    if !o.job.isEmpty { Text(o.job) }
                    if !o.not_job.isEmpty { Text(o.not_job) }
                    if !o.limit.isEmpty { Text(o.limit).bold() }
                    if !o.needs.isEmpty { Hint(l.t("Werkt ook met: ", "Also works with: ") + o.needs.joined(separator: ", ")) }
                    block(l.t("Probeer te vragen", "Try asking"), o.starters)
                    block(l.t("Skills", "Skills"), parts(o.skills))
                    block(l.t("Routines, uit tot jij ze aanzet", "Routines, off until you turn them on"), parts(o.routines))
                    DisclosureGroup(l.t("Instructies", "Instructions")) {
                        Text(o.instructions).font(.system(.footnote, design: .monospaced)).textSelection(.enabled)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(16)
            }
            .modifier(PageLook(title: o.name))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Sluiten", "Close")) { offer = nil } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Toevoegen", "Add")) { take(o) }.disabled(busy || store.brains.isEmpty)
                }
            }
        }
    }

    private func add(_ person: Agent) {
        var a = person
        a.brain = (store.brains.first { $0.problem.isEmpty } ?? store.brains.first)?.id ?? ""
        busy = true
        Task {
            if let made = await store.saveAgent(a) {
                store.showToast(made.name + l.t(" is toegevoegd.", " was added."))
                choose(.agents)
            }
            busy = false
        }
    }

    private func open(_ s: LibrarySkill) {
        Task { if case .skillPreview(let p) = await store.runAction(.skillLibraryPreview(index: s.index)) { reading = p } }
    }

    private func sheet(_ p: SkillPreview) -> some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    Hint(p.description)
                    Text(p.body.prefix(6000)).font(.system(.footnote, design: .monospaced)).textSelection(.enabled)
                    if p.files > 0 { Hint("\(p.files) " + l.t("extra bestanden uit de bron doen niet mee.", "extra files of the source are not included.")) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(16)
            }
            .modifier(PageLook(title: p.name))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button(l.t("Sluiten", "Close")) { reading = nil } }
                ToolbarItem(placement: .confirmationAction) {
                    Button(l.t("Toevoegen", "Add")) {
                        Task {
                            if await store.runAction(.saveSkill(Skill(name: p.name, description: p.description, body: p.body)), successToast: l.t("Toegevoegd voor alle agents.", "Added for all agents.")) != nil {
                                await store.loadSkills()
                                reading = nil
                            }
                        }
                    }
                }
            }
        }
    }
}
