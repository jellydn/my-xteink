"""Build a small EPUB that shows the largest PNGs of a book, one per page, captioned with their
names, so a simulator run shows which images break.

usage: python3 -I image_test_book.py IN.epub OUT.epub [MAX=12]   (needs Pillow)
"""
import io
import sys
import zipfile
from xml.sax.saxutils import escape

from PIL import Image

CONTAINER = ('<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
             '<rootfiles><rootfile full-path="c.opf" media-type="application/oebps-package+xml"/></rootfiles></container>')


def main(src, dst, most=12):
    z = zipfile.ZipFile(src)
    big = []
    for info in z.infolist():
        if not info.filename.lower().endswith('.png'):
            continue
        data = z.read(info)
        try:
            im = Image.open(io.BytesIO(data))
        except Exception:
            continue
        if im.width > 480 or im.height > 800:
            big.append((im.width * im.height, info.filename, data))
    big.sort(reverse=True)
    big = big[:int(most)]
    manifest, spine = [], []
    with zipfile.ZipFile(dst, 'w') as out:
        out.writestr('mimetype', 'application/epub+zip', zipfile.ZIP_STORED)
        out.writestr('META-INF/container.xml', CONTAINER)
        for n, (_, name, data) in enumerate(big):
            out.writestr(f'i{n}.png', data)
            out.writestr(f'p{n}.xhtml', '<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><head>'
                         f'<title>{n}</title></head><body><p>{n} {escape(name)}</p><img src="i{n}.png" alt=""/></body></html>')
            manifest += [f'<item id="i{n}" href="i{n}.png" media-type="image/png"/>',
                         f'<item id="p{n}" href="p{n}.xhtml" media-type="application/xhtml+xml"/>']
            spine.append(f'<itemref idref="p{n}"/>')
        out.writestr('c.opf', '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="u">'
                     '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Image test</dc:title>'
                     '<dc:identifier id="u">image-test</dc:identifier><dc:language>en</dc:language></metadata>'
                     f'<manifest>{"".join(manifest)}</manifest><spine>{"".join(spine)}</spine></package>')
    print(len(big), 'large PNGs')


if __name__ == '__main__':
    main(*sys.argv[1:4])
