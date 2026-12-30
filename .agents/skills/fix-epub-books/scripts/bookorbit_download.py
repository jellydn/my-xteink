"""Download every book's primary EPUB from BookOrbit, read-only, and write library.json.

The server address comes from $BOOKORBIT_URL. The credential is a BookOrbit API key read from the
macOS keychain, so it never appears in a shell history or a thread. Create a key with Read only
access and the download permission, then store it once:

    security add-generic-password -s bookorbit-api-key -a "$USER" -w   # prompts for the key

Only GET requests are sent, and a read-only key makes the server refuse anything else.
library.json lists every book with its formats, so books without an EPUB are visible too.
Each download is checked against BookOrbit's KOReader hash.

usage: python3 -I bookorbit_download.py OUT_DIR   [$BOOKORBIT_KEYCHAIN_SERVICE, default bookorbit-api-key]
"""
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kohash import kohash  # noqa: E402

MISSES_BEFORE_STOP = 25  # book ids have gaps where books were deleted


def api_key():
    service = os.environ.get('BOOKORBIT_KEYCHAIN_SERVICE', 'bookorbit-api-key')
    return subprocess.run(['security', 'find-generic-password', '-s', service, '-w'],
                          check=True, capture_output=True, text=True).stdout.strip()


def get(base, key, path):
    req = urllib.request.Request(base + path, headers={'X-Api-Key': key}, method='GET')
    return urllib.request.urlopen(req, timeout=120)


def main(out_dir):
    base = os.environ['BOOKORBIT_URL'].rstrip('/')
    key = api_key()
    os.makedirs(out_dir, exist_ok=True)
    library, misses, book_id = [], 0, 0
    while misses < MISSES_BEFORE_STOP:
        book_id += 1
        try:
            book = json.load(get(base, key, f'/api/v1/books/{book_id}'))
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
            entry['file'] = {k: primary.get(k) for k in ('id', 'filename', 'absolutePath', 'sizeBytes', 'fileHash')}
            dst = os.path.join(out_dir, os.path.basename(primary['filename']))
            if not (os.path.exists(dst) and os.path.getsize(dst) == primary['sizeBytes']):
                with get(base, key, f"/api/v1/books/files/{primary['id']}/download") as r, open(dst + '.part', 'wb') as f:
                    while chunk := r.read(1 << 20):
                        f.write(chunk)
                os.replace(dst + '.part', dst)
            entry['file']['local'] = dst
            entry['file']['hash_ok'] = kohash(dst) == primary.get('fileHash')
            print(('ok  ' if entry['file']['hash_ok'] else 'HASH') + f" {book_id} {primary['filename']}")
        else:
            print(f"--  {book_id} {entry['title']} ({', '.join(entry['formats']) or 'no files'}; no EPUB)")
        library.append(entry)
    json.dump(library, open(os.path.join(out_dir, 'library.json'), 'w'), indent=1, ensure_ascii=False)


if __name__ == '__main__':
    main(sys.argv[1])
