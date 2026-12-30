"""Download every book's primary EPUB from BookOrbit, read-only, and write library.json.

The server address comes from $BOOKORBIT_URL and must be https://. Set BOOKORBIT_ALLOW_HTTP=1 to
use http:// on localhost or a network you trust, because the key then travels in clear text.
The credential is a BookOrbit API key read from the macOS keychain, so it never appears in a
shell history or a thread. Create a key with Read only access and the download permission, then
store it once:

    security add-generic-password -s bookorbit-api-key -a "$USER" -w   # prompts for the key

Only GET requests are sent, and a read-only key makes the server refuse anything else. The key is
sent only to the origin of $BOOKORBIT_URL; a redirect to another origin stops the script.
library.json lists every book with its formats, so books without an EPUB are visible too.
Each download is saved as <book id>-<file name> and checked against BookOrbit's KOReader hash.

BookOrbit has no endpoint here that lists all books, so the script walks book ids from 1. Pass
--last-id with the highest book id (see the book's URL in BookOrbit) to stop there. Without it,
the walk stops after 25 missing ids in a row and warns that books after a longer gap are missed.

usage: python3 -I bookorbit_download.py OUT_DIR [--last-id N]   [$BOOKORBIT_KEYCHAIN_SERVICE, default bookorbit-api-key]
"""
import argparse
import json
import os
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kohash import kohash  # noqa: E402

MISSES_BEFORE_STOP = 25  # book ids have gaps where books were deleted


def api_key():
    service = os.environ.get('BOOKORBIT_KEYCHAIN_SERVICE', 'bookorbit-api-key')
    return subprocess.run(['security', 'find-generic-password', '-s', service, '-w'],
                          check=True, capture_output=True, text=True).stdout.strip()


def origin(url):
    u = urllib.parse.urlsplit(url)
    return u.scheme, u.hostname, u.port or {'http': 80, 'https': 443}.get(u.scheme)


def opener(base):
    """An opener that follows a redirect only within the origin of `base`, so the key header,
    which urllib copies to the new request, never reaches another host or scheme."""
    class SameOrigin(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            if origin(newurl) != origin(base):
                raise SystemExit(f'refusing a redirect to another origin: {newurl}')
            return super().redirect_request(req, fp, code, msg, headers, newurl)
    return urllib.request.build_opener(SameOrigin)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('out_dir')
    ap.add_argument('--last-id', type=int)
    args = ap.parse_args()
    base = os.environ['BOOKORBIT_URL'].rstrip('/')
    scheme = urllib.parse.urlsplit(base).scheme
    if scheme != 'https' and not (scheme == 'http' and os.environ.get('BOOKORBIT_ALLOW_HTTP') == '1'):
        raise SystemExit('BOOKORBIT_URL must start with https:// (set BOOKORBIT_ALLOW_HTTP=1 for a trusted http:// server)')
    key = api_key()
    web = opener(base)

    def get(path):
        return web.open(urllib.request.Request(base + path, headers={'X-Api-Key': key}, method='GET'), timeout=120)

    os.makedirs(args.out_dir, exist_ok=True)
    library, misses, book_id = [], 0, 0
    while (book_id < args.last_id) if args.last_id else misses < MISSES_BEFORE_STOP:
        book_id += 1
        try:
            book = json.load(get(f'/api/v1/books/{book_id}'))
        except urllib.error.HTTPError as e:
            if e.code != 404:
                raise
            misses += 1
            continue
        misses = 0
        files = book.get('files', [])
        primary = next((f for f in files if f.get('role') == 'primary'), None)
        entry = {'id': book_id, 'title': book.get('title'),
                 'formats': sorted({f.get('format') for f in files if f.get('format')}), 'file': None}
        if primary and primary.get('format') == 'epub':
            name = os.path.basename(primary.get('name') or primary.get('absolutePath') or f"{primary['id']}.epub")
            entry['file'] = {k: primary.get(k) for k in ('id', 'name', 'absolutePath', 'sizeBytes', 'fileHash')}
            # Books in different author folders can share a file name.
            dst = os.path.join(args.out_dir, f'{book_id}-{name}')
            if not (os.path.exists(dst) and os.path.getsize(dst) == primary.get('sizeBytes')):
                with get(f"/api/v1/books/files/{primary['id']}/download") as r, open(dst + '.part', 'wb') as f:
                    while chunk := r.read(1 << 20):
                        f.write(chunk)
                os.replace(dst + '.part', dst)
            entry['file']['local'] = dst
            entry['file']['hash_ok'] = kohash(dst) == primary.get('fileHash')
            print(('ok  ' if entry['file']['hash_ok'] else 'HASH') + f' {book_id} {name}')
        else:
            print(f"--  {book_id} {entry['title']} ({', '.join(entry['formats']) or 'no files'}; no EPUB)")
        library.append(entry)
    if not args.last_id:
        print(f'warning: stopped after {MISSES_BEFORE_STOP} missing ids after id {book_id - misses}; '
              'books after a longer gap are not listed. Pass --last-id to be sure.', file=sys.stderr)
    json.dump(library, open(os.path.join(args.out_dir, 'library.json'), 'w'), indent=1, ensure_ascii=False)


if __name__ == '__main__':
    main()
