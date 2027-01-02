// Sign-in, pairing, invitation join and first-time server setup view.

import SwiftUI

struct SignInView: View {
    @EnvironmentObject private var store: AppStore

    enum AuthMode: String, CaseIterable {
        case pair
        case password
        case invite
        case setup
    }

    @State private var mode: AuthMode = .pair
    @State private var address: String = ""
    @State private var code: String = ""
    @State private var username: String = ""
    @State private var password: String = ""
    @State private var rights: RightsMode = .shielded
    @State private var serverContainer: Bool = false
    @State private var busy: Bool = false
    @State private var localError: String?
    @State private var showScanner: Bool = false

    private var l: L10n { store.l10n }

    var body: some View {
        ZStack {
            SmidviPalette.bg.ignoresSafeArea()

            ScrollView {
                VStack(spacing: 0) {
                    ForgeScene().frame(height: 300)
                    VStack(alignment: .leading, spacing: 24) {
                        header
                        card
                        languageRow
                    }
                    .frame(maxWidth: 560)
                    .padding(.horizontal, 20)
                    .padding(.top, 24)
                    .padding(.bottom, 32)
                }
            }
            .scrollBounceBehavior(.basedOnSize)
            .scrollDismissesKeyboard(.interactively)
            .ignoresSafeArea(edges: .top)
        }
        .onAppear {
            if address.isEmpty && !store.baseURL.isEmpty {
                address = store.baseURL
            }
            if let link = store.pendingPairingLink {
                applyPairingLink(link)
                store.pendingPairingLink = nil
            }
        }
        .onChange(of: store.pendingPairingLink) { _, newLink in
            if let link = newLink {
                applyPairingLink(link)
                store.pendingPairingLink = nil
            }
        }
        .sheet(isPresented: $showScanner) {
            QRScannerSheet(language: store.language) { scanned in
                applyPairingLink(scanned)
                showScanner = false
            }
        }
    }

