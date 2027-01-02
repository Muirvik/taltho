// The drawings of the agent faces: figures, accessories and colours, in a box of 40 by 40.
// The same as web/src/art.rs; a test in web/src/face.rs compares them, so change both files together.

import SwiftUI

extension Figure {
    /// Dutch and English name.
    var names: (String, String) {
        switch self {
        case .auto: return ("Automatisch", "Automatic")
        case .bot: return ("Robot", "Robot")
        case .cloud: return ("Wolk", "Cloud")
        case .mushroom: return ("Paddenstoel", "Mushroom")
        case .sprout: return ("Spruit", "Sprout")
        case .jelly: return ("Kwal", "Jellyfish")
        case .crystal: return ("Kristal", "Crystal")
        case .cat: return ("Kat", "Cat")
        case .ghost: return ("Spookje", "Ghost")
        case .star: return ("Ster", "Star")
        case .flame: return ("Vlam", "Flame")
        case .iceCream: return ("IJsje", "Ice cream")
        case .planet: return ("Planeet", "Planet")
        }
    }
}

/// Everything there is to wear. The hats that came later have a field of their own in Agent.
enum Worn: CaseIterable, Hashable {
    case none, glasses, shades, headphones, cap, beanie, topHat, crown, wizard, bowTie, flower, cowboy

    /// Dutch and English name.
    var names: (String, String) {
        switch self {
        case .none: return ("Geen", "None")
        case .glasses: return ("Bril", "Glasses")
        case .shades: return ("Zonnebril", "Sunglasses")
        case .headphones: return ("Koptelefoon", "Headphones")
        case .cap: return ("Pet", "Cap")
        case .beanie: return ("Muts", "Beanie")
        case .topHat: return ("Hoge hoed", "Top hat")
        case .crown: return ("Kroon", "Crown")
        case .wizard: return ("Tovenaarshoed", "Wizard hat")
        case .bowTie: return ("Vlinderdas", "Bow tie")
        case .flower: return ("Bloem", "Flower")
        case .cowboy: return ("Cowboyhoed", "Cowboy hat")
        }
    }

    /// These follow the eyes.
    var isOnEyes: Bool { self == .glasses || self == .shades }

    /// These need room above the head.
    var isHat: Bool {
        switch self {
        case .cap, .beanie, .topHat, .crown, .wizard, .cowboy: return true
        default: return false
        }
    }
}

extension Agent {
    var worn: Worn {
        get {
            if hat == .cowboy { return .cowboy }
            switch accessory {
            case .none: return .none
            case .glasses: return .glasses
            case .shades: return .shades
            case .headphones: return .headphones
            case .cap: return .cap
            case .beanie: return .beanie
            case .topHat: return .topHat
            case .crown: return .crown
            case .wizard: return .wizard
            case .bowTie: return .bowTie
            case .flower: return .flower
            }
        }
        set {
            hat = newValue == .cowboy ? .cowboy : Hat.none
            switch newValue {
            case .none, .cowboy: accessory = Accessory.none
            case .glasses: accessory = .glasses
            case .shades: accessory = .shades
            case .headphones: accessory = .headphones
            case .cap: accessory = .cap
            case .beanie: accessory = .beanie
            case .topHat: accessory = .topHat
            case .crown: accessory = .crown
            case .wizard: accessory = .wizard
            case .bowTie: accessory = .bowTie
            case .flower: accessory = .flower
            }
        }
    }
}

enum FaceArt {
    /// One piece: path, top colour, bottom colour, line width (0 fills it) and opacity.
    /// "t1" and "t2" are the trim that belongs to the colour of the agent, "r" is its light edge.
    struct Layer {
        let path: Path
        let top: String
        let low: String
        let line: CGFloat
        let seen: Double
        let box: CGRect

        init(_ d: String, _ top: String, _ low: String, _ line: CGFloat, _ seen: Double) {
            path = FaceArt.path(d)
            self.top = top
            self.low = low
            self.line = line
            self.seen = seen
            box = path.boundingRect
        }
    }

