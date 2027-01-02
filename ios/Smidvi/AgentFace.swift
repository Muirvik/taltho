// The faces of the agents: the same figures, rhythm and accessories as web/src/face.rs.
// The drawings are in FaceArt.swift.

import SwiftUI

/// What the id of an agent decides: its figure when nobody chose one, its eyes
/// and its own rhythm. Same dice as the web app.
struct FaceTraits: Equatable {
    let body: Int
    let gap: CGFloat
    let tall: CGFloat
    let eyes: Int
    let blink: Double
    let blinkLate: Double
    let look: Double
    let lookLate: Double
    let quirk: Int
    let tilt: Double
    let pace: Double
    let paceLate: Double

    init(id: String) {
        var n: UInt32 = 0x811c_9dc5
        for b in id.utf8 { n = (n ^ UInt32(b)) &* 0x0100_0193 }
        func dice(_ most: UInt32) -> UInt32 {
            n = n &* 1_664_525 &+ 1_013_904_223
            return (n >> 16) % most
        }
        _ = dice(9)
        body = Int(dice(UInt32(FaceArt.shapes.count)))
        gap = 2.5 + CGFloat(dice(3)) * 0.35
        tall = 0.94 + CGFloat(dice(3)) * 0.06
        eyes = Int(dice(UInt32(FaceArt.eyes.count)))
        let blinkMs = 7600 + dice(7300)
        blink = Double(blinkMs) / 1000
        blinkLate = Double(dice(blinkMs)) / 1000
        let lookMs = 13100 + dice(6700)
        look = Double(lookMs) / 1000
        lookLate = Double(dice(lookMs)) / 1000
        quirk = Int(dice(3))
        tilt = Double(dice(7)) - 3
        let paceMs = 17300 + dice(9100)
        pace = Double(paceMs) / 1000
        paceLate = Double(dice(paceMs)) / 1000
    }
}

/// How the face stands at one moment. Without a time it rests.
struct FacePose: Equatable {
    var left: CGFloat = 1
    var right: CGFloat = 1
    var look = CGPoint.zero
    var turn: Double = 0
    var lift: CGFloat = 0
    var wide: CGFloat = 1
    var high: CGFloat = 1
    var sway: Double = 0
    var crest: Double = 0
    var glow: Double = 0.55

    init() {}

    init(_ traits: FaceTraits, at time: Double, busy: Bool) {
        func part(_ length: Double, _ late: Double) -> Double {
            let p = ((time + late) / length).truncatingRemainder(dividingBy: 1)
            return p < 0 ? p + 1 : p
        }
        func wave(_ length: Double) -> Double { sin((time + traits.paceLate) / length * 2 * .pi) }

        let b = part(traits.blink, traits.blinkLate)
        let shut = Self.dip(b, at: 0.99, half: 0.01)
        left = shut
        right = shut
        if traits.quirk == 0 { left = min(shut, Self.dip(b, at: 0.96, half: 0.01)); right = left }
        if traits.quirk == 1 { right = min(shut, Self.dip(b, at: 0.48, half: 0.02)) }

        if busy {
            // Reads line after line, and rocks along.
            look = CGPoint(x: 2.3 * wave(2.1), y: 0.5 + 0.6 * wave(1.05))
            turn = 2.5 * wave(1.6)
            lift = CGFloat(abs(wave(1.6))) * 1.4
            wide = 1 + CGFloat(wave(0.8)) * 0.02
            high = 1 - CGFloat(wave(0.8)) * 0.02
            sway = 3 * wave(0.8)
            crest = 5 * wave(0.8)
            glow = 0.75 + 0.2 * wave(1.6)
            return
        }
        let l = part(traits.look, traits.lookLate)
        look = Self.glance(l)
        let breath = CGFloat(wave(4.6)) * 0.012
        wide = 1 + breath
        high = 1 - breath
        glow = 0.55 + 0.12 * wave(4.6)
        crest = 3 * wave(5.2)
        // Now and then a little hop, tilt or stretch.
        let g = part(traits.pace, traits.paceLate)
        if g > 0.94 {
            let k = (g - 0.94) / 0.06
            let bump = sin(k * .pi)
            switch traits.quirk {
            case 0:
                lift = CGFloat(abs(sin(k * 2 * .pi))) * 3
            case 1:
                turn = 9 * bump
            default:
                high = 1 + CGFloat(bump) * 0.07
                wide = 1 - CGFloat(bump) * 0.04
            }
        }
    }

