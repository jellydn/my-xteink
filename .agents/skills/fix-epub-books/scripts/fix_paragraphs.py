"""Repair an EPUB made by converting a PDF: join paragraphs that a printed line break cut,
drop page-number paragraphs and repeated running headers. Every other ZIP entry is copied
unchanged, and `mimetype` stays first and stored.

usage: python3 -I fix_paragraphs.py IN.epub OUT.epub REPORT.json
Exit code 2: the book is not a PDF conversion; no OUT is written.
"""
import collections
import html
import json
import re
import sys
import zipfile

END = '.!?:;"”’)]…'
P_RE = re.compile(r'(<p\b[^>]*>)(.*?)(</p>)', re.S)
GAP_RE = re.compile(r'^\s*$')
LIST_START = re.compile(r'^(\W?\s*)?(\d+[.)]|[a-hA-H][.)]|[•·▪◦\-–—*])\s')
WORD_RE = re.compile(r"[A-Za-z]+")


def text_of(fragment):
    return html.unescape(re.sub(r'<[^>]+>', '', fragment)).strip()


SPLIT_WORD_RE = re.compile(r'\b([a-z]{2,})-([a-z]{2,})\b')


def dehyphenate(xhtml, vocabulary, hyphenated, stats):
    """Remove a PDF line-break hyphen inside a paragraph ("man-aging") when the joined word is
    more common in the book than the hyphenated form. Only text between tags changes."""
    def fix(m):
        joined = (m.group(1) + m.group(2)).lower()
        if vocabulary[joined] > hyphenated[m.group(0).lower()]:
            stats['removed_line_hyphens'] += 1
            return m.group(1) + m.group(2)
        return m.group(0)
    parts = re.split(r'(<[^>]+>)', xhtml)
    in_body = False
    for i, part in enumerate(parts):
        if part.startswith('<'):
            in_body = in_body or part.startswith('<body')
        elif in_body:
            parts[i] = SPLIT_WORD_RE.sub(fix, part)
    return ''.join(parts)


VOID = {'img', 'br', 'hr', 'meta', 'link', 'input', 'col', 'area', 'wbr', 'source'}
TAG_RE = re.compile(r'<(/?)([A-Za-z][\w:.-]*)[^>]*?(/?)>')


def top_level_starts(xhtml, body_start, body_end):
    """Offsets where a direct child element of <body> starts."""
    depth, starts = 0, []
    for m in TAG_RE.finditer(xhtml, body_start, body_end):
        closing, name, self_closing = m.group(1), m.group(2).lower(), m.group(3)
        if closing:
            depth -= 1
        else:
            if depth == 0:
                starts.append(m.start())
            if not self_closing and name not in VOID:
                depth += 1
    return starts