    struct Shape {
        let figure: Figure
        let body: Path
        let eyes: CGFloat
        let hat: (CGFloat, CGFloat)
        let behind: [Layer]
        let over: [Layer]
        let crest: [Layer]
    }

    /// Top, middle, bottom, light edge, trim top, trim bottom.
    static let tints: [String: [String]] = [
        "#e5675c": ["#7d1020", "#e8483f", "#ffb08a", "#ffdcc8", "#ffe070", "#f08a1c"],
        "#e08a3c": ["#9c3305", "#ee8a1d", "#ffd36b", "#ffe9ad", "#fff07a", "#f5b21e"],
        "#c9a227": ["#8a5200", "#e3a914", "#fff09a", "#fff6c4", "#ff9a5e", "#d9441f"],
        "#6fae4f": ["#12603a", "#4aa843", "#d8f29a", "#e9ffc2", "#ff8c96", "#d92a4e"],
        "#38a889": ["#04594f", "#1fa285", "#b4f0b8", "#d2ffdb", "#eb9a58", "#93430f"],
        "#3d9fd1": ["#0b3c8c", "#2a90dc", "#a5ecff", "#d0f7ff", "#ffec78", "#f5a51e"],
        "#6c86ea": ["#27239a", "#5a6df5", "#c3b6ff", "#dcd6ff", "#ff7a7a", "#c4123f"],
        "#9a75e6": ["#3d1596", "#8c55f2", "#ffa6ee", "#f0d2ff", "#ff6f80", "#c01048"],
        "#cf6bc4": ["#650b6c", "#d948a8", "#ffb59a", "#ffd5e2", "#ffe068", "#f79a1e"],
        "#8b8f98": ["#33373f", "#7e8694", "#d9dfe8", "#f0f4fa", "#9fdcff", "#3f86d8"],
    ]

    /// Half width, half height, and how far an eye leans in degrees.
    static let eyes: [(CGFloat, CGFloat, Double)] = [(2.1, 3.9, -7.0), (1.7, 3.4, 0.0), (3.1, 3.5, 0.0), (2.5, 3.0, 6.0)]

