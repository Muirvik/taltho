import XCTest
@testable import Smidvi

final class LanguageTests: XCTestCase {
    func testBundleAndChoices() throws {
        for (lang, expected) in [(AppLanguage.en,"Settings"),(.nl,"Instellingen"),(.de,"Einstellungen"),(.fr,"Paramètres"),(.es,"Ajustes")] {
            let ui = L10n(lang: lang)
            XCTAssertEqual(ui.t("Instellingen", "Settings"), expected)
            XCTAssertEqual(AppSection.settings.title(ui), expected)
            XCTAssertTrue(ui.t("Maximaal {0} tekens.", "At most {0} characters.", "7{0}").contains("7{0}"))
            let choice = try XCTUnwrap(LanguageChoice(rawValue: lang.rawValue))
            XCTAssertEqual(try JSONDecoder().decode(LanguageChoice.self, from: JSONEncoder().encode(choice)), choice)
        }
    }

    @MainActor
    func testDeviceChoiceSurvivesOtherSettings() {
        let defaults = UserDefaults.standard
        let previous = defaults.object(forKey: "smidvi.lang")
        defer { defaults.set(previous, forKey: "smidvi.lang") }
        let store = AppStore()
        for lang in AppLanguage.allCases {
            let choice = LanguageChoice(rawValue: lang.rawValue)!
            store.useLanguage(choice)
            store.applyServerSettings(SettingsSnapshot())
            XCTAssertEqual(store.selectedLanguage, choice)
            XCTAssertEqual(AppStore().language, lang)
        }
        store.useLanguage(.system)
        XCTAssertEqual(AppStore().selectedLanguage, .system)
    }
}