def split_at_toc(files, opf_name, opf_text, toc_names, stats):
    """Split each chapter file that holds several table-of-contents targets into one file per
    target, so the reader gets one chapter per entry. Returns the new OPF text."""
    base = opf_name.rsplit('/', 1)[0] + '/' if '/' in opf_name else ''
    targets = collections.defaultdict(list)
    for name in toc_names:
        for href in re.findall(r'(?:src|href)="([^"#]+)#([^"]+)"', files[name]):
            path = re.sub(r'[^/]+/\.\./', '', (name.rsplit('/', 1)[0] + '/' if '/' in name else '') + href[0])
            targets[path].append(href[1])
    moved = {}  # (old path, id) -> new path
    source_of = {}  # new part path -> the file it was cut from
    new_items = {}
    for path, ids in targets.items():
        if path not in files or len(set(ids)) < 2:
            continue
        t = files[path]
        body = re.search(r'<body\b[^>]*>', t)
        end = t.rfind('</body>')
        starts = top_level_starts(t, body.end(), end)
        cuts = set()
        for i in ids:
            pos = t.find(f'id="{i}"')
            if pos < 0:
                continue
            before = [s for s in starts if s <= pos]
            if before and before[-1] > body.end():
                cuts.add(before[-1])
        cuts = sorted(cuts)
        if not cuts:
            continue
        head, tail = t[:body.end()], t[end:]
        bounds = [body.end()] + cuts + [end]
        stem, ext = path.rsplit('.', 1)
        parts = []
        for n, (a, b) in enumerate(zip(bounds, bounds[1:])):
            part_path = path if n == 0 else f'{stem}_ch{n:02d}.{ext}'
            files[part_path] = head + t[a:b] + tail
            parts.append(part_path)
            source_of[part_path] = path
            for i in re.findall(r'\bid="([^"]+)"', t[a:b]):
                moved[(path, i)] = part_path
        new_items[path] = parts[1:]
        stats['split_chapters'] += len(parts) - 1

    def rel(from_path, to_path):
        f, t = from_path.split('/')[:-1], to_path.split('/')
        while f and t[:-1] and f[0] == t[0]:
            f, t = f[1:], t[1:]
        return '../' * len(f) + '/'.join(t)

    for name in list(files):
        if not name.lower().endswith(('.html', '.xhtml', '.htm', '.ncx')):
            continue
        folder = name.rsplit('/', 1)[0] + '/' if '/' in name else ''
        def fix(m):
            attr, target, frag = m.group(1), m.group(2), m.group(3)
            path = re.sub(r'[^/]+/\.\./', '', folder + target) if target else source_of.get(name, name)
            new = moved.get((path, frag))
            if new and new != (path if target else name):
                return f'{attr}="{rel(name, new)}#{frag}"'
            return m.group(0)
        files[name] = re.sub(r'\b(href|src)="([^"#:]*)#([^"]+)"', fix, files[name])

    for path, extra in new_items.items():
        href = path[len(base):]
        item = re.search(r'<item\b[^>]*\bhref="' + re.escape(href) + r'"[^>]*>', opf_text)
        if not item:
            continue
        item_id = re.search(r'\bid="([^"]+)"', item.group(0)).group(1)
        media = re.search(r'media-type="([^"]+)"', item.group(0)).group(1)
        add_items = ''.join(f'\n    <item id="{item_id}_ch{n + 1:02d}" href="{p[len(base):]}" media-type="{media}"/>'
                            for n, p in enumerate(extra))
        opf_text = opf_text.replace(item.group(0), item.group(0) + add_items, 1)
        ref = re.search(r'<itemref\b[^>]*idref="' + re.escape(item_id) + r'"[^>]*>', opf_text)
        if ref:
            refs = ''.join(f'\n    <itemref idref="{item_id}_ch{n + 1:02d}"/>' for n in range(len(extra)))
            opf_text = opf_text.replace(ref.group(0), ref.group(0) + refs, 1)
    return opf_text


def is_continuation(prev, nxt):
    """True when `nxt` continues the sentence that `prev` left open."""
    if len(prev) < 15 or not nxt or prev[-1] in END:
        return False
    if LIST_START.match(nxt) or nxt.startswith(('_', 'http', 'www.')) or '@' in nxt.split(' ')[0]:
        return False
    if re.match(r'^[A-Z][A-Z ]+:', nxt):  # dialogue speaker, "TODD: ..."
        return False
    return nxt[0].islower() or prev[-1] in ',-–' or prev.endswith(' a') or prev.endswith(' the')


INDEX_LIKE = re.compile(r'(,\s*\d[\d–\-, ]*$)|(^[^ ]+ \([^)]*\):)|(\d$)')
PDF_CUT_THRESHOLD = 0.15  # measured: PDF conversions 0.20-0.30, every other book in the library below 0.10


def cut_sentence_share(paragraphs):
    """Share of prose paragraph pairs where a sentence runs on into the next paragraph.
    Index, glossary and dictionary lines are skipped, because they also end without a full stop."""
    prose = cut = 0
    for a, b in zip(paragraphs, paragraphs[1:]):
        if len(a) < 30 or INDEX_LIKE.search(a) or INDEX_LIKE.search(b):
            continue
        prose += 1
        if a[-1] not in END and re.match(r'[a-z]{2,} ', b) and ' ' in a[-25:] and len(b.split()) >= 2:
            cut += 1
    return cut / max(prose, 1)


