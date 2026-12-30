"""Replace books on a mounted CrossInk SD card with fixed copies, and clear their stale caches.

CrossInk keys a book's cache folder by its path (/.crosspoint/epub_<FNV-1a 64 of the path>) and
keeps rendered images there, so a fixed file at the same path still shows the old broken images.
For each book this script:
1. backs up the card's file to BACKUP_DIR/books/<path on card> and its cache folder to
   BACKUP_DIR/cache/, once: a later run keeps the first backup,
2. copies the fixed file to a temporary name, checks its MD5, and renames it over the old one,
3. removes cached layouts, images and the chapter index (book.bin), which CrossInk rebuilds on the
   next open, and keeps reading stats, sync state, dictionary history and per-book settings.
   When the fixed book has the same reading order (spine), it also keeps the reading position;
   otherwise it removes it, so the book opens at the start. Before it writes, it records the
   cache folder and the position choice in BACKUP_DIR/pending-reset/, so a run that did not
   finish is completed the same way on the next run, even after book.bin is gone,
4. removes the macOS ._ files that the copy created.
--font copies an SD-card font family folder to /.fonts/ the same way.

It prints the plan and asks you to type "yes"; --yes skips the question, for use only after a
person approved this exact plan.

usage: python3 -I card_replace.py CARD BACKUP_DIR [--font FAMILY_DIR] [--yes] [FIXED.epub /path/on/card.epub ...]
"""
import argparse
import hashlib
import os
import shutil
import struct
import sys
import xml.etree.ElementTree as ET
import zipfile

KEEP_ALWAYS = ('stats_', 'stats.bin', 'sync.bin', 'dictionary_history.txt', 'reader_settings.bin')
KEEP_SAME_SPINE = ('progress',)
BOOK_CACHE_MAGIC = 0x425843FF  # CrossInk BookMetadataCache.cpp


def md5(path):
    h = hashlib.md5()
    with open(path, 'rb') as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def fnv1a64(text):
    h = 14695981039346656037
    for b in text.encode():
        h = ((h ^ b) * 1099511628211) & 0xFFFFFFFFFFFFFFFF
    return h


def package(path):
    """The parsed OPF package document of an EPUB."""
    z = zipfile.ZipFile(path)
    rootfile = ET.fromstring(z.read('META-INF/container.xml')).find('.//{*}rootfile')
    return ET.fromstring(z.read(rootfile.get('full-path')))


def spine(path):
    """Manifest hrefs in reading order; None for an itemref that names no manifest item."""
    pkg = package(path)
    hrefs = {i.get('id'): i.get('href') for i in pkg.iterfind('{*}manifest/{*}item')}
    return [hrefs.get(r.get('idref')) for r in pkg.iterfind('{*}spine/{*}itemref')]


def title(path):
    t = package(path).find('{*}metadata/{*}title')
    return t.text.strip() if t is not None and t.text else None


def book_bin_title(path):
    """The title stored in a CrossInk book.bin, or None when the header is not one we know."""
    with open(path, 'rb') as f:
        head = f.read(4096)
    # Header: magic u32, version u8, LUT offset u32, spine count u16, toc count u16, then the
    # title as a u32 length and its bytes.
    if len(head) < 17 or struct.unpack_from('<I', head)[0] != BOOK_CACHE_MAGIC:
        return None
    length = struct.unpack_from('<I', head, 13)[0]
    if 17 + length > len(head):
        return None
    return head[17:17 + length].decode('utf8', 'replace').strip()


def cache_dir(card, card_path, old_file):
    """The folder CrossInk uses now, or else the one legacy folder whose index has exactly this title."""
    root = os.path.join(card, '.crosspoint')
    folder = os.path.join(root, f'epub_{fnv1a64(card_path)}')
    if os.path.isdir(folder):
        return folder
    name = title(old_file)
    if not name or not os.path.isdir(root):
        return None
    hits = [os.path.join(root, d) for d in os.listdir(root)
            if d.startswith('epub_') and os.path.isfile(os.path.join(root, d, 'book.bin'))
            and book_bin_title(os.path.join(root, d, 'book.bin')) == name]
    return hits[0] if len(hits) == 1 else None


def read_pending(path):
    """(cache folder name or None, reset position) from an unfinished run's record, or None.
    A record with one line comes from an older version, which wrote it only for a reset."""
    if not os.path.exists(path):
        return None
    with open(path) as f:
        lines = [*f.read().splitlines(), '', '', '']  # an empty record means a reset
    return lines[1] or None, lines[2] != 'keep'


def prune(folder, keep_position):
    keep = KEEP_ALWAYS + (KEEP_SAME_SPINE if keep_position else ())
    for entry in os.listdir(folder):
        if entry.startswith(keep):
            continue
        p = os.path.join(folder, entry)
        shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)


