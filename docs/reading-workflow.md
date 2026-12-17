# Reading workflow

Status: proposed; end-to-end validation awaits the X4C.

1. Import legally obtained EPUB files into [Calibre](https://calibre-ebook.com/) on macOS. Maintain metadata and back up the library.
2. Transfer the same test EPUB by supported USB or SD-card methods. Check each reader's format support; convert to AZW3 for the native Kindle reader when needed.
3. Verify rendering, chapter navigation and progress persistence offline.
4. Evaluate optional OPDS delivery from a trusted local Calibre content server. Confirm client and authentication support for the exact installed firmware before enabling it.
5. Evaluate reading-progress synchronization separately. KOSync-compatible progress, annotations and bookmarks are not necessarily interchangeable across readers or EPUB editions.
6. Back up device-specific reading state before switching firmware. Restore only compatible files.

Avoid exposing a local content server to the public internet. Keep private configuration, credentials, books and reading history outside Git. Use manual transfer as the baseline before adding automation.

See [book management](book-management.md) and [performance protocol](../experiments/reading-performance.md).