def main(src, dst, report_path):
    zin = zipfile.ZipFile(src)
    opf = re.search(r'full-path="([^"]+)"', zin.read('META-INF/container.xml').decode()).group(1)
    opf_text = zin.read(opf).decode('utf8', 'replace')
    base = opf.rsplit('/', 1)[0] + '/' if '/' in opf else ''
    items = {}
    for tag in re.findall(r'<item\b[^>]*>', opf_text):
        i, h = re.search(r'\bid="([^"]+)"', tag), re.search(r'\bhref="([^"]+)"', tag)
        if i and h:
            items[i.group(1)] = base + h.group(1)
    spine = [items[i] for i in re.findall(r'<itemref[^>]*idref="([^"]+)"', opf_text) if i in items]

    texts = {n: zin.read(n).decode('utf8') for n in spine if n in zin.namelist()}
    all_paras = [text_of(m.group(2)) for t in texts.values() for m in P_RE.finditer(t)]
    share = cut_sentence_share([s for s in all_paras if s])
    if share < PDF_CUT_THRESHOLD:
        json.dump({'source': src, 'converted_from_pdf': False, 'cut_sentence_share': round(share, 3)},
                  open(report_path, 'w'), indent=1)
        print(json.dumps({'converted_from_pdf': False, 'cut_sentence_share': round(share, 3)}))
        sys.exit(2)
    counts = collections.Counter(s for s in all_paras if s)
    vocabulary = collections.Counter(w.lower() for s in all_paras for w in WORD_RE.findall(s))
    hyphenated = collections.Counter(m.group(0).lower() for s in all_paras for m in SPLIT_WORD_RE.finditer(s))
    # A running header repeats on many printed pages and sits next to a page number most times.
    near_page_number = collections.Counter()
    seq = [s for s in all_paras if s]
    for k, s in enumerate(seq):
        if any(re.fullmatch(r'\d{1,4}', x) for x in seq[max(0, k - 2):k + 3]):
            near_page_number[s] += 1
    running = {s for s, c in counts.items() if c >= 8 and len(s) < 60 and re.search(r'[a-z]', s)
               and s == s.lower() and not LIST_START.match(s) and not s.startswith('_')
               and near_page_number[s] >= c / 2}

    toc_ids = {f for n in zin.namelist() if n.lower().endswith(('.ncx', 'nav.xhtml', 'toc.xhtml'))
               for f in re.findall(r'(?:src|href)="[^"#]*#([^"]+)"', zin.read(n).decode('utf8', 'replace'))}
    stats = collections.Counter()
    samples = []
    out_texts = {}
    for name, t in texts.items():
        matches = list(P_RE.finditer(t))
        drop, merge_into = set(), {}
        last_kept = None  # index of the paragraph that absorbs continuations
        for k, m in enumerate(matches):
            s = text_of(m.group(2))
            if not s:
                continue
            if re.fullmatch(r'\d{1,4}', s) or s in running:
                drop.add(k)
                stats['removed_page_numbers' if s.isdigit() else 'removed_running_headers'] += 1
                continue
            holds_toc_target = any(i in toc_ids for i in re.findall(r'\bid="([^"]+)"', m.group(0)))
            if last_kept is not None and not holds_toc_target and '<img' not in m.group(2) \
                    and '<img' not in matches[last_kept].group(2):
                prev_s = text_of(' '.join([matches[last_kept].group(2)] + [matches[j].group(2) for j in merge_into.get(last_kept, [])]))
                if all(GAP_RE.match(t[matches[j - 1].end():matches[j].start()]) or j in drop
                       for j in range(last_kept + 1, k + 1)) and is_continuation(prev_s, s):
                    merge_into.setdefault(last_kept, []).append(k)
                    stats['joined_paragraphs'] += 1
                    if len(samples) < 400:
                        samples.append({'before': [prev_s[-70:], s[:70]]})
                    continue
            last_kept = k

        pieces, cursor = [], 0
        absorbed = {j for js in merge_into.values() for j in js}
        for k, m in enumerate(matches):
            if k in drop or k in absorbed:
                pieces.append(t[cursor:m.start()])
                cursor = m.end()
                continue
            pieces.append(t[cursor:m.start()])
            inner = m.group(2).rstrip()
            for j in merge_into.get(k, []):
                nxt = matches[j].group(2).strip()
                # A line-end hyphen, possibly followed by closing tags such as </span>.
                tail = re.search(r'([A-Za-z]+)-(\s*(?:</[^>]+>\s*)*)$', inner)
                head = re.match(r'([a-z]+)', text_of(nxt))
                if tail and head and vocabulary[(tail.group(1) + head.group(1)).lower()] > 0:
                    inner = inner[:tail.end(1)] + tail.group(2).strip() + nxt
                    stats['removed_line_hyphens'] += 1
                elif tail:
                    inner = inner[:tail.end(1)] + '-' + tail.group(2).strip() + nxt
                else:
                    inner = inner + ' ' + nxt
            pieces.append(m.group(1) + inner + m.group(3))
            cursor = m.end()
        pieces.append(t[cursor:])
        out_texts[name] = dehyphenate(''.join(pieces), vocabulary, hyphenated, stats)

    # Table-of-contents documents: the NCX and the EPUB 3 nav document.
    toc_names = [n for n in zin.namelist() if n.lower().endswith('.ncx')]
    nav = re.search(r'<item\b[^>]*properties="[^"]*\bnav\b[^"]*"[^>]*>', opf_text)
    if nav:
        toc_names.append(base + re.search(r'\bhref="([^"]+)"', nav.group(0)).group(1))
    for n in toc_names + [n for n in zin.namelist() if n.lower().endswith(('.html', '.xhtml', '.htm'))]:
        if n not in out_texts and n in zin.namelist():
            out_texts[n] = zin.read(n).decode('utf8', 'replace')
    # Calibre sometimes writes lang="" on <html>; use the book's declared language instead.
    language = re.search(r'<dc:language[^>]*>([^<]+)<', opf_text)
    if language:
        for n, t in out_texts.items():
            fixed = re.sub(r'(<html\b[^>]*?\b(?:xml:)?lang=)""', r'\1"' + language.group(1).strip() + '"', t, count=2)
            fixed = re.sub(r'(<html\b[^>]*?\b(?:xml:)?lang=)""', r'\1"' + language.group(1).strip() + '"', fixed, count=1)
            if fixed != t:
                out_texts[n] = fixed
                stats['fixed_empty_lang'] += 1
    known = set(out_texts)
    opf_text = split_at_toc(out_texts, opf, opf_text, [n for n in toc_names if n in out_texts], stats)

    with zipfile.ZipFile(dst, 'w') as zout:
        zout.writestr(zipfile.ZipInfo('mimetype'), zin.read('mimetype'), compress_type=zipfile.ZIP_STORED)
        for info in zin.infolist():
            if info.filename == 'mimetype':
                continue
            if info.filename == opf:
                data = opf_text.encode('utf8')
            elif info.filename in out_texts:
                data = out_texts[info.filename].encode('utf8')
            else:
                data = zin.read(info.filename)
            zout.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED)
        for name in sorted(set(out_texts) - known):
            zout.writestr(name, out_texts[name].encode('utf8'), compress_type=zipfile.ZIP_DEFLATED)

    before = sum(1 for s in all_paras if s)
    report = {'source': src, 'converted_from_pdf': True, 'cut_sentence_share': round(share, 3),
              'paragraphs_before': before,
              'paragraphs_after': before - stats['joined_paragraphs'] - stats['removed_page_numbers'] - stats['removed_running_headers'],
              **stats, 'running_headers': sorted(running)[:20], 'samples': samples}
    json.dump(report, open(report_path, 'w'), indent=1, ensure_ascii=False)
    print(json.dumps({k: v for k, v in report.items() if k not in ('samples', 'running_headers', 'source')}))


if __name__ == '__main__':
    main(*sys.argv[1:4])
