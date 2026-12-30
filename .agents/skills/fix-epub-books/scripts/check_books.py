"""Report the CrossInk layout problems of each EPUB, without changing anything.

Columns: pdf (share of sentences cut across paragraphs; 0.15 or more is a PDF conversion),
big_png (PNGs larger than 480x800), cjk (Japanese/Chinese characters, which the built-in fonts
cannot show), missing (of those, characters the --font files lack), scanned (pages that are
images with almost no text), drm (encryption other than font obfuscation).

usage: python3 -I check_books.py [--font FONT]... [--json OUT.json] EPUB...
Repeat --font for each font file. --font needs fontTools; big_png needs Pillow. Both are optional.
"""
import argparse
import io
import json
import os
import re
import sys
import xml.etree.ElementTree as ET
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fix_paragraphs import PDF_CUT_THRESHOLD, P_RE, cut_sentence_share, text_of  # noqa: E402

CJK = ((0x3000, 0x30FF), (0x3400, 0x4DBF), (0x4E00, 0x9FFF), (0xF900, 0xFAFF), (0xFF00, 0xFFEF), (0xAC00, 0xD7AF))
FONT_OBFUSCATION = ('http://www.idpf.org/2008/embedding', 'http://ns.adobe.com/pdf/enc#RC')


def is_cjk(c):
    o = ord(c)
    return any(a <= o <= b for a, b in CJK)


def font_codepoints(paths):
    if not paths:
        return None
    from fontTools.ttLib import TTFont
    points = set()
    for p in paths:
        points |= set(TTFont(p, fontNumber=0).getBestCmap())
    return points


def big_pngs(z):
    try:
        from PIL import Image
    except ImportError:
        return None
    n = 0
    for info in z.infolist():
        if info.filename.lower().endswith('.png'):
            try:
                im = Image.open(io.BytesIO(z.read(info)))
            except Exception:
                continue
            n += im.width > 480 or im.height > 800
    return n


def check(path, fonts):
    z = zipfile.ZipFile(path)
    names = z.namelist()
    docs = [n for n in names if n.lower().endswith(('.html', '.xhtml', '.htm'))]
    paras, text, images = [], [], 0
    for n in docs:
        t = z.read(n).decode('utf8', 'replace')
        paras += [s for s in (text_of(m.group(2)) for m in P_RE.finditer(t)) if s]
        text.append(text_of(t))
        images += len(re.findall(r'<img\b|<image\b', t))
    body = ''.join(text)
    cjk = [c for c in body if is_cjk(c)]
    missing = sorted({c for c in cjk if ord(c) not in fonts}) if fonts is not None else None
    drm = False
    if 'META-INF/encryption.xml' in names:
        root = ET.fromstring(z.read('META-INF/encryption.xml'))
        algorithms = [m.get('Algorithm') for m in root.iterfind('.//{*}EncryptionMethod')]
        drm = any(a not in FONT_OBFUSCATION for a in algorithms)
    pdf = cut_sentence_share(paras)
    return {
        'book': os.path.basename(path),
        'pdf': round(pdf, 3),
        'pdf_conversion': pdf >= PDF_CUT_THRESHOLD,
        'big_png': big_pngs(z),
        'cjk': len(cjk),
        'missing': None if missing is None else len(missing),
        'missing_sample': None if missing is None else ''.join(missing[:20]),
        # A scanned book: many images, and fewer than 40 characters of text per image.
        'scanned': images >= 50 and len(body.strip()) < 40 * images,
        'drm': drm,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--font', action='append', default=[])
    ap.add_argument('--json')
    ap.add_argument('epubs', nargs='+')
    args = ap.parse_args()
    fonts = font_codepoints(args.font)
    rows = [check(p, fonts) for p in sorted(args.epubs)]
    cols = ['pdf', 'big_png', 'cjk', 'missing', 'scanned', 'drm', 'book']
    print('\t'.join(cols))
    for r in rows:
        print('\t'.join('' if r[c] is None else str(r[c]) for c in cols))
    if args.json:
        json.dump(rows, open(args.json, 'w'), indent=1, ensure_ascii=False)


if __name__ == '__main__':
    main()
