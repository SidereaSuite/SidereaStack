// Copied from SidereaDesign 13a9ac3 by scripts/sync-carbon.sh.
// Siderea Carbon — generated from tokens/carbon.json by scripts/build.ts. Do not edit.
// swiftlint:disable all
import CoreGraphics

/// A colour as plain sRGB data, so views and renderers read the same values.
struct CarbonColor: Sendable, Equatable {
    let red: Double
    let green: Double
    let blue: Double
    let alpha: Double

    init(_ rgb: UInt32, alpha: Double = 1) {
        red = Double((rgb >> 16) & 0xFF) / 255
        green = Double((rgb >> 8) & 0xFF) / 255
        blue = Double(rgb & 0xFF) / 255
        self.alpha = alpha
    }
}

/// The themes: dark (Dunkel), light (Hell), redlight (Rotlicht).
enum CarbonTheme: String, CaseIterable, Sendable {
    case dark
    case light
    case redlight

    var palette: CarbonPalette {
        switch self {
        case .dark: .dark
        case .light: .light
        case .redlight: .redlight
        }
    }
}

/// Every colour token, for one theme.
struct CarbonPalette: Sendable, Equatable {
    /// Fensterhintergrund, Zwischenräume
    let bg: CarbonColor
    /// Werkzeugleiste, Statusleiste, Abschnittsköpfe
    let chrome: CarbonColor
    /// Seitenpanels, Dialoge
    let panel: CarbonColor
    /// Schaltflächen, Menüs, Karten
    let raised: CarbonColor
    /// Hover erhabener Elemente
    let raisedH: CarbonColor
    /// Eingabefelder, Diagrammflächen
    let field: CarbonColor
    /// Trennlinien zwischen Bereichen (dekorativ)
    let line: CarbonColor
    /// Rand von Feldern und Schaltflächen, mindestens 3:1
    let lineStrong: CarbonColor
    /// Beschriftungen und Werte
    let text: CarbonColor
    /// Unterüberschriften, Hinweise, Statusleiste
    let muted: CarbonColor
    /// Deaktivierte Bedienelemente (von der Kontrastregel ausgenommen)
    let off: CarbonColor
    /// Symbole im Ruhezustand
    let icon: CarbonColor
    /// Auswahl, die eine Primäraktion, Reglerknopf
    let accent: CarbonColor
    /// Hover von Akzentflächen
    let accentH: CarbonColor
    /// Text und Symbole auf Akzentflächen
    let onAccent: CarbonColor
    /// Akzent als Text oder Kontur auf einer Fläche
    let accentInk: CarbonColor
    /// Gewähltes Segment, markierte Zeile, Menü-Hover
    let accentSoft: CarbonColor
    /// Griffe von Reglern und Histogramm
    let knob: CarbonColor
    /// Erfolg; immer mit Wort oder Symbol
    let ok: CarbonColor
    /// Fehler und Zerstörendes; immer mit Wort oder Symbol
    let danger: CarbonColor
    /// Warnung; immer mit Wort oder Symbol
    let warning: CarbonColor
    /// Kurve Rotkanal (Bilddaten, keine Oberflächenfarbe)
    let chR: CarbonColor
    /// Kurve Grünkanal
    let chG: CarbonColor
    /// Kurve Blaukanal
    let chB: CarbonColor
    /// Kurve Helligkeit
    let chL: CarbonColor
    /// Zweite Datenreihe in Diagrammen und Marken am Bild; die erste Reihe ist der Akzent
    let series2: CarbonColor
    /// Fläche um das Bild; in jeder Erscheinung dunkel
    let canvas: CarbonColor
    /// Plaketten über dem Bild (Infozeile, Zoom-Anzeige)
    let canvasChrome: CarbonColor
    /// Rand der Plaketten über dem Bild
    let canvasLine: CarbonColor
    /// Text auf der Bildfläche
    let onCanvas: CarbonColor
    /// Zweittext auf der Bildfläche
    let onCanvasMuted: CarbonColor
    /// Bildfläche in der Vollbild-Präsentation: reines Schwarz
    let presentBg: CarbonColor
    /// Abdunklung des Fensters hinter einem Dialog
    let scrim: CarbonColor