    static let shapes: [Shape] = [
        Shape(
            figure: .bot,
            body: path("M20 9.5C31.5 9.5 36.5 12.5 36.5 23.5S31.5 37 20 37 3.5 34.5 3.5 23.5 8.5 9.5 20 9.5Z"),
            eyes: 23.0,
            hat: (5.5, 0.94),
            behind: [
                Layer("M3.8 19.5C1.6 19.5 .6 21 .6 23.5S1.6 27.5 3.8 27.5ZM36.2 19.5C38.4 19.5 39.4 21 39.4 23.5S38.4 27.5 36.2 27.5Z", "t1", "t2", 0.0, 1.0),
            ],
            over: [],
            crest: [
                Layer("M20 10V5.5", "t2", "t2", 2.0, 1.0),
                Layer("M17.1 3.2C17.1 1.6 18.4 0.3 20 0.3S22.9 1.6 22.9 3.2 21.6 6.1 20 6.1 17.1 4.8 17.1 3.2Z", "t1", "t2", 0.0, 1.0),
            ]
        ),
        Shape(
            figure: .cloud,
            body: path("M11 35C5.5 35 2.5 31.3 2.5 27.2 2.5 23.2 5.2 20.4 8.6 19.9 8.6 14 13 9 19.5 9 24.6 9 28.6 11.9 30 16.3 34.6 16.7 37.5 20.2 37.5 25.2 37.5 31 33.8 35 28.5 35Z"),
            eyes: 25.0,
            hat: (5.0, 0.86),
            behind: [],
            over: [],
            crest: [
                Layer("M31.21 4.6Q32 3 32.79 4.6L33.27 5.58Q33.65 6.33 34.48 6.46L35.56 6.61Q37.33 6.87 36.05 8.12L35.26 8.88Q34.66 9.47 34.8 10.29L34.99 11.37Q35.29 13.13 33.71 12.3L32.74 11.79Q32 11.4 31.26 11.79L30.29 12.3Q28.71 13.13 29.01 11.37L29.2 10.29Q29.34 9.47 28.74 8.88L27.95 8.12Q26.67 6.87 28.44 6.61L29.52 6.46Q30.35 6.33 30.73 5.58Z", "t1", "t2", 0.0, 1.0),
            ]
        ),
        Shape(
            figure: .mushroom,
            body: path("M10 17H30C32.4 24 34.5 37 20 37S7.6 24 10 17Z"),
            eyes: 27.0,
            hat: (-0.5, 0.82),
            behind: [],
            over: [
                Layer("M20 4C30.3 4 37.2 11 37.7 17.6 37.9 20.5 35.8 21.4 33.2 21.4 28 21.4 26 19.8 20 19.8S12 21.4 6.8 21.4C4.2 21.4 2.1 20.5 2.3 17.6 2.8 11 9.7 4 20 4Z", "t1", "t2", 0.0, 1.0),
                Layer("M15.8 10C15.8 8.62 17.23 7.5 19 7.5S22.2 8.62 22.2 10 20.77 12.5 19 12.5 15.8 11.38 15.8 10ZM26.9 14.4C26.9 13.3 27.93 12.4 29.2 12.4S31.5 13.3 31.5 14.4 30.47 16.4 29.2 16.4 26.9 15.5 26.9 14.4ZM7.6 15C7.6 14.01 8.5 13.2 9.6 13.2S11.6 14.01 11.6 15 10.7 16.8 9.6 16.8 7.6 15.99 7.6 15Z", "#fff8e6", "#fff8e6", 0.0, 0.92),
            ],
            crest: []
        ),
        Shape(
            figure: .sprout,
            body: path("M20 9C27.5 9 30.5 14.5 32.6 20.5 34.8 27 37 37 20 37S5.2 27 7.4 20.5C9.5 14.5 12.5 9 20 9Z"),
            eyes: 25.0,
            hat: (5.2, 0.84),
            behind: [],
            over: [],
            crest: [
                Layer("M20 9.8C20 7.5 20.2 6 21 4.5", "#2f8f4e", "#2f8f4e", 1.8, 1.0),
                Layer("M20.6 6C21 1.8 25 .2 30.4 1 30.2 5.4 26 8 20.6 6ZM20 7.4C18.6 4 14.8 3 10.8 4.4 12 8.2 15.8 9.4 20 7.4Z", "#b8f28a", "#35a552", 0.0, 1.0),
            ]
        ),
        Shape(
            figure: .jelly,
            body: path("M20 5C29.5 5 34 12 34 20 34 24.2 37.6 26 37.3 29.6 37 33 32.9 33.4 31.2 31.2 31.4 36 26.4 36.9 25 33.5 24 38 16 38 15 33.5 13.6 36.9 8.6 36 8.8 31.2 7.1 33.4 3 33 2.7 29.6 2.4 26 6 24.2 6 20 6 12 10.5 5 20 5Z"),
            eyes: 20.0,
            hat: (1.6, 0.92),
            behind: [],
            over: [
                Layer("M11.2 11.6C11.2 10.88 12.01 10.3 13 10.3S14.8 10.88 14.8 11.6 13.99 12.9 13 12.9 11.2 12.32 11.2 11.6ZM15.8 9C15.8 8.5 16.34 8.1 17 8.1S18.2 8.5 18.2 9 17.66 9.9 17 9.9 15.8 9.5 15.8 9Z", "#ffffff", "#ffffff", 0.0, 0.45),
            ],
            crest: []
        ),
        Shape(
            figure: .crystal,
            body: path("M18 3.4C19.3 2.6 20.7 2.6 22 3.4L32.5 10C33.8 10.8 34.5 12 34.5 13.5V27C34.5 28.5 33.8 29.7 32.5 30.5L22 37.2C20.7 38 19.3 38 18 37.2L7.5 30.5C6.2 29.7 5.5 28.5 5.5 27V13.5C5.5 12 6.2 10.8 7.5 10Z"),
            eyes: 21.0,
            hat: (0.8, 0.86),
            behind: [],
            over: [
                Layer("M20 3L33.6 11.4 26.5 13.6Z", "#ffffff", "#ffffff", 0.0, 0.26),
                Layer("M20 3L6.4 11.4 13.5 13.6Z", "#ffffff", "#ffffff", 0.0, 0.12),
                Layer("M6 28.5L13 27 20 37.6ZM34 28.5L27 27 20 37.6Z", "#ffffff", "#ffffff", 0.0, 0.16),
            ],
            crest: []
        ),
        Shape(
            figure: .cat,
            body: path("M7.5 6.8C7.7 4.6 10 4.2 11.6 5.8L15.6 9.8C18.4 9 21.6 9 24.4 9.8L28.4 5.8C30 4.2 32.3 4.6 32.5 6.8L33.4 15.8C35.8 18.8 36.5 21.8 36.5 24.2 36.5 32 30 37 20 37S3.5 32 3.5 24.2C3.5 21.8 4.2 18.8 6.6 15.8Z"),
            eyes: 23.5,
            hat: (5.4, 0.9),
            behind: [],
            over: [
                Layer("M9.6 8.4L13.2 11.6C11.6 12.4 10.4 13.4 9.2 14.8ZM30.4 8.4L26.8 11.6C28.4 12.4 29.6 13.4 30.8 14.8Z", "t1", "t2", 0.0, 0.85),
                Layer("M1.8 25.6L6.4 26.2M1.8 30L6.6 29M38.2 25.6L33.6 26.2M38.2 30L33.4 29", "r", "r", 0.9, 0.8),
            ],
            crest: []
        ),
        Shape(
            figure: .ghost,
            body: path("M20 4C29 4 33.5 10.5 33.5 19V33.3C33.5 36.8 30.6 37.6 28.8 35.4 27 33.2 25.6 33.2 24.4 35.4 22.6 38.2 17.4 38.2 15.6 35.4 14.4 33.2 13 33.2 11.2 35.4 9.4 37.6 6.5 36.8 6.5 33.3V19C6.5 10.5 11 4 20 4Z"),
            eyes: 18.0,
            hat: (0.6, 0.88),
            behind: [],
            over: [
                Layer("M10.2 24.2C10.2 23.48 11.1 22.9 12.2 22.9S14.2 23.48 14.2 24.2 13.3 25.5 12.2 25.5 10.2 24.92 10.2 24.2ZM25.8 24.2C25.8 23.48 26.7 22.9 27.8 22.9S29.8 23.48 29.8 24.2 28.9 25.5 27.8 25.5 25.8 24.92 25.8 24.2Z", "#ffffff", "#ffffff", 0.0, 0.28),
            ],
            crest: []
        ),
        Shape(
            figure: .star,
            body: path("M16.45 6.52Q20 2.2 23.55 6.52L24.55 7.73Q27.41 11.21 31.59 12.85L33.05 13.42Q38.26 15.47 35.25 20.18L34.41 21.5Q31.98 25.29 31.71 29.79L31.62 31.35Q31.29 36.93 25.87 35.53L24.36 35.13Q20 34 15.64 35.13L14.13 35.53Q8.71 36.93 8.38 31.35L8.29 29.79Q8.02 25.29 5.59 21.5L4.75 20.18Q1.74 15.47 6.95 13.42L8.41 12.85Q12.59 11.21 15.45 7.73Z"),
            eyes: 22.0,
            hat: (1.5, 0.66),
            behind: [],
            over: [
                Layer("M15.2 11.4C16.2 9 17.4 7 18.8 5.8", "#ffffff", "#ffffff", 1.5, 0.4),
            ],
            crest: []
        ),
        Shape(
            figure: .flame,
            body: path("M21 2.5C22 9.2 34.5 14 34.5 25.5 34.5 32.6 28.5 37 20 37S5.5 32.6 5.5 25.5C5.5 20 8.3 16.6 10.4 13.4 11.2 16 12.4 17.4 14.4 17.8 13.8 11.5 16.4 6 21 2.5Z"),
            eyes: 25.5,
            hat: (5.0, 0.78),
            behind: [],
            over: [
                Layer("M20 29.6C24.6 29.6 27.4 31.4 27.4 33.4S24.6 36.4 20 36.4 12.6 35.4 12.6 33.4 15.4 29.6 20 29.6Z", "#fff3c4", "#fff3c4", 0.0, 0.4),
            ],
            crest: []
        ),
        Shape(
            figure: .iceCream,
            body: path("M20.6 2.6C24 3.4 24.9 6 24 8.3 28.9 9 30.9 12.4 29.8 15.6 36.6 16.8 37 26.8 30.4 27.4H9.6C3 26.8 3.4 16.8 10.2 15.6 9 11.6 11.8 8.6 16.4 8.2 19.4 7.9 21 6.2 20.6 2.6Z"),
            eyes: 19.5,
            hat: (0.5, 0.7),
            behind: [
                Layer("M9.4 25.5H30.6L22.2 37.4C21.1 38.9 18.9 38.9 17.8 37.4Z", "#f7bd6a", "#b8692a", 0.0, 1.0),
                Layer("M14 27L21 37.4M20 27L24.6 33.4M26 27L19 37.4M20 27L15.4 33.4", "#8c4a17", "#8c4a17", 0.8, 0.55),
            ],
            over: [
                Layer("M11.4 15.9C16 17.2 24 17.2 28.6 15.9M17 8.4C19 9.3 22 9.3 23.6 8.5", "#ffffff", "#ffffff", 1.1, 0.3),
            ],
            crest: [
                Layer("M17.9 3.4C17.9 1.91 19.11 0.7 20.6 0.7S23.3 1.91 23.3 3.4 22.09 6.1 20.6 6.1 17.9 4.89 17.9 3.4Z", "#ff7d8a", "#c4123f", 0.0, 1.0),
            ]
        ),
        Shape(
            figure: .planet,
            body: path("M5.6 21C5.6 13.05 12.05 6.6 20 6.6S34.4 13.05 34.4 21 27.95 35.4 20 35.4 5.6 28.95 5.6 21Z"),
            eyes: 19.5,
            hat: (3.4, 0.86),
            behind: [],
            over: [
                Layer("M25.8 12.6C25.8 11.66 26.78 10.9 28 10.9S30.2 11.66 30.2 12.6 29.22 14.3 28 14.3 25.8 13.54 25.8 12.6ZM10.9 31C10.9 30.34 11.66 29.8 12.6 29.8S14.3 30.34 14.3 31 13.54 32.2 12.6 32.2 10.9 31.66 10.9 31Z", "#ffffff", "#ffffff", 0.0, 0.2),
                Layer("M5.9 24.6C2.6 27 .9 29.1 1.4 30.3 2.5 32.8 11.5 31.2 21.5 26.9S39.7 17 38.6 14.5C38.1 13.3 35.6 13.3 32 14.2", "t1", "t1", 2.2, 1.0),
            ],
            crest: []
        ),
    ]

