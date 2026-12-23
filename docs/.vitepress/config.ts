import { defineConfig, type DefaultTheme } from 'vitepress'

// Sidebars are kept per locale; a new page needs one entry in each.
const sidebarEn: DefaultTheme.Sidebar = [
  {
    text: 'Guide',
    items: [
      { text: 'Getting started', link: '/guide/getting-started' },
      { text: 'The window', link: '/guide/window' },
      { text: 'Stacking', link: '/guide/stacking' },
      { text: 'Analyze frames', link: '/guide/analyze' },
      { text: 'Masks', link: '/guide/masks' },
      { text: 'File formats', link: '/guide/file-formats' },
      { text: 'Open in GraXpert', link: '/guide/graxpert' },
      { text: 'Settings', link: '/guide/settings' },
      { text: 'iPhone and iPad', link: '/guide/ios' },
      { text: 'Accessibility', link: '/guide/accessibility' },
      { text: "What's new", link: '/whats-new' },
      { text: 'Third-party licenses', link: '/guide/licenses' },
    ],
  },
  {
    text: 'Modules',
    items: [
      { text: 'Overview', link: '/modules/' },
      { text: 'Debayer', link: '/modules/debayer' },
      { text: 'Crop', link: '/modules/crop' },
      { text: 'Rotate and Flip', link: '/modules/rotate' },
      { text: 'Bin and Scale', link: '/modules/resample' },
      { text: 'Channel Shift', link: '/modules/channel-shift' },
      { text: 'Gradient Removal', link: '/modules/gradient-removal' },
      { text: 'Background Neutralization', link: '/modules/background-neutralization' },
      { text: 'Color Calibration', link: '/modules/color-calibration' },
      { text: 'Deconvolution', link: '/modules/deconvolution' },
      { text: 'Histogram Stretch', link: '/modules/histogram-stretch' },
      { text: 'Arcsinh Stretch', link: '/modules/arcsinh-stretch' },
      { text: 'Curves', link: '/modules/curves' },
      { text: 'Invert', link: '/modules/invert' },
      { text: 'Luminance Combine', link: '/modules/luminance-combine' },
      { text: 'Saturation', link: '/modules/saturation' },
      { text: 'Green Removal', link: '/modules/green-removal' },
      { text: 'Noise Reduction', link: '/modules/noise-reduction' },
      { text: 'Unsharp Mask', link: '/modules/unsharp-mask' },
      { text: 'Star Reduction', link: '/modules/star-reduction' },
      { text: 'Remove Stars', link: '/modules/remove-stars' },
      { text: 'Recombine Stars', link: '/modules/star-recombine' },
    ],
  },
]

const sidebarDe: DefaultTheme.Sidebar = [
  {
    text: 'Anleitung',
    items: [
      { text: 'Erste Schritte', link: '/de/guide/getting-started' },
      { text: 'Das Fenster', link: '/de/guide/window' },
      { text: 'Stacking', link: '/de/guide/stacking' },
      { text: 'Frames analysieren', link: '/de/guide/analyze' },
      { text: 'Masken', link: '/de/guide/masks' },
      { text: 'Dateiformate', link: '/de/guide/file-formats' },
      { text: 'In GraXpert öffnen', link: '/de/guide/graxpert' },
      { text: 'Einstellungen', link: '/de/guide/settings' },
      { text: 'iPhone und iPad', link: '/de/guide/ios' },
      { text: 'Barrierefreiheit', link: '/de/guide/accessibility' },
      { text: 'Was ist neu', link: '/de/whats-new' },
      { text: 'Lizenzen von Drittanbietern', link: '/de/guide/licenses' },
    ],
  },
  {
    text: 'Module',
    items: [
      { text: 'Übersicht', link: '/de/modules/' },
      { text: 'Debayer', link: '/de/modules/debayer' },
      { text: 'Zuschneiden', link: '/de/modules/crop' },
      { text: 'Drehen und Spiegeln', link: '/de/modules/rotate' },
      { text: 'Binning und Skalieren', link: '/de/modules/resample' },
      { text: 'Kanalverschiebung', link: '/de/modules/channel-shift' },
      { text: 'Gradienten entfernen', link: '/de/modules/gradient-removal' },
      { text: 'Hintergrund neutralisieren', link: '/de/modules/background-neutralization' },
      { text: 'Farbkalibrierung', link: '/de/modules/color-calibration' },
      { text: 'Dekonvolution', link: '/de/modules/deconvolution' },
      { text: 'Histogram Stretch', link: '/de/modules/histogram-stretch' },
      { text: 'Arcsinh Stretch', link: '/de/modules/arcsinh-stretch' },
      { text: 'Kurven', link: '/de/modules/curves' },
      { text: 'Invertieren', link: '/de/modules/invert' },
      { text: 'Luminanz kombinieren', link: '/de/modules/luminance-combine' },
      { text: 'Sättigung', link: '/de/modules/saturation' },
      { text: 'Grünstich entfernen', link: '/de/modules/green-removal' },
      { text: 'Rauschreduzierung', link: '/de/modules/noise-reduction' },
      { text: 'Unscharf maskieren', link: '/de/modules/unsharp-mask' },
      { text: 'Sterne verkleinern', link: '/de/modules/star-reduction' },
      { text: 'Sterne entfernen', link: '/de/modules/remove-stars' },
      { text: 'Sterne einsetzen', link: '/de/modules/star-recombine' },
    ],
  },
]

