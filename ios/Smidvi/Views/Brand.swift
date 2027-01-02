// The mark, the letters, the wall, the heat and the smithy. The same drawing as the web app.

import SwiftUI
import UIKit

/// The anvil, smiðr. The V of vi leaps up from it, with a spark in between. Drawn on a grid of 66.
struct SmidviMark: Shape {
    enum Part { case whole, spark, anvil }
    var part: Part = .whole

    func path(in rect: CGRect) -> Path {
        let k = min(rect.width, rect.height) / 66
        func at(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
            CGPoint(x: rect.midX + (x - 33) * k, y: rect.midY + (y - 31) * k)
        }
        var p = Path()
        if part != .anvil {
            p.move(to: at(13.5, 3))
            p.addLine(to: at(24, 3))
            p.addLine(to: at(39.5, 20))
            p.addLine(to: at(55, 3))
            p.addLine(to: at(65.5, 3))
            p.addLine(to: at(44.5, 26))
            p.addLine(to: at(34.5, 26))
            p.closeSubpath()
            p.move(to: at(39.5, 0))
            p.addLine(to: at(44, 6.5))
            p.addLine(to: at(39.5, 13))
            p.addLine(to: at(35, 6.5))
            p.closeSubpath()
        }
        if part != .spark {
            p.move(to: at(1, 32))
            p.addLine(to: at(17, 32))
            p.addLine(to: at(17, 29))
            p.addLine(to: at(62, 29))
            p.addLine(to: at(62, 36.5))
            p.addCurve(to: at(44.5, 46.5), control1: at(53, 37), control2: at(45.5, 40))
            p.addCurve(to: at(54, 54), control1: at(45, 51), control2: at(48, 53))
            p.addLine(to: at(54, 61))
            p.addLine(to: at(16, 61))
            p.addLine(to: at(16, 54))
            p.addCurve(to: at(26, 46.5), control1: at(22, 53), control2: at(25.5, 51))
            p.addCurve(to: at(1, 32), control1: at(24, 41), control2: at(9, 41.5))
            p.closeSubpath()
        }
        return p
    }
}

/// The app icon as a drawing.
struct SmidviIcon: View {
    var body: some View {
        GeometryReader { space in
            let side = min(space.size.width, space.size.height)
            ZStack {
                RoundedRectangle(cornerRadius: side * 0.225, style: .continuous).fill(Color(red: 0.071, green: 0.145, blue: 0.165))
                SmidviMark(part: .spark).fill(Color(red: 0.953, green: 0.925, blue: 0.871)).padding(side * 0.1)
                SmidviMark(part: .anvil).fill(SmidviPalette.copper).padding(side * 0.1)
            }
        }
        .aspectRatio(1, contentMode: .fit)
        .accessibilityHidden(true)
    }
}

enum SmidviType {
    static let face = "FamiljenGrotesk-SemiBold"

    /// The titles at the top of every screen use the display letter too.
    @MainActor static func install() {
        func font(_ size: CGFloat, _ style: UIFont.TextStyle) -> UIFont? {
            UIFont(name: face, size: size).map { UIFontMetrics(forTextStyle: style).scaledFont(for: $0) }
        }
        let bar = UINavigationBar.appearance()
        if let large = font(33, .largeTitle) { bar.largeTitleTextAttributes = [.font: large] }
        if let small = font(17, .headline) { bar.titleTextAttributes = [.font: small] }
    }
}

extension Font {
    static func display(_ size: CGFloat, relativeTo style: TextStyle) -> Font { .custom(SmidviType.face, size: size, relativeTo: style) }
}