def remove_appledouble(path):
    ad = os.path.join(os.path.dirname(path), '._' + os.path.basename(path))
    if os.path.exists(ad):
        os.remove(ad)


def copy_checked(src, dst):
    tmp = os.path.join(os.path.dirname(dst), '.' + os.path.basename(dst) + '.tmp')
    shutil.copyfile(src, tmp)
    os.sync()
    if md5(tmp) != md5(src):
        os.remove(tmp)
        raise SystemExit(f'copy check failed: {dst}')
    os.replace(tmp, dst)
    remove_appledouble(tmp)
    remove_appledouble(dst)


def backup_once(src, dst):
    """Copy a file or folder to dst unless dst exists. The copy goes to a temporary name first,
    so an interrupted copy never looks like a finished backup."""
    if os.path.exists(dst):
        return
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    tmp = dst + '.partial'
    if os.path.isdir(tmp):
        shutil.rmtree(tmp)
    elif os.path.exists(tmp):
        os.remove(tmp)
    if os.path.isdir(src):
        shutil.copytree(src, tmp)
    else:
        shutil.copy2(src, tmp)
        if md5(tmp) != md5(src):
            raise SystemExit(f'backup check failed: {dst}')
    os.rename(tmp, dst)


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument('card')
    ap.add_argument('backup')
    ap.add_argument('--font')
    ap.add_argument('--yes', action='store_true')
    ap.add_argument('pairs', nargs='*')
    args = ap.parse_intermixed_args(argv)
    if len(args.pairs) % 2:
        raise SystemExit('give FIXED.epub /path/on/card.epub pairs')
    books = list(zip(args.pairs[::2], args.pairs[1::2]))

    plan = []
    for fixed, card_path in books:
        card_path = '/' + card_path.lstrip('/')  # CrossInk keys its cache by the absolute path
        target = os.path.join(args.card, card_path.lstrip('/'))
        if not os.path.isfile(target):
            raise SystemExit(f'not on the card: {card_path}')
        pending = os.path.join(args.backup, 'pending-reset', f'epub_{fnv1a64(card_path)}')
        earlier = read_pending(pending)
        old = spine(target)
        earlier_reset = earlier is not None and earlier[1]
        same = not earlier_reset and None not in old and spine(fixed) == old
        # An unfinished run may have removed book.bin, which the legacy lookup needs.
        # CrossInk reads the current folder when it exists, so it always comes first.
        current = os.path.join(args.card, '.crosspoint', f'epub_{fnv1a64(card_path)}')
        recorded = earlier and earlier[0] and os.path.join(args.card, '.crosspoint', os.path.basename(earlier[0]))
        if os.path.isdir(current):
            folder = current
        elif recorded and os.path.isdir(recorded):
            folder = recorded
        else:
            folder = cache_dir(args.card, card_path, target)
        plan.append((fixed, card_path, target, folder, same, pending))
        position = 'kept' if same else ('reset (an earlier reset did not finish)' if earlier_reset
                                        else 'reset (reading order changed)')
        print(f"replace {card_path}\n   with {fixed}\n   cache {folder or 'none'}; position {position}")
    if args.font:
        print(f'copy font {args.font} -> /.fonts/{os.path.basename(args.font.rstrip("/"))}/')
    if not args.yes and input('Type yes to write to the card: ').strip() != 'yes':
        raise SystemExit('nothing written')

    for fixed, card_path, target, folder, same, pending in plan:
        backup_once(target, os.path.join(args.backup, 'books', card_path.lstrip('/')))
        if folder:
            backup_once(folder, os.path.join(args.backup, 'cache', os.path.basename(folder)))
        # Once the fixed file is on the card, its spine equals the fixed one, and a failed prune
        # may have removed book.bin, so a retry needs this record to find the folder and to
        # know whether to reset the position.
        # It is replaced in one step, because a partial record would read as a reset.
        os.makedirs(os.path.dirname(pending), exist_ok=True)
        with open(pending + '.tmp', 'w') as f:
            f.write(f"{card_path}\n{os.path.basename(folder) if folder else ''}\n{'keep' if same else 'reset'}\n")
        os.replace(pending + '.tmp', pending)
        copy_checked(fixed, target)
        if folder:
            prune(folder, same)
        if os.path.exists(pending):
            os.remove(pending)
        print('ok', md5(target), card_path)
    if args.font:
        family = os.path.basename(args.font.rstrip('/'))
        dst_dir = os.path.join(args.card, '.fonts', family)
        os.makedirs(dst_dir, exist_ok=True)
        remove_appledouble(dst_dir)
        for name in sorted(os.listdir(args.font)):
            if name.endswith(('.cpfont', '.ttf', '.otf')):
                copy_checked(os.path.join(args.font, name), os.path.join(dst_dir, name))
                print('ok font', name)
    os.sync()


if __name__ == '__main__':
    sys.exit(main())