export default defineConfig({
  title: 'Siderea Stack',
  description: 'Stacking and processing astrophotography images on macOS, Windows and Linux.',
  cleanUrls: true,
  lastUpdated: true,
  appearance: 'force-dark',
  // README.md documents how to write the docs and release.md how to cut a release of the app (SIDEREA-262); neither is a page.
  srcExclude: ['README.md', 'release.md'],
  // The website lives at docs.siderea.de; the hostname makes the generated sitemap.xml absolute.
  sitemap: { hostname: 'https://docs.siderea.de' },
  head: [['link', { rel: 'icon', type: 'image/svg+xml', href: '/logo.svg' }]],

  locales: {
    root: {
      label: 'English',
      lang: 'en',
      themeConfig: {
        nav: [
          { text: 'Guide', link: '/guide/getting-started' },
          { text: 'Modules', link: '/modules/' },
          { text: "What's new", link: '/whats-new' },
        ],
        sidebar: sidebarEn,
      },
    },
    de: {
      label: 'Deutsch',
      lang: 'de',
      link: '/de/',
      description: 'Astrofotos stacken und bearbeiten auf macOS, Windows und Linux.',
      themeConfig: {
        nav: [
          { text: 'Anleitung', link: '/de/guide/getting-started' },
          { text: 'Module', link: '/de/modules/' },
          { text: 'Was ist neu', link: '/de/whats-new' },
        ],
        sidebar: sidebarDe,
        outline: { label: 'Auf dieser Seite' },
        docFooter: { prev: 'Zurück', next: 'Weiter' },
        lastUpdated: { text: 'Zuletzt aktualisiert' },
        langMenuLabel: 'Sprache',
        returnToTopLabel: 'Nach oben',
        sidebarMenuLabel: 'Menü',
        skipToContentLabel: 'Zum Inhalt springen',
        // The in-app help serves this page for a broken link; the defaults are English.
        notFound: {
          title: 'SEITE NICHT GEFUNDEN',
          quote: 'Diesen Link gibt es nicht (mehr). Vielleicht wurde die Seite verschoben oder umbenannt.',
          linkLabel: 'zur Startseite',
          linkText: 'Zur Startseite',
        },
      },
    },
  },

  themeConfig: {
    logo: '/logo.svg',
    search: {
      provider: 'local',
      options: {
        locales: {
          de: {
            translations: {
              button: { buttonText: 'Suchen', buttonAriaLabel: 'Suchen' },
              modal: {
                noResultsText: 'Keine Treffer für',
                resetButtonTitle: 'Suche zurücksetzen',
                footer: { selectText: 'auswählen', navigateText: 'wechseln', closeText: 'schließen' },
              },
            },
          },
        },
      },
    },
    outline: [2, 3],
  },
})