    private static func dip(_ p: Double, at middle: Double, half: Double) -> CGFloat {
        let far = abs(p - middle)
        return far >= half ? 1 : CGFloat(0.08 + 0.92 * far / half)
    }

    private static func glance(_ p: Double) -> CGPoint {
        let stops: [(Double, Double, Double)] = [
            (0, 0, 0), (0.62, 0, 0), (0.65, 2.2, -0.7), (0.71, 2.2, -0.7),
            (0.74, -1.9, 0.5), (0.79, -1.9, 0.5), (0.82, 0, 0), (1, 0, 0),
        ]
        guard let i = stops.firstIndex(where: { $0.0 >= p }), i > 0 else { return .zero }
        let (a, b) = (stops[i - 1], stops[i])
        let k = (p - a.0) / (b.0 - a.0)
        let e = k * k * (3 - 2 * k)
        return CGPoint(x: a.1 + (b.1 - a.1) * e, y: a.2 + (b.2 - a.2) * e)
    }
}

/// The colours of one face. A colour of one's own gets mixed ones, as on the web.
struct FaceTint {
    let top, middle, low, rim, trimTop, trimLow: Color

    init(hex: String) {
        if let c = FaceArt.tints[hex.lowercased()] {
            let all = c.map { SmidviPalette.fromHex($0) }
            (top, middle, low) = (all[0], all[1], all[2])
            (rim, trimTop, trimLow) = (all[3], all[4], all[5])
            return
        }
        let own = Self.parts(hex) ?? [0x8b, 0x8f, 0x98]
        func mix(_ k: Double, _ other: [Double]) -> Color {
            let c = zip(own, other).map { ($0 * k + $1 * (1 - k)) / 255 }
            return Color(.sRGB, red: c[0], green: c[1], blue: c[2])
        }
        let white: [Double] = [255, 255, 255]
        top = mix(0.48, [0x12, 0x08, 0x1f])
        middle = mix(1, white)
        low = mix(0.5, white)
        rim = mix(0.24, white)
        trimTop = SmidviPalette.fromHex("#ffe070")
        trimLow = SmidviPalette.fromHex("#f08a1c")
    }

    init(_ agent: Agent) {
        self.init(hex: agent.color.isEmpty ? SmidviPalette.defaultAgentHex(for: agent.id) : agent.color)
    }

    private static func parts(_ hex: String) -> [Double]? {
        guard hex.count == 7, hex.hasPrefix("#"), let n = UInt32(hex.dropFirst(), radix: 16) else { return nil }
        return [Double(n >> 16 & 255), Double(n >> 8 & 255), Double(n & 255)]
    }

    /// The colour of a piece in the drawings.
    func ink(_ name: String) -> Color {
        switch name {
        case "t1": return trimTop
        case "t2": return trimLow
        case "r": return rim
        default: return SmidviPalette.fromHex(name)
        }
    }

    /// The colour of the body, for a swatch.
    var fill: LinearGradient {
        LinearGradient(stops: stops, startPoint: .top, endPoint: .bottom)
    }

    var stops: [Gradient.Stop] {
        [.init(color: top, location: 0.06), .init(color: middle, location: 0.56), .init(color: low, location: 1)]
    }
}

private struct MovingFacesKey: EnvironmentKey {
    static let defaultValue = true
}