    static let dark = CarbonPalette(
        bg: CarbonColor(0x202020),
        chrome: CarbonColor(0x262626),
        panel: CarbonColor(0x242424),
        raised: CarbonColor(0x333333),
        raisedH: CarbonColor(0x3c3c3c),
        field: CarbonColor(0x1a1a1a),
        line: CarbonColor(0x161616),
        lineStrong: CarbonColor(0x8b8681),
        text: CarbonColor(0xe8e3dc),
        muted: CarbonColor(0xb0aaa2),
        off: CarbonColor(0x6e6963),
        icon: CarbonColor(0xb3ada4),
        accent: CarbonColor(0xf0963c),
        accentH: CarbonColor(0xf5a95e),
        onAccent: CarbonColor(0x1a1105),
        accentInk: CarbonColor(0xf0963c),
        accentSoft: CarbonColor(0xf0963c, alpha: 0.18),
        knob: CarbonColor(0xfbe7cf),
        ok: CarbonColor(0x8fc26a),
        danger: CarbonColor(0xf08b81),
        warning: CarbonColor(0xf57c3a),
        chR: CarbonColor(0xff7a6e),
        chG: CarbonColor(0x8fc26a),
        chB: CarbonColor(0x7aa8f0),
        chL: CarbonColor(0xe8e3dc),
        series2: CarbonColor(0x7aa8f0),
        canvas: CarbonColor(0x141414),
        canvasChrome: CarbonColor(0x202020, alpha: 0.82),
        canvasLine: CarbonColor(0x3a3836),
        onCanvas: CarbonColor(0xe8e3dc),
        onCanvasMuted: CarbonColor(0xb0aaa2),
        presentBg: CarbonColor(0x000000),
        scrim: CarbonColor(0x000000, alpha: 0.5)
    )

    static let light = CarbonPalette(
        bg: CarbonColor(0xf2efea),
        chrome: CarbonColor(0xe9e5df),
        panel: CarbonColor(0xedeae4),
        raised: CarbonColor(0xffffff),
        raisedH: CarbonColor(0xf6f3ee),
        field: CarbonColor(0xffffff),
        line: CarbonColor(0xd6d1c9),
        lineStrong: CarbonColor(0x857e75),
        text: CarbonColor(0x2a2622),
        muted: CarbonColor(0x524e48),
        off: CarbonColor(0xa39d94),
        icon: CarbonColor(0x5e5850),
        accent: CarbonColor(0x995615),
        accentH: CarbonColor(0x874b10),
        onAccent: CarbonColor(0xffffff),
        accentInk: CarbonColor(0x844a12),
        accentSoft: CarbonColor(0x995615, alpha: 0.16),
        knob: CarbonColor(0xffffff),
        ok: CarbonColor(0x3e7222),
        danger: CarbonColor(0x92342c),
        warning: CarbonColor(0xa84915),
        chR: CarbonColor(0xc8423a),
        chG: CarbonColor(0x3e7222),
        chB: CarbonColor(0x2f62b8),
        chL: CarbonColor(0x2a2622),
        series2: CarbonColor(0x2f62b8),
        canvas: CarbonColor(0x141414),
        canvasChrome: CarbonColor(0x202020, alpha: 0.82),
        canvasLine: CarbonColor(0x3a3836),
        onCanvas: CarbonColor(0xe8e3dc),
        onCanvasMuted: CarbonColor(0xb0aaa2),
        presentBg: CarbonColor(0x000000),
        scrim: CarbonColor(0x000000, alpha: 0.5)
    )

