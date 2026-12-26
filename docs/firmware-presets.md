# Firmware presets compiled 2026-12-21

Research by the device owner from official docs, release notes and community
feedback, specifically for the **X4 Classic**. These are starting points, not
settings physically tested on this unit, and not an officially published
optimal preset.

## Versions at the time of the research

| Firmware | Latest stable | Latest preview |
|---|---|---|
| [CrossPoint](https://github.com/crosspoint-reader/crosspoint-reader/releases) | 2.1.0 | — |
| [CrossInk](https://github.com/uxjulia/CrossInk/releases) | 2.0.0 | 2.1.0 RC2 |
| Licorice (stock) | 20261218 | — |

Both custom firmwares now support **single-pass anti-aliasing** on X4 Classic,
which improves page turns over older builds
([CrossPoint 2.1.0 notes](https://github.com/crosspoint-reader/crosspoint-reader/releases/tag/2.1.0)).

## Best reading settings

| Setting | CrossInk | CrossPoint |
|---|---|---|
| Font | **Bitter** | **Literata** |
| Font size | 13 pt | 14 pt |
| Line spacing | 100% | +20% |
| Word / character spacing | 0 | Default |
| Screen margins | 10 px | 10 px |
| Paragraph alignment | Left | Left |
| Hyphenation | On | On |
| Extra paragraph spacing | Off | Off |
| Embedded style | On | On |
| Publisher fonts | Ignore Body Font | Ignore Body Font |
| Text anti-aliasing | On | On |
| Focus reading | Off | Off |
| Images | Display | Display |
| Orientation | Portrait | Portrait |

CrossInk has finer typography controls: scalable 8–22 pt in 1 pt steps.
CrossPoint uses 12/14/16/18 pt for native TTF, with more sizes via `.cpfont`
packs ([CrossInk scalable fonts](https://crossink.dev/scalable-fonts.html)).

## Display and performance

| Setting | CrossInk | CrossPoint |
|---|---|---|
| Full refresh frequency | 10 pages | 10 pages |
| Dark mode | Off | Off |
| Sleep screen | Quick Resume | Quick Resume |
| Auto-sleep | 5 minutes | 5 minutes |
| UI theme | Dashboard | Lyra |
| Sunlight fading fix | Off | Off if available |
| Reading progress | Percentage | Percentage |
| Battery percentage | On | On |

If ghosting appears, drop the refresh interval to **5 pages**; if the display
stays clean, try **15**. Keep anti-aliasing **on** on current firmware: older
advice to disable it (see [ghosting.md](ghosting.md)) applied to earlier builds
and artifact reports that the 2.1 series addresses.

## CrossInk advanced typography

Under **Settings → Reader → Font Options**: Text Darkness **Dark**, TTF Hinting /
Weight / Slant / Stem Darkening **Default**, Guide Dots **Off**, Ruled Lines
**Off**. Adjust weight only if text is too thin or too heavy.

## Top five fonts

1. **Bitter** — sharp, high-contrast text.
2. **Literata** — long reading sessions.
3. **Bookerly** — Kindle-like reading (proprietary; use only if already licensed on the device, never redistribute font files).
4. **Lexend Deca** — clean sans-serif.
5. **Atkinson Hyperlegible** — maximum legibility.

The owner's first choices: **Bitter 13 pt on CrossInk**, **Literata 14 pt on
CrossPoint**. See [fonts-and-settings.md](fonts-and-settings.md) for install
paths and file limits.

## BookOrbit via OPDS and KOSync

Both firmwares can use the self-hosted BookOrbit library through OPDS and
KOReader-compatible progress sync. The desktop app's guided setup can write
both over Wi-Fi; see
[Sync with BookOrbit](desktop-app.md#sync-with-bookorbit-optional).

| Setting | Recommended value |
|---|---|
| OPDS server name | Book Orbit |
| OPDS URL | Copy from BookOrbit settings — keep it out of Git |
| Sync server type | KOSync |
| Sync server URL | Copy from BookOrbit settings — keep it out of Git |
| Document matching | Binary / file hash |
| Sync behaviour | Smart Sync |

**Important:** download the **original EPUB** from BookOrbit. Rewriting or
optimising it changes the hash, so BookOrbit may no longer identify the book —
see the caveat in [inky-tools.md](inky-tools.md). The owner supplied a private
endpoint but it is deliberately not recorded here; neither the URL nor any
credentials have been authenticated or tested from the X4C.

## Which firmware

| Priority | Recommendation |
|---|---|
| Typography customisation | CrossInk |
| Reading statistics | CrossInk |
| Minimalist reading | CrossPoint |
| Current stable release | CrossPoint |
| Bluetooth page turner | CrossPoint |
| BookOrbit integration | Both, via OPDS/KOSync |
| Official Xteink ecosystem | Licorice |

Owner's recommendation: **CrossInk 2.0.0 stable** for statistics, customisation,
dictionaries and self-hosted books; **CrossPoint 2.1.0** if a Bluetooth page
turner is used regularly.
