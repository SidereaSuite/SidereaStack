import SwiftUI

/// The Carbon colors, from the generated palette the Mac app uses too (`Carbon.swift`, `Color.carbon`); the viewer runs dark, or in red light when that is switched on (`CarbonMode`).
enum Palette {
    static let bg = Color.carbon(\.bg)
    static let chrome = Color.carbon(\.chrome)
    static let panel = Color.carbon(\.panel)
    static let field = Color.carbon(\.field)
    static let line = Color.carbon(\.line)
    static let text = Color.carbon(\.text)
    static let muted = Color.carbon(\.muted)
    static let accent = Color.carbon(\.accent)
    static let onAccent = Color.carbon(\.onAccent)
    /// Behind the image; dark in both appearances.
    static let canvas = Color.carbon(\.canvas)
    static let warning = Color.carbon(\.warning)
    /// Plates over the image (status, histogram) and their outline.
    static let canvasChrome = Color.carbon(\.canvasChrome)
    static let canvasLine = Color.carbon(\.canvasLine)
    /// The three channel curves of the histogram, in the order red, green, blue.
    static let channels = [Color.carbon(\.chR), Color.carbon(\.chG), Color.carbon(\.chB)]
}