extension EnvironmentValues {
    /// The owner's own choice under Preferences.
    var movingFaces: Bool {
        get { self[MovingFacesKey.self] }
        set { self[MovingFacesKey.self] = newValue }
    }
}

struct AgentFaceView: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.movingFaces) private var movingFaces

    let agent: Agent
    var size: CGFloat = 38
    var busy: Bool = false
    /// Old messages keep still, so that a long chat stays light.
    var still: Bool = false

    private var moves: Bool { movingFaces && !reduceMotion && !still }

    var body: some View {
        let traits = FaceTraits(id: agent.id)
        let tint = FaceTint(agent)
        TimelineView(.animation(minimumInterval: busy ? 1.0 / 30 : 1.0 / 20, paused: !moves)) { line in
            let pose = moves
                ? FacePose(traits, at: line.date.timeIntervalSinceReferenceDate, busy: busy)
                : FacePose()
            // The canvas is larger than the face, for a hat and the glow.
            Canvas { context, canvas in
                draw(&context, canvas, traits, pose, tint)
            }
            .frame(width: size * 1.7, height: size * 1.7)
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    private func draw(_ context: inout GraphicsContext, _ canvas: CGSize, _ traits: FaceTraits, _ pose: FacePose, _ tint: FaceTint) {
        let unit = size / 40
        context.translateBy(x: (canvas.width - size) / 2, y: (canvas.height - size) / 2)
        context.scaleBy(x: unit, y: unit)
        let worn = agent.worn
        if worn.isHat {
            context.translateBy(x: 2, y: 3.8)
            context.scaleBy(x: 0.9, y: 0.9)
        }
        // It stands on the ground: turn and stretch from its feet.
        context.translateBy(x: 20, y: 37 - pose.lift)
        context.rotate(by: .degrees(pose.turn))
        context.scaleBy(x: pose.wide, y: pose.high)
        context.translateBy(x: -20, y: -37)

        let shape = FaceArt.shapes.first { $0.figure == agent.figure } ?? FaceArt.shapes[traits.body]
        let round = StrokeStyle(lineWidth: 1, lineCap: .round, lineJoin: .round)
        func edge(_ width: CGFloat) -> StrokeStyle {
            var style = round
            style.lineWidth = width
            return style
        }
        if agent.glow {
            context.drawLayer { light in
                light.addFilter(.blur(radius: 4.5 * unit))
                light.opacity = pose.glow
                light.translateBy(x: 20, y: 20)
                light.scaleBy(x: 1.16, y: 1.16)
                light.translateBy(x: -20, y: -20)
                light.fill(shape.body, with: .color(tint.middle))
            }
        }
        paint(context, shape.behind, tint)
        context.stroke(shape.body, with: .color(tint.middle.opacity(0.34)), style: edge(3))
        context.fill(shape.body, with: .linearGradient(
            Gradient(stops: tint.stops), startPoint: CGPoint(x: 20, y: 4), endPoint: CGPoint(x: 20, y: 37)
        ))
        var shine = context
        shine.translateBy(x: 20, y: 21)
        shine.scaleBy(x: 0.93, y: 0.93)
        shine.translateBy(x: -20, y: -21)
        shine.stroke(shape.body, with: .color(tint.rim.opacity(0.22)), style: edge(2.4))
        context.stroke(shape.body, with: .color(tint.rim.opacity(0.95)), style: edge(1.1))
        paint(context, shape.over, tint)
        if !worn.isHat {
            var crest = context
            crest.translateBy(x: 20, y: 10)
            crest.rotate(by: .degrees(pose.crest))
            crest.translateBy(x: -20, y: -10)
            paint(crest, shape.crest, tint)
        }

        var look = context
        look.translateBy(x: 20 + pose.look.x, y: 20 + pose.look.y)
        look.rotate(by: .degrees(traits.tilt))
        look.translateBy(x: -20, y: -20)
        let eye = FaceArt.eyes[traits.eyes]
        for (side, open) in [(-1.0, pose.left), (1.0, pose.right)] {
            var one = look
            one.translateBy(x: 20 + side * (eye.0 + traits.gap), y: shape.eyes)
            one.scaleBy(x: 1, y: open)
            one.rotate(by: .degrees(eye.2))
            let high = eye.1 * traits.tall
            one.fill(Path(ellipseIn: CGRect(x: -eye.0, y: -high, width: eye.0 * 2, height: high * 2)), with: .color(Self.white))
        }

        var extra = worn.isOnEyes ? look : context
        if worn.isHat {
            extra.translateBy(x: 20, y: shape.hat.0 + 10)
            extra.scaleBy(x: shape.hat.1, y: shape.hat.1)
            extra.translateBy(x: -20, y: -10)
        } else {
            switch worn {
            case .glasses, .shades: extra.translateBy(x: 0, y: shape.eyes - 20)
            case .headphones: extra.translateBy(x: 0, y: max(0, shape.eyes - 21.5))
            case .flower: extra.translateBy(x: 0, y: shape.hat.0)
            default: break
            }
        }
        if !worn.isOnEyes {
            extra.translateBy(x: 20, y: 12)
            extra.rotate(by: .degrees(pose.sway))
            extra.translateBy(x: -20, y: -12)
        }
        paint(extra, FaceArt.drawings[worn] ?? [], tint)
    }

    private static let white = SmidviPalette.fromHex("#fffdf7")

    /// Each piece has a colour that runs from top to bottom.
    private func paint(_ context: GraphicsContext, _ layers: [FaceArt.Layer], _ tint: FaceTint) {
        for layer in layers {
            var piece = context
            piece.opacity = layer.seen
            let flat = layer.top == layer.low
            let fill: GraphicsContext.Shading = flat ? .color(tint.ink(layer.top)) : .linearGradient(
                Gradient(colors: [tint.ink(layer.top), tint.ink(layer.low)]),
                startPoint: CGPoint(x: 20, y: layer.box.minY), endPoint: CGPoint(x: 20, y: layer.box.maxY)
            )
            if layer.line > 0 {
                piece.stroke(layer.path, with: fill, style: StrokeStyle(lineWidth: layer.line, lineCap: .round, lineJoin: .round))
            } else {
                piece.fill(layer.path, with: fill)
                if !flat {
                    piece.stroke(layer.path, with: .color(.white.opacity(0.38)), style: StrokeStyle(lineWidth: 0.7, lineJoin: .round))
                }
            }
        }
    }
}

/// The faces of a room: four at most, or three and how many more there are.
struct RoomFaces: View {
    let agents: [Agent]
    var size: CGFloat = 52
    var busy: Bool = false

    var body: some View {
        Group {
            if agents.count <= 1 {
                AgentFaceView(agent: agents.first ?? Agent(), size: size, busy: busy)
            } else if agents.count == 2 {
                ZStack {
                    face(agents[0], size * 0.66).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    face(agents[1], size * 0.66).frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottomTrailing)
                }
            } else {
                let gap = size * 0.06
                let one = (size - gap) / 2
                let first = Array(agents.prefix(agents.count > 4 ? 3 : 4))
                LazyVGrid(columns: [GridItem(.fixed(one), spacing: gap), GridItem(.fixed(one))], spacing: gap) {
                    ForEach(first) { face($0, one) }
                    if agents.count > 4 {
                        Text("+\(min(agents.count - 3, 99))")
                            .font(.system(size: max(9, one * 0.46), weight: .bold))
                            .minimumScaleFactor(0.7)
                            .lineLimit(1)
                            .foregroundStyle(SmidviPalette.onAccent)
                            .frame(width: one, height: one * 0.84)
                            .background(SmidviPalette.accentFill, in: Capsule())
                    }
                }
            }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    private func face(_ agent: Agent, _ size: CGFloat) -> some View {
        AgentFaceView(agent: agent, size: size, busy: busy)
    }
}
