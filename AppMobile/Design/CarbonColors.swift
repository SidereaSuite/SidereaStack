import SwiftUI

/// The bridge from the generated Carbon palettes (`Carbon.swift`, copied from SidereaDesign) to SwiftUI colors. Compiled into both
/// app targets (`project.yml`).
extension Color {
    init(_ carbon: CarbonColor) {
        self.init(.sRGB, red: carbon.red, green: carbon.green, blue: carbon.blue, opacity: carbon.alpha)
    }

    /// The color of one Carbon token. It follows the appearance: light or dark with the window on the Mac (the viewer runs dark), and the
    /// red-light palette in both apps while `CarbonMode.isRedlight` is set.
    /// `increased` holds the values for the system's "Increase Contrast" setting, which Carbon does not know: they are this app's own
    /// addition and written only in `Theme.Colors`.
    static func carbon(_ token: KeyPath<CarbonPalette, CarbonColor>, increased: IncreasedContrast? = nil) -> Color {
        dynamic(
            light: CarbonPalette.light[keyPath: token], dark: CarbonPalette.dark[keyPath: token], increased: increased,
            redlight: CarbonPalette.redlight[keyPath: token]
        )
    }

    /// A color only this app has (frame kinds, module icons). It follows the same rules as a Carbon token: a value per appearance, and in
    /// red light it falls onto the red of the token `redlight`. The values are written only in `Theme.Colors`.
    static func own(light: UInt32, dark: UInt32, increased: IncreasedContrast? = nil, redlight: KeyPath<CarbonPalette, CarbonColor>) -> Color {
        dynamic(light: CarbonColor(light), dark: CarbonColor(dark), increased: increased, redlight: CarbonPalette.redlight[keyPath: redlight])
    }

    private static func dynamic(light: CarbonColor, dark: CarbonColor, increased: IncreasedContrast?, redlight: CarbonColor) -> Color {
        #if os(macOS)
        return Color(nsColor: NSColor(name: nil) { appearance in
            if CarbonMode.isRedlight { return NSColor(redlight) }
            let names: [NSAppearance.Name] = [.aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua]
            switch appearance.bestMatch(from: names) {
            case .darkAqua: return NSColor(dark)
            case .accessibilityHighContrastAqua: return NSColor(increased?.light ?? light)
            case .accessibilityHighContrastDarkAqua: return NSColor(increased?.dark ?? dark)
            default: return NSColor(light)
            }
        })
        #else
        return Color(uiColor: UIColor { _ in UIColor(CarbonMode.isRedlight ? redlight : dark) })
        #endif
    }
}

/// Whether the red-light palette replaces the others. A color reads it each time it resolves, so after a change the views have to resolve their
/// colors again: the Mac app switches the appearance for that (`AppAppearanceModifier`), the viewer builds its views anew (`RootView`).
enum CarbonMode {
    /// Written on the main thread only, when the setting changes; read wherever a color resolves.
    nonisolated(unsafe) static var isRedlight = false
}

/// The two values a color takes with "Increase Contrast" on, as 0xRRGGBB.
struct IncreasedContrast: Sendable {
    let light: CarbonColor
    let dark: CarbonColor

    init(light: UInt32, dark: UInt32) {
        self.light = CarbonColor(light)
        self.dark = CarbonColor(dark)
    }
}

extension Animation {
    /// Fading in and out (`dur`), and a change of state such as hover or a toggle (`dur-fast`), both with the Carbon curve. Movement that
    /// carries no information is left out under "Reduce Motion" by the view that animates.
    static let carbon = Animation.carbon(duration: CarbonMotion.dur)
    static let carbonFast = Animation.carbon(duration: CarbonMotion.durFast)

    private static func carbon(duration: Double) -> Animation {
        switch CarbonMotion.ease {
        case .linear: .linear(duration: duration)
        case .easeIn: .easeIn(duration: duration)
        case .easeOut: .easeOut(duration: duration)
        case .easeInOut: .easeInOut(duration: duration)
        }
    }
}

extension View {
    /// The one shadow of the design, for what floats above the window. SwiftUI's radius is half a CSS blur.
    func carbonShadow() -> some View {
        shadow(color: Color(CarbonEffect.shadow.color), radius: CarbonEffect.shadow.blur / 2, x: CarbonEffect.shadow.x, y: CarbonEffect.shadow.y)
    }
}

extension CarbonColor {
    /// The color as CSS, for the pages the app writes itself.
    var css: String {
        let parts = [red, green, blue].map { Int(($0 * 255).rounded()) }
        return "rgba(\(parts[0]),\(parts[1]),\(parts[2]),\(alpha))"
    }
}

#if os(macOS)
extension NSColor {
    convenience init(_ carbon: CarbonColor) {
        self.init(srgbRed: carbon.red, green: carbon.green, blue: carbon.blue, alpha: carbon.alpha)
    }
}
#else
extension UIColor {
    convenience init(_ carbon: CarbonColor) {
        self.init(red: carbon.red, green: carbon.green, blue: carbon.blue, alpha: carbon.alpha)
    }
}
#endif
