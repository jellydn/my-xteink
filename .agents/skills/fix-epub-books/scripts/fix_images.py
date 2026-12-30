"""Shrink every PNG or JPEG larger than the X4 screen (480x800) to fit it, in gray, on white.

CrossInk RC-2 renders large PNGs blank or striped without logging an error. It shows book images
at screen size and has no zoom, so shrinking loses nothing on the reader. File names and formats
stay the same, so no page or link changes. Every other ZIP entry is copied unchanged, and
`mimetype` stays first and stored.

usage: python3 -I fix_images.py IN.epub OUT.epub   (needs Pillow)
"""
import io
import sys
import zipfile

from PIL import Image

SCREEN = (480, 800)


def shrink(data):
    im = Image.open(io.BytesIO(data))
    fmt = im.format
    if im.width <= SCREEN[0] and im.height <= SCREEN[1]:
        return None
    # A transparent background turns black in gray, so put it on white first.
    if im.mode in ('RGBA', 'LA', 'PA') or 'transparency' in im.info:
        im = im.convert('RGBA')
        bg = Image.new('RGBA', im.size, 'white')
        bg.alpha_composite(im)
        im = bg
    im = im.convert('L')
    im.thumbnail(SCREEN, Image.LANCZOS)
    out = io.BytesIO()
    im.save(out, fmt, **({'quality': 90} if fmt == 'JPEG' else {'optimize': True}))
    return out.getvalue()


def main(src, dst):
    zin = zipfile.ZipFile(src)
    resized = 0
    with zipfile.ZipFile(dst, 'w') as zout:
        zout.writestr(zipfile.ZipInfo('mimetype'), zin.read('mimetype'), compress_type=zipfile.ZIP_STORED)
        for info in zin.infolist():
            if info.filename == 'mimetype':
                continue
            data = zin.read(info)
            if info.filename.lower().endswith(('.png', '.jpg', '.jpeg')):
                try:
                    smaller = shrink(data)
                except Exception as e:  # a broken image stays as it was
                    print('skip', info.filename, e, file=sys.stderr)
                    smaller = None
                if smaller is not None:
                    data, resized = smaller, resized + 1
            zout.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED)
    print('resized', resized)


if __name__ == '__main__':
    main(*sys.argv[1:3])
