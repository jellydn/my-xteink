"""run: python3 -I -m unittest discover -s .agents/skills/fix-epub-books/scripts"""
import unittest

from fix_paragraphs import cut_sentence_share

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


if __name__ == '__main__':
    unittest.main()