    static let drawings: [Worn: [Layer]] = Dictionary(
        uniqueKeysWithValues: Worn.allCases.map { ($0, layers($0)) }
    )

    private static func layers(_ worn: Worn) -> [Layer] {
        switch worn {
        case .none:
            return []
        case .glasses:
            return [
                Layer("M8.1 20C8.1 17.07 10.47 14.7 13.4 14.7S18.7 17.07 18.7 20 16.33 25.3 13.4 25.3 8.1 22.93 8.1 20ZM21.3 20C21.3 17.07 23.67 14.7 26.6 14.7S31.9 17.07 31.9 20 29.53 25.3 26.6 25.3 21.3 22.93 21.3 20Z", "#ffffff", "#ffffff", 0.0, 0.24),
                Layer("M8.1 20C8.1 17.07 10.47 14.7 13.4 14.7S18.7 17.07 18.7 20 16.33 25.3 13.4 25.3 8.1 22.93 8.1 20ZM21.3 20C21.3 17.07 23.67 14.7 26.6 14.7S31.9 17.07 31.9 20 29.53 25.3 26.6 25.3 21.3 22.93 21.3 20ZM18.7 19.4Q20 18.4 21.3 19.4M8.1 19L4.6 17.8M31.9 19L35.4 17.8", "#4a4166", "#171225", 1.7, 1.0),
            ]
        case .shades:
            return [
                Layer("M7 15.4H19.2V19.4C19.2 23 16.8 25 13.4 25S7 22.8 7 19ZM20.8 15.4H33V19C33 22.8 30 25 26.6 25S20.8 23 20.8 19.4Z", "#3a3350", "#0f0c18", 0.0, 1.0),
                Layer("M4.6 15.8H35.4", "#4b4366", "#1b1628", 2.0, 1.0),
                Layer("M10.4 18.2H14M24 18.2H27.6", "#ffffff", "#ffffff", 1.3, 0.6),
            ]
        case .headphones:
            return [
                Layer("M4.6 19C4.6 8.2 11 2 20 2S35.4 8.2 35.4 19", "#ffb36b", "#ef6a1e", 3.0, 1.0),
                Layer("M4.9 14.6C7 14.6 8 15.8 8 17.8V24.6C8 26.6 7 27.8 4.9 27.8 1.8 27.8 .2 25.4 .2 21.2S1.8 14.6 4.9 14.6ZM35.1 14.6C33 14.6 32 15.8 32 17.8V24.6C32 26.6 33 27.8 35.1 27.8 38.2 27.8 39.8 25.4 39.8 21.2S38.2 14.6 35.1 14.6Z", "#ffc27a", "#e85d12", 0.0, 1.0),
            ]
        case .cap:
            return [
                Layer("M6.8 11C6.8 3.5 12.3 -1.4 20 -1.4S33.2 3.5 33.2 11Z", "#7ab4ff", "#2f5fd0", 0.0, 1.0),
                Layer("M6.6 10H37C39 10 39.8 12 38.2 13 36 14.3 33 14.2 30 14L7.4 13.1C4.8 13 4.6 10 6.6 10Z", "#3d6de0", "#1c3c96", 0.0, 1.0),
                Layer("M18.3 -1.6C18.3 -2.32 19.06 -2.9 20 -2.9S21.7 -2.32 21.7 -1.6 20.94 -0.3 20 -0.3 18.3 -0.88 18.3 -1.6Z", "#3d6de0", "#1c3c96", 0.0, 1.0),
            ]
        case .beanie:
            return [
                Layer("M16.4 -3.4C16.4 -5.39 18.01 -7 20 -7S23.6 -5.39 23.6 -3.4 21.99 0.2 20 0.2 16.4 -1.41 16.4 -3.4Z", "#fff8ea", "#e3cfae", 0.0, 1.0),
                Layer("M6.4 11C6.4 3 11.8 -1.5 20 -1.5S33.6 3 33.6 11Z", "#58c79f", "#1f7a63", 0.0, 1.0),
                Layer("M7 8.4H33C35.2 8.4 36.4 9.6 36.4 11.4S35.2 14.4 33 14.4H7C4.8 14.4 3.6 13.2 3.6 11.4S4.8 8.4 7 8.4Z", "#fff8ea", "#dcc7a4", 0.0, 1.0),
            ]
        case .topHat:
            return [
                Layer("M12.2 9.6L11 -3.6C10.9 -5 11.8 -6 13.2 -6H26.8C28.2 -6 29.1 -5 29 -3.6L27.8 9.6Z", "#6e6290", "#2f2848", 0.0, 1.0),
                Layer("M11.7 3.8H28.3L27.9 8.2H12.1Z", "#ffb04d", "#e2661c", 0.0, 1.0),
                Layer("M6.4 7.6H33.6C35.4 7.6 36.2 8.5 36.2 9.8S35.4 12 33.6 12H6.4C4.6 12 3.8 11.1 3.8 9.8S4.6 7.6 6.4 7.6Z", "#6e6290", "#2f2848", 0.0, 1.0),
            ]
        case .crown:
            return [
                Layer("M8.8 11L6.6 .2C6.4 -1 7.6 -1.7 8.5 -.9L13.6 3.5 18.9 -3.9C19.5 -4.7 20.5 -4.7 21.1 -3.9L26.4 3.5 31.5 -.9C32.4 -1.7 33.6 -1 33.4 .2L31.2 11C26 12.2 14 12.2 8.8 11Z", "#fff07a", "#f09a12", 0.0, 1.0),
                Layer("M18.1 6.4C18.1 5.18 18.95 4.2 20 4.2S21.9 5.18 21.9 6.4 21.05 8.6 20 8.6 18.1 7.62 18.1 6.4ZM11.8 7.4C11.8 6.63 12.34 6 13 6S14.2 6.63 14.2 7.4 13.66 8.8 13 8.8 11.8 8.17 11.8 7.4ZM25.8 7.4C25.8 6.63 26.34 6 27 6S28.2 6.63 28.2 7.4 27.66 8.8 27 8.8 25.8 8.17 25.8 7.4Z", "#ff6f80", "#c01048", 0.0, 1.0),
            ]
        case .wizard:
            return [
                Layer("M9 9.4C14 3.4 16.6 -2.4 21.4 -8 22.4 -9.2 24.2 -8.8 24.4 -7.2 25.2 -2 27.4 4 31 9.4Z", "#9b7bff", "#4a2bb0", 0.0, 1.0),
                Layer("M2.6 9.8C2.6 7.6 10.4 6.6 20 6.6S37.4 7.6 37.4 9.8 29.6 13.2 20 13.2 2.6 12 2.6 9.8Z", "#7a5af0", "#34208a", 0.0, 1.0),
                Layer("M20.45 -1.79Q21 -2.9 21.55 -1.79L21.89 -1.1Q22.15 -0.58 22.73 -0.49L23.48 -0.38Q24.71 -0.21 23.82 0.66L23.27 1.19Q22.85 1.6 22.95 2.18L23.08 2.93Q23.29 4.16 22.19 3.58L21.52 3.22Q21 2.95 20.48 3.22L19.81 3.58Q18.71 4.16 18.92 2.93L19.05 2.18Q19.15 1.6 18.73 1.19L18.18 0.66Q17.29 -0.21 18.52 -0.38L19.27 -0.49Q19.85 -0.58 20.11 -1.1Z", "#fff07a", "#f5a51e", 0.0, 1.0),
            ]
        case .bowTie:
            return [
                Layer("M20 35L12.8 30.9C11.5 30.2 10.3 31 10.3 32.3V37.7C10.3 39 11.5 39.8 12.8 39.1L20 35 27.2 39.1C28.5 39.8 29.7 39 29.7 37.7V32.3C29.7 31 28.5 30.2 27.2 30.9Z", "#ff7d8a", "#c4123f", 0.0, 1.0),
                Layer("M17.5 35C17.5 33.62 18.62 32.5 20 32.5S22.5 33.62 22.5 35 21.38 37.5 20 37.5 17.5 36.38 17.5 35Z", "#ffb0a8", "#e0304e", 0.0, 1.0),
            ]
        case .flower:
            return [
                Layer("M28 4.8C28 3.14 29.34 1.8 31 1.8S34 3.14 34 4.8 32.66 7.8 31 7.8 28 6.46 28 4.8ZM31.42 7.29C31.42 5.63 32.77 4.29 34.42 4.29S37.42 5.63 37.42 7.29 36.08 10.29 34.42 10.29 31.42 8.94 31.42 7.29ZM30.12 11.31C30.12 9.66 31.46 8.31 33.12 8.31S36.12 9.66 36.12 11.31 34.77 14.31 33.12 14.31 30.12 12.97 30.12 11.31ZM25.88 11.31C25.88 9.66 27.23 8.31 28.88 8.31S31.88 9.66 31.88 11.31 30.54 14.31 28.88 14.31 25.88 12.97 25.88 11.31ZM24.58 7.29C24.58 5.63 25.92 4.29 27.58 4.29S30.58 5.63 30.58 7.29 29.23 10.29 27.58 10.29 24.58 8.94 24.58 7.29Z", "#ffd3ea", "#f06bb0", 0.0, 1.0),
                Layer("M28.6 8.4C28.6 7.07 29.67 6 31 6S33.4 7.07 33.4 8.4 32.33 10.8 31 10.8 28.6 9.73 28.6 8.4Z", "#fff07a", "#f5a51e", 0.0, 1.0),
            ]
        case .cowboy:
            return [
                Layer("M10.6 9.4C11 3 11.6 -3.6 14.8 -4.4 17 -4.9 18.4 -3 20 -3S23 -4.9 25.2 -4.4C28.4 -3.6 29 3 29.4 9.4Z", "#f0a05c", "#a34c14", 0.0, 1.0),
                Layer("M10.7 5.4C16 7 24 7 29.3 5.4L29.4 9.2C24 10.8 16 10.8 10.6 9.2Z", "#4fe0d0", "#149a92", 0.0, 1.0),
                Layer("M1.2 6C.8 3.6 3.6 3 5 5 7 7.8 12.6 9 20 9S33 7.8 35 5C36.4 3 39.2 3.6 38.8 6 38 11 30.4 14 20 14S2 11 1.2 6Z", "#e58f48", "#8f400f", 0.0, 1.0),
            ]
        }
    }