    static let redlight = CarbonPalette(
        bg: CarbonColor(0x0a0000),
        chrome: CarbonColor(0x110201),
        panel: CarbonColor(0x160302),
        raised: CarbonColor(0x220604),
        raisedH: CarbonColor(0x2e0906),
        field: CarbonColor(0x070000),
        line: CarbonColor(0x3f0c08),
        lineStrong: CarbonColor(0xba321d),
        text: CarbonColor(0xff5a40),
        muted: CarbonColor(0xdb523b),
        off: CarbonColor(0x7a2418),
        icon: CarbonColor(0xd94931),
        accent: CarbonColor(0xff7a52),
        accentH: CarbonColor(0xff8f6c),
        onAccent: CarbonColor(0x1a0000),
        accentInk: CarbonColor(0xff7a52),
        accentSoft: CarbonColor(0xff7a52, alpha: 0.18),
        knob: CarbonColor(0xff7a52),
        ok: CarbonColor(0xd94b33),
        danger: CarbonColor(0xff8a66),
        warning: CarbonColor(0xff8a66),
        chR: CarbonColor(0xff5a40),
        chG: CarbonColor(0xff5a40),
        chB: CarbonColor(0xff5a40),
        chL: CarbonColor(0xff5a40),
        series2: CarbonColor(0xff5a40),
        canvas: CarbonColor(0x070000),
        canvasChrome: CarbonColor(0x0a0000, alpha: 0.6),
        canvasLine: CarbonColor(0x3f0c08),
        onCanvas: CarbonColor(0xff5a40),
        onCanvasMuted: CarbonColor(0xd94931),
        presentBg: CarbonColor(0x000000),
        scrim: CarbonColor(0x000000, alpha: 0.7)
    )
}

/// Sizes that depend on the platform: font sizes, radii, heights of controls.
enum CarbonDensity {
    /// Desktop
    enum Desktop {
        static let fs: CGFloat = 13
        static let fsS: CGFloat = 12
        static let fsXs: CGFloat = 11
        static let fsL: CGFloat = 18
        static let fsXl: CGFloat = 28
        static let fsText: CGFloat = 16
        static let r: CGFloat = 5
        static let rL: CGFloat = 7
        static let hBtn: CGFloat = 28
        static let hField: CGFloat = 24
        static let hRow: CGFloat = 28
        static let iconSize: CGFloat = 14
        static let switchW: CGFloat = 32
        static let switchH: CGFloat = 18
    }

    /// Touch
    enum Touch {
        static let fs: CGFloat = 17
        static let fsS: CGFloat = 15
        static let fsXs: CGFloat = 13
        static let fsL: CGFloat = 20
        static let fsXl: CGFloat = 28
        static let fsText: CGFloat = 17
        static let r: CGFloat = 10
        static let rL: CGFloat = 14
        static let hBtn: CGFloat = 44
        static let hField: CGFloat = 44
        static let hRow: CGFloat = 44
        static let iconSize: CGFloat = 20
        static let switchW: CGFloat = 51
        static let switchH: CGFloat = 31
    }
}

enum CarbonSpace {
    static let s2: CGFloat = 2
    static let s4: CGFloat = 4
    static let s6: CGFloat = 6
    static let s8: CGFloat = 8
    static let s12: CGFloat = 12
    static let s16: CGFloat = 16
    static let s24: CGFloat = 24
    static let s32: CGFloat = 32
}

enum CarbonSize {
    static let rPill: CGFloat = 999
    static let toolbar: CGFloat = 44
    static let status: CGFloat = 28
    static let side: CGFloat = 320
    static let measure: CGFloat = 816
    static let wNum: CGFloat = 64
    static let wMenu: CGFloat = 200
    static let wDialog: CGFloat = 460
    static let iconStroke: CGFloat = 1.5
    static let hairline: CGFloat = 1
    static let focusW: CGFloat = 2
    static let focusOffset: CGFloat = 1
}

struct CarbonShadow: Sendable, Equatable {
    let x: CGFloat
    let y: CGFloat
    let blur: CGFloat
    let color: CarbonColor
}

enum CarbonEffect {
    static let shadow = CarbonShadow(x: 0, y: 10, blur: 28, color: CarbonColor(0x000000, alpha: 0.45))
    static let blur: CGFloat = 6
    static let oPressed: Double = 0.7
    static let oDisabled: Double = 0.4
}

enum CarbonEasing: Sendable {
    case linear
    case easeIn
    case easeOut
    case easeInOut
}

/// Durations in seconds.
enum CarbonMotion {
    static let durFast: Double = 0.12
    static let dur: Double = 0.2
    static let ease: CarbonEasing = .easeOut
}

/// Font weights and line-height factors. The typeface is the system font and the system mono font.
enum CarbonFont {
    static let fw: Int = 400
    static let fwStrong: Int = 600
    static let lh: Double = 1.35
    static let lhText: Double = 1.55
}
