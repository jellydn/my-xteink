# Reading workflow

How the owner gets books onto the X4 Classic and reads them, on CrossInk 2.1.0 RC-2. Each step
links to its test record.

1. **Keep the books in BookOrbit.** Use legally obtained EPUB files. CrossInk opens EPUB, XTC and
   TXT; it cannot open MOBI, AZW or PDF. Keep a backup of the library.
2. **Connect the reader to BookOrbit** with the XTEINK Desktop guided step: BookOrbit becomes the
   OPDS catalog and the KOSync server. Tested on 2026-12-26
   ([desktop-app.md](desktop-app.md#sync-with-bookorbit-optional)).
3. **Check new books before reading them.** Run the
   [fix-epub-books](../.agents/skills/fix-epub-books/SKILL.md) skill: it finds PDF conversions,
   images that render blank and text that the fonts cannot show, and renders pages in the CrossInk
   simulator with the reader's settings. Fix only what is broken in the render.
4. **Put the same file on the card and in BookOrbit.** KOSync matches a book by its file hash, so
   a fixed copy must replace the file in both places. Back up both originals first. Do not let the
   reader's **Optimize EPUB** rewrite a synced book, for the same reason.
5. **Read with the recommended settings:** Merriweather or Bitter GF at 16 pt, Justify, Extra
   Paragraph Spacing on, and Noto Sans JP on each Japanese book
   ([fonts-and-settings.md](fonts-and-settings.md#recommended-reading-settings)).
6. **Sync progress** with **Sync Book** in the reader menu. KOSync carries the position only, not
   highlights or bookmarks.
7. **Back up the reader before switching firmware** with the desktop app's whole-setup backup:
   flash, settings, fonts, dictionaries and sleep images. Reading positions and stats are in
   `/.crosspoint/` on the card, so copy that folder too. Restore only compatible files.

Keep a local content server off the public internet. Keep credentials, books and reading history
out of Git.

Records: [book fixes and typography](../experiments/x4c-book-fixes-and-typography.md) ·
[book management](book-management.md) · [performance protocol](../experiments/reading-performance.md).
