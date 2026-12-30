"""run: python3 -I -m unittest discover -s .agents/skills/fix-epub-books/scripts"""
import collections
import re
import unittest
import urllib.parse
import xml.etree.ElementTree as ET

from fix_paragraphs import cut_sentence_share, resolve, split_at_toc

OPEN = 'We spent most of the first year building the'  # a prose line that a page break cut


class CutSentenceShareTest(unittest.TestCase):
    def test_sentence_that_runs_into_the_next_paragraph_is_cut(self):
        self.assertEqual(cut_sentence_share([OPEN, 'product before we talked to anyone.']), 1.0)

    def test_pairs_that_are_not_cut(self):
        cases = {
            'ends with a full stop': [OPEN + '.', 'product before we talked to anyone.'],
            'ends with a closing quote': [OPEN + ' end”', 'product before we talked to anyone.'],
            'next starts with a capital': [OPEN, 'Product before we talked to anyone.'],
            'next starts with a one-letter word': [OPEN, 'a product nobody wanted.'],
            'next is one word': [OPEN, 'product'],
            'last word is too long to be prose': ['Read more at https://example.com/a/very/long/path', 'and then go.'],
        }
        for name, paragraphs in cases.items():
            with self.subTest(name):
                self.assertEqual(cut_sentence_share(paragraphs), 0.0)

    def test_index_and_short_lines_do_not_count_as_prose(self):
        paragraphs = [
            OPEN,
            'product before we talked to a single customer.',
            'Then the money ran out and we had to decide what to do.',
            'Hiring engineers, 12, 48–50',  # index line: skips the pairs on both sides
            'Short line',  # under 30 characters: skips the pair it starts
            'A team that ships every week learns faster than the rest,',
            'a lesson most founders learn late.',
        ]
        # Counted pairs: (0, 1) cut, (1, 2) and (5, 6) not cut.
        self.assertAlmostEqual(cut_sentence_share(paragraphs), 1 / 3)

    def test_no_pairs(self):
        self.assertEqual(cut_sentence_share([]), 0.0)
        self.assertEqual(cut_sentence_share([OPEN]), 0.0)


def chapter(*ids):
    body = ''.join(f'<h2 id="{i}">Part {i}</h2><p>Text of part {i}.</p>' for i in ids)
    return f'<html><head></head><body>{body}</body></html>'


def split(chapter_name, opf_text):
    """Split `chapter_name` at two TOC targets; returns (files, new OPF text)."""
    href = urllib.parse.quote(chapter_name.split('/', 1)[1])
    files = {chapter_name: chapter('a', 'b'),
             'OEBPS/toc.ncx': f'<navMap><content src="{href}#a"/><content src="{href}#b"/></navMap>'}
    opf = split_at_toc(files, 'OEBPS/content.opf', opf_text, {chapter_name: 'c1'}, ['OEBPS/toc.ncx'],
                       set(files), collections.Counter())
    return files, opf


def opf(prefix, href):
    p = f'{prefix}:' if prefix else ''
    return (f'<{p}package><{p}manifest><{p}item id="c1" href="{href}" media-type="application/xhtml+xml"/>'
            f'</{p}manifest><{p}spine><{p}itemref idref="c1"/></{p}spine></{p}package>')


class SplitAtTocTest(unittest.TestCase):
    def test_links_to_a_split_part_encode_percent_in_its_name(self):
        files, _ = split('OEBPS/ch%41.xhtml', opf('', 'ch%2541.xhtml'))
        links = re.findall(r'src="([^"#]+)#b"', files['OEBPS/toc.ncx'])
        self.assertEqual([resolve('OEBPS/toc.ncx', h) for h in links], ['OEBPS/ch%41_ch01.xhtml'])
        self.assertIn('OEBPS/ch%41_ch01.xhtml', files)

    def test_prefixed_package_gets_manifest_and_spine_entries(self):
        files, opf_text = split('OEBPS/ch.xhtml', opf('opf', 'ch.xhtml'))
        self.assertIn('OEBPS/ch_ch01.xhtml', files)
        self.assertIn('<opf:item id="c1_ch01" href="ch_ch01.xhtml" media-type="application/xhtml+xml"/>', opf_text)
        self.assertIn('<opf:itemref idref="c1"/>\n    <opf:itemref idref="c1_ch01"/>', opf_text)

    def test_new_entries_keep_the_prefix_declaration_of_their_source_tag(self):
        ns = ' xmlns:opf="http://www.idpf.org/2007/opf"'
        source = (f'<package><manifest><opf:item{ns} id="c1" href="ch.xhtml" media-type="application/xhtml+xml"/>'
                  f'</manifest><spine><opf:itemref{ns} idref="c1"/></spine></package>')
        _, opf_text = split('OEBPS/ch.xhtml', source)
        self.assertEqual(opf_text.count(ns), 4)
        ET.fromstring(opf_text)  # every opf: prefix is declared

    def test_commented_and_open_close_items_are_handled(self):
        source = ('<package><manifest><item id="c1" href="ch.xhtml" media-type="application/xhtml+xml"></item>'
                  '<!-- <item id="c1" href="old.xhtml"/> --></manifest>'
                  '<spine><!-- <itemref idref="c1"/> --><itemref idref="c1"></itemref></spine></package>')
        _, opf_text = split('OEBPS/ch.xhtml', source)
        pkg = ET.fromstring(opf_text)
        self.assertEqual([(i.get('id'), i.get('href')) for i in pkg.iter('item')],
                         [('c1', 'ch.xhtml'), ('c1_ch01', 'ch_ch01.xhtml')])
        self.assertEqual([r.get('idref') for r in pkg.iter('itemref')], ['c1', 'c1_ch01'])

    def test_no_split_without_a_manifest_item(self):
        files, opf_text = split('OEBPS/ch.xhtml', '<package><manifest/><spine/></package>')
        self.assertEqual(sorted(files), ['OEBPS/ch.xhtml', 'OEBPS/toc.ncx'])
        self.assertEqual(opf_text, '<package><manifest/><spine/></package>')


if __name__ == '__main__':
    unittest.main()