/// The boards of the smithy wall.
struct Timber: View {
    var body: some View {
        SmidviPalette.wall.overlay {
            Canvas { context, size in
                var x: CGFloat = 64
                while x < size.width {
                    context.fill(Path(CGRect(x: x, y: 0, width: 1, height: size.height)), with: .color(.black.opacity(0.28)))
                    x += 64
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// A bar with heat running through it, for waiting. It stands still when the device asks for less motion.
struct HeatLine: View {
    @Environment(\.accessibilityReduceMotion) private var still
    var body: some View {
        TimelineView(.animation(minimumInterval: 1 / 30, paused: still)) { time in
            let at = still ? 0.5 : time.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.5) / 1.5 * 1.8 - 0.4
            LinearGradient(stops: [
                .init(color: SmidviPalette.mark.opacity(0.26), location: min(max(at - 0.4, 0), 1)),
                .init(color: SmidviPalette.mark.opacity(1 - min(abs(at - min(max(at, 0), 1)) * 1.85, 0.74)), location: min(max(at, 0), 1)),
                .init(color: SmidviPalette.mark.opacity(0.26), location: min(max(at + 0.4, 0), 1)),
            ], startPoint: .leading, endPoint: .trailing)
        }
        .frame(width: 48, height: 4)
        .clipShape(RoundedRectangle(cornerRadius: 1))
        .accessibilityHidden(true)
    }
}

/// The smithy at night. The hammer falls twice, and then there is a pause.
struct ForgeScene: View {
    @Environment(\.accessibilityReduceMotion) private var still
    @State private var opened = Date()

    private static func picture(_ name: String, _ kind: String) -> UIImage? {
        Bundle.main.path(forResource: name, ofType: kind).flatMap(UIImage.init(contentsOfFile:))
    }
    private static let room = picture("smithy", "jpg")
    private static let hammer = picture("hammer", "png")
    private static let sparks = picture("sparks", "png")

    /// One round takes five seconds: the blows fall at 0.65 and 1.35.
    private struct Pose {
        var angle = 0.0
        var reach = 1.0
        var light = 1.0

        init(_ t: Double) {
            func ease(_ x: Double) -> Double { let k = min(max(x, 0), 1); return k * k * (3 - 2 * k) }
            func drop(_ x: Double) -> Double { let k = min(max(x, 0), 1); return k * k * k }
            switch t {
            case ..<0.4: angle = 38 * ease(t / 0.4)
            case ..<0.65: angle = 38 * (1 - drop((t - 0.4) / 0.25))
            case ..<1.1: angle = 36 * ease((t - 0.65) / 0.45)
            case ..<1.35: angle = 36 * (1 - drop((t - 1.1) / 0.25))
            default: angle = 0
            }
            let since = t < 0.65 ? t + 3.65 : t < 1.35 ? t - 0.65 : t - 1.35
            reach = 0.3 + 0.9 * (1 - pow(1 - min(since / 0.9, 1), 2))
            light = max(0, 1 - since / (t >= 1.35 || t < 0.65 ? 2.2 : 0.6))
        }
    }

    var body: some View {
        GeometryReader { space in
            TimelineView(.animation(minimumInterval: 1 / 60, paused: still)) { time in
                let pose = still ? Pose(1.9) : Pose(max(0, time.date.timeIntervalSince(opened)).truncatingRemainder(dividingBy: 5))
                ZStack {
                    layer(Self.room, in: space.size)
                    layer(Self.sparks, in: space.size)
                        .scaleEffect(pose.reach, anchor: anchor(-14, 184, in: space.size))
                        .opacity(pose.light)
                    layer(Self.hammer, in: space.size)
                        .rotationEffect(.degrees(pose.angle), anchor: anchor(256, 103, in: space.size))
                }
            }
            .frame(width: space.size.width, height: space.size.height)
            .clipped()
        }
        .accessibilityHidden(true)
        .onAppear { opened = Date() }
    }

    /// Every picture shows the same part of the drawing: 1440 wide and 720 high, from (-720, -280).
    @ViewBuilder
    private func layer(_ image: UIImage?, in size: CGSize) -> some View {
        if let image {
            Image(uiImage: image).resizable().scaledToFill().frame(width: size.width, height: size.height)
        }
    }

    /// A point of the drawing, as a part of the view that it fills.
    private func anchor(_ x: CGFloat, _ y: CGFloat, in size: CGSize) -> UnitPoint {
        let k = max(size.width / 1440, size.height / 720)
        return UnitPoint(x: 0.5 + x * k / max(size.width, 1), y: 0.5 + (y - 80) * k / max(size.height, 1))
    }
}