    /// Reads the absolute SVG commands that the drawings use: M L H V C S Q Z.
    static func path(_ d: String) -> Path {
        var out = Path()
        var last = CGPoint.zero
        var control: CGPoint?
        var command: Character = "M"
        var numbers: [CGFloat] = []

        func size(_ c: Character) -> Int {
            switch c {
            case "H", "V": return 1
            case "S", "Q": return 4
            case "C": return 6
            default: return 2
            }
        }
        func run() {
            guard numbers.count == size(command) else { return }
            let n = numbers
            numbers.removeAll(keepingCapacity: true)
            var next: CGPoint?
            switch command {
            case "M":
                last = CGPoint(x: n[0], y: n[1])
                out.move(to: last)
                // More pairs after a move are lines.
                command = "L"
            case "L":
                last = CGPoint(x: n[0], y: n[1])
                out.addLine(to: last)
            case "H":
                last.x = n[0]
                out.addLine(to: last)
            case "V":
                last.y = n[0]
                out.addLine(to: last)
            case "Q":
                last = CGPoint(x: n[2], y: n[3])
                out.addQuadCurve(to: last, control: CGPoint(x: n[0], y: n[1]))
            case "S":
                let first = control.map { CGPoint(x: 2 * last.x - $0.x, y: 2 * last.y - $0.y) } ?? last
                next = CGPoint(x: n[0], y: n[1])
                last = CGPoint(x: n[2], y: n[3])
                out.addCurve(to: last, control1: first, control2: next!)
            case "C":
                next = CGPoint(x: n[2], y: n[3])
                last = CGPoint(x: n[4], y: n[5])
                out.addCurve(to: last, control1: CGPoint(x: n[0], y: n[1]), control2: next!)
            default:
                break
            }
            control = next
        }

        var word = ""
        func finish() {
            guard !word.isEmpty else { return }
            if let v = Double(word) { numbers.append(CGFloat(v)) }
            word = ""
            run()
        }
        for c in d {
            if c.isLetter {
                finish()
                if c == "Z" {
                    out.closeSubpath()
                    control = nil
                } else {
                    command = c
                }
            } else if c == "-" || (c == "." && word.contains(".")) {
                finish()
                word = String(c)
            } else if c == " " || c == "," {
                finish()
            } else {
                word.append(c)
            }
        }
        finish()
        return out
    }
}
