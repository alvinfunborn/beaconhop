# Website image sources

All six UI screenshots are captures of BeaconHop's actual React interface in
development preview mode, with synthetic windows and content. They demonstrate
the interface, not native OS acceptance, a real browser profile or a user's
private workspace. The page labels them as previews with example content.
They are not AI-generated screenshots.

`sb-controls.webp` is a detail crop of Screen Buoy's already-public
`docs/hints.png`, resized to 1500 pixels wide. It shows a real standalone native
SB session. The page explicitly distinguishes it from the interactive handoff
illustration, which is a schematic rather than a native integration recording.

| Asset | Source |
| --- | --- |
| `windows.webp` | `logs/focus-sign-20261105/hint-states.png`, existing overview UI fixture |
| `desktops.webp` | `logs/navigation-desktops.png`, existing desktop UI fixture |
| `tabs.webp` | `logs/website-20261213/tabs.jpg`, current browser-tab UI with distinct hints |
| `editors.webp` | `logs/website-20261213/editors.jpg`, current text presentation with example paths |
| `shortcuts.webp` | `logs/website-20261213/shortcuts.jpg`, current settings UI |
| `screen-buoy.webp` | `logs/website-20261213/screen-buoy.jpg`, current integration settings UI |
| `screen-buoy.png` | `public/screen-buoy.png`, existing companion app icon |

The original `logs/` files are ignored local artifacts. To reproduce the four
current captures, run `node scripts/website-preview.mjs` from the repository root:

- Tabs: `http://127.0.0.1:1438/?preview=1&view=switcher&layer=tabs`
- Editors: append `&scene=editors` to the tabs URL.
- Shortcuts: `http://127.0.0.1:1438/?preview=1&sb=ready`
- Integration: in that settings preview, open Screen Buoy, enable the integration,
  check the simulated connection and save. Return to its heading before capture.

The local-only Vite transform supplies example content without modifying app
source or production builds. Images are WebP-compressed without changing the UI.
The Attend preview is the public console screenshot from alvinfunborn.github.io/site/assets/attend.jpg. It uses synthetic sessions.