    private var header: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Smidvi")
                    .font(.display(30, relativeTo: .title))
                    .foregroundStyle(SmidviPalette.ink)
                    .accessibilityAddTraits(.isHeader)
                Text(l.t("Verbind met je eigen Smidvi-server", "Connect to your own Smidvi server"))
                    .font(.subheadline)
                    .foregroundStyle(SmidviPalette.soft)
            }
        }
    }

    private var card: some View {
        VStack(alignment: .leading, spacing: 16) {
            if mode == .pair || mode == .password {
                Picker("", selection: $mode) {
                    Text(l.t("Koppelcode", "Pairing code")).tag(AuthMode.pair)
                    Text(l.t("Wachtwoord", "Password")).tag(AuthMode.password)
                }
                .pickerStyle(.segmented)
            } else {
                HStack {
                    Text(mode == .invite ? l.t("Uitnodiging gebruiken", "Use an invitation") : l.t("Nieuwe server instellen", "Set up new server"))
                        .font(.subheadline.weight(.semibold))
                        .foregroundStyle(SmidviPalette.accent)
                    Spacer()
                    Button(l.t("Terug naar inloggen", "Back to sign in")) {
                        mode = .password
                        localError = nil
                    }
                    .font(.caption.weight(.medium))
                    .foregroundStyle(SmidviPalette.soft)
                }
            }

            VStack(alignment: .leading, spacing: 8) {
                Text(l.t("Serveradres of koppellink", "Server address or pairing link"))
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(SmidviPalette.soft)
                TextField("https://smidvi.example.com", text: $address)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .keyboardType(.URL)
                    .padding(12)
                    .background(SmidviPalette.surface2)
                    .overlay(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .stroke(SmidviPalette.edge.opacity(0.6), lineWidth: 1)
                    )
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .foregroundStyle(SmidviPalette.ink)
                    .onChange(of: address) { _, val in
                        if val.contains("#pair=") {
                            applyPairingLink(val)
                        }
                    }
            }

            switch mode {
            case .pair:
                pairFields
            case .password:
                credentialFields(isNewPassword: false)
            case .invite:
                credentialFields(isNewPassword: true)
                codeField(
                    title: l.t("Uitnodigingscode", "Invitation code"),
                    placeholder: l.t("Plak uitnodigingscode", "Paste invitation code"),
                    isSecure: true
                )
                Text(l.t("Kies een eigen naam en een nieuw wachtwoord van minstens 10 tekens.",
                         "Choose your own name and a new password of at least 10 characters."))
                    .font(.caption)
                    .foregroundStyle(SmidviPalette.faint)
            case .setup:
                codeField(
                    title: l.t("Startcode (uit smidvi link)", "Setup code (from smidvi link)"),
                    placeholder: l.t("Plak startcode", "Paste setup code"),
                    isSecure: true
                )
                credentialFields(isNewPassword: true)
                VStack(alignment: .leading, spacing: 8) {
                    Text(l.t("Rechten voor AI-programma's", "Rights for AI programs"))
                        .font(.footnote.weight(.medium))
                        .foregroundStyle(SmidviPalette.soft)
                    Picker("", selection: $rights) {
                        Text(l.t("Afgeschermd", "Shielded")).tag(RightsMode.shielded)
                        Text(l.t("Volledige rechten", "Full rights")).tag(RightsMode.full)
                    }
                    .pickerStyle(.segmented)
                    Text(rights == .shielded
                         ? l.t("Elke agent werkt apart. Kies dit als Docker en Smidvi Boxes zijn geïnstalleerd.",
                               "Each agent works separately. Choose this if Docker and Smidvi Boxes are installed.")
                         : (serverContainer
                            ? l.t("Volledige rechten in de container. Alleen voor vertrouwde software.",
                                  "Full rights inside the container. Only for software you trust.")
                            : l.t("AI-programma's draaien met jouw rechten op de server. Alleen voor vertrouwde software.",
                                  "AI programs run with your rights on the server. Only for software you trust.")))
                        .font(.caption)
                        .foregroundStyle(SmidviPalette.faint)
                }
            }

            if let err = localError ?? store.errorMessage {
                Text(err)
                    .font(.footnote)
                    .foregroundStyle(SmidviPalette.bad)
                    .padding(12)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(SmidviPalette.bad.opacity(0.12))
                    .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            }

            Button {
                submit()
            } label: {
                HStack(spacing: 8) {
                    if busy {
                        ProgressView().tint(SmidviPalette.onMain)
                    }
                    Text(submitLabel)
                        .font(.body.weight(.semibold))
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 12)
                .background(SmidviPalette.main)
                .foregroundStyle(SmidviPalette.onMain)
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            }
            .disabled(busy || address.trimmingCharacters(in: .whitespaces).isEmpty)
            .opacity(busy || address.trimmingCharacters(in: .whitespaces).isEmpty ? 0.55 : 1)

            if mode == .pair || mode == .password {
                HStack(spacing: 16) {
                    Button(l.t("Uitnodiging gebruiken", "Use invitation")) {
                        mode = .invite
                        code = ""
                        localError = nil
                    }
                    Text("·").foregroundStyle(SmidviPalette.faint)
                    Button(l.t("Nieuwe server (setup)", "New server (setup)")) {
                        mode = .setup
                        code = ""
                        localError = nil
                    }
                }
                .font(.caption.weight(.medium))
                .foregroundStyle(SmidviPalette.soft)
                .frame(maxWidth: .infinity)
                .padding(.top, 2)
            }
        }
        .padding(16)
        .background(SmidviPalette.raised)
        .overlay(
            RoundedRectangle(cornerRadius: 14, style: .continuous)
                .stroke(SmidviPalette.line, lineWidth: 1)
        )
        .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
    }

    private var pairFields: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(l.t("Koppelcode", "Pairing code"))
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(SmidviPalette.soft)
                Spacer()
                Button {
                    showScanner = true
                } label: {
                    Label(l.t("Scan QR", "Scan QR"), systemImage: "qrcode.viewfinder")
                        .font(.footnote.weight(.medium))
                        .foregroundStyle(SmidviPalette.accent)
                }
            }
            TextField("ABCD-EFGH", text: $code)
                .textInputAutocapitalization(.characters)
                .autocorrectionDisabled()
                .font(.system(.body, design: .monospaced))
                .padding(12)
                .background(SmidviPalette.surface2)
                .overlay(
                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                        .stroke(SmidviPalette.edge.opacity(0.6), lineWidth: 1)
                )
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .foregroundStyle(SmidviPalette.ink)
            Text(l.t(
                "Open Smidvi op je computer en ga naar Instellingen > Apparaten en beveiliging > Apparaat koppelen.",
                "Open Smidvi on your computer and go to Settings > Devices and security > Pair a device."
            ))
            .font(.caption)
            .foregroundStyle(SmidviPalette.faint)
        }
    }

    private func credentialFields(isNewPassword: Bool) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            VStack(alignment: .leading, spacing: 8) {
                Text(l.t("Naam", "Name"))
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(SmidviPalette.soft)
                TextField("Sam", text: $username)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .padding(12)
                    .background(SmidviPalette.surface2)
                    .overlay(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .stroke(SmidviPalette.edge.opacity(0.6), lineWidth: 1)
                    )
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .foregroundStyle(SmidviPalette.ink)
            }
            VStack(alignment: .leading, spacing: 8) {
                Text(isNewPassword ? l.t("Nieuw wachtwoord (min. 10 tekens)", "New password (min. 10 chars)") : l.t("Wachtwoord", "Password"))
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(SmidviPalette.soft)
                SecureField(l.t("Wachtwoord", "Password"), text: $password)
                    .padding(12)
                    .background(SmidviPalette.surface2)
                    .overlay(
                        RoundedRectangle(cornerRadius: 10, style: .continuous)
                            .stroke(SmidviPalette.edge.opacity(0.6), lineWidth: 1)
                    )
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                    .foregroundStyle(SmidviPalette.ink)
            }
        }
    }

    private func codeField(title: String, placeholder: String, isSecure: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title)
                .font(.footnote.weight(.medium))
                .foregroundStyle(SmidviPalette.soft)
            Group {
                if isSecure {
                    SecureField(placeholder, text: $code)
                } else {
                    TextField(placeholder, text: $code)
                }
            }
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .padding(12)
            .background(SmidviPalette.surface2)
            .overlay(
                RoundedRectangle(cornerRadius: 10, style: .continuous)
                    .stroke(SmidviPalette.edge.opacity(0.6), lineWidth: 1)
            )
            .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            .foregroundStyle(SmidviPalette.ink)
        }
    }

    private var submitLabel: String {
        switch mode {
        case .pair: return l.t("Koppelen", "Pair device")
        case .password: return l.t("Inloggen", "Sign in")
        case .invite: return l.t("Account maken", "Create account")
        case .setup: return l.t("Beheerdersaccount maken", "Create owner account")
        }
    }

    private var languageRow: some View {
        HStack {
            Text(l.t("Taal", "Language"))
                .font(.footnote)
                .foregroundStyle(SmidviPalette.faint)
            Spacer()
            Picker("", selection: $store.language) {
                ForEach(AppLanguage.allCases) { item in
                    Text(item.label).tag(item)
                }
            }
            .pickerStyle(.menu)
            .accessibilityLabel(l.t("Taal", "Language"))
        }
    }

    private func applyPairingLink(_ raw: String) {
        let parsed = PairingInput.parse(address: raw)
        if !parsed.baseURL.isEmpty { address = parsed.baseURL }
        if !parsed.code.isEmpty {
            code = parsed.code
            mode = .pair
        }
    }

    private func submit() {
        localError = nil
        busy = true
        Task {
            defer { busy = false }
            do {
                switch mode {
                case .pair:
                    try await store.signInWithPairing(address: address, code: code)
                case .password:
                    let hello = try await store.checkServerHello(address: address)
                    if hello.setup {
                        serverContainer = hello.container
                        rights = hello.rights
                        mode = .setup
                        localError = l.t("Deze server heeft nog geen eigenaar. Vul de startcode in om te beginnen.",
                                         "This server has no owner yet. Enter the setup code to begin.")
                        return
                    }
                    try await store.signInWithPassword(address: address, username: username, password: password)
                case .invite:
                    try await store.joinWithInvite(address: address, username: username, password: password, code: code)
                case .setup:
                    try await store.setupServer(address: address, username: username, password: password, setupCode: code, rights: rights)
                }
            } catch let err as SmidviError {
                localError = err.localized(l)
            } catch {
                localError = error.localizedDescription
            }
        }
    }
}
