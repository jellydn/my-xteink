"""run: python3 -I -m unittest discover -s .agents/skills/fix-epub-books/scripts"""
import io
import os
import struct
import tempfile
import unittest
import zipfile
from contextlib import redirect_stdout
from unittest import mock

import card_replace

TITLE = 'A Fixed Book'


def write_epub(path, body, chapters=1):
    ids = [f'c{n}' for n in range(1, chapters + 1)]
    items = ''.join(f'<item id="{i}" href="c1.xhtml" media-type="application/xhtml+xml"/>' for i in ids)
    refs = ''.join(f'<itemref idref="{i}"/>' for i in ids)
    with zipfile.ZipFile(path, 'w') as z:
        z.writestr('mimetype', 'application/epub+zip')
        z.writestr('META-INF/container.xml', '<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container">'
                   '<rootfiles><rootfile full-path="content.opf"/></rootfiles></container>')
        z.writestr('content.opf', '<package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/">'
                   f'<metadata><dc:title>{TITLE}</dc:title></metadata>'
                   f'<manifest>{items}</manifest><spine>{refs}</spine></package>')
        z.writestr('c1.xhtml', body)


def book_bin(title):
    name = title.encode()
    return struct.pack('<IBIHH', card_replace.BOOK_CACHE_MAGIC, 1, 0, 1, 1) + struct.pack('<I', len(name)) + name


class LegacyCacheRetryTest(unittest.TestCase):
    """A cache folder found only through its book.bin title must still be cleaned on a retry
    after a failed cleanup removed book.bin."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.card = os.path.join(tmp.name, 'card')
        self.backup = os.path.join(tmp.name, 'backup')
        os.makedirs(os.path.join(self.card, 'Books'))
        write_epub(os.path.join(self.card, 'Books', 'book.epub'), '<p>old</p>')
        self.fixed = os.path.join(tmp.name, 'fixed.epub')
        write_epub(self.fixed, '<p>new</p>')  # same spine, so the position is kept
        # A legacy folder: its name is not the hash of the book's current path.
        self.cache = os.path.join(self.card, '.crosspoint', 'epub_1')
        self.current = os.path.join(self.card, '.crosspoint', f"epub_{card_replace.fnv1a64('/Books/book.epub')}")
        os.makedirs(os.path.join(self.cache, 'sections'))
        for name, data in {'book.bin': book_bin(TITLE), 'img_0.bmp': b'stale', 'progress.bin': b'p'}.items():
            with open(os.path.join(self.cache, name), 'wb') as f:
                f.write(data)

    def run_script(self):
        with redirect_stdout(io.StringIO()):
            card_replace.main([self.card, self.backup, '--yes', self.fixed, '/Books/book.epub'])

    def test_retry_after_failed_prune_removes_stale_images(self):
        def failing_prune(folder, keep_position):
            os.remove(os.path.join(folder, 'book.bin'))
            raise OSError('card removed')

        with mock.patch.object(card_replace, 'prune', failing_prune), self.assertRaises(OSError):
            self.run_script()
        self.assertTrue(os.path.exists(os.path.join(self.cache, 'img_0.bmp')))

        self.run_script()
        self.assertEqual(sorted(os.listdir(self.cache)), ['progress.bin'])
        self.assertEqual(os.listdir(os.path.join(self.backup, 'pending-reset')), [])

    def test_retry_after_failed_reset_still_resets_position(self):
        write_epub(self.fixed, '<p>new</p>', chapters=2)  # a second chapter changes the reading order

        def failing_prune(folder, keep_position):
            os.remove(os.path.join(folder, 'book.bin'))
            raise OSError('card removed')

        with mock.patch.object(card_replace, 'prune', failing_prune), self.assertRaises(OSError):
            self.run_script()
        self.run_script()  # the card now holds the fixed file, so the spines match
        self.assertEqual(os.listdir(self.cache), [])

    def test_empty_record_is_a_reset(self):
        pending = os.path.join(self.backup, 'pending-reset', os.path.basename(self.current))
        os.makedirs(os.path.dirname(pending))
        open(pending, 'w').close()
        self.run_script()
        self.assertEqual(os.listdir(self.cache), [])

    def test_retry_prunes_the_current_folder_when_crossink_made_one(self):
        def failing_copy(src, dst):
            raise OSError('card removed')

        with mock.patch.object(card_replace, 'copy_checked', failing_copy), self.assertRaises(OSError):
            self.run_script()
        os.makedirs(self.current)  # the book was opened on the reader before the retry
        for name in ('img_0.bmp', 'progress.bin'):
            with open(os.path.join(self.current, name), 'wb') as f:
                f.write(b'x')
        self.run_script()
        self.assertEqual(os.listdir(self.current), ['progress.bin'])


if __name__ == '__main__':
    unittest.main()
