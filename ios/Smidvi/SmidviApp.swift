// SwiftUI entry point for the Smidvi iPhone and iPad app.

import SwiftUI

@main
struct SmidviApp: App {
    @StateObject private var store = AppStore()

    init() { SmidviType.install() }

    var body: some Scene {
        WindowGroup {
            Group {
                if store.connection == .signedOut {
                    SignInView()
                } else {
                    RootView()
                }
            }
            .tint(SmidviPalette.accent)
            .environmentObject(store)
            .environment(\.locale, store.l10n.locale)
            .environment(\.movingFaces, store.settings.preferences.moving_faces)
            .preferredColorScheme(store.theme.colorScheme)
            .onOpenURL { url in
                if url.absoluteString.contains("#pair=") {
                    store.pendingPairingLink = url.absoluteString
                }
            }
        }
    }
}
