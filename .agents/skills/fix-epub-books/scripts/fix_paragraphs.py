"""Repair an EPUB made by converting a PDF: join paragraphs that a printed line break cut,
drop page-number paragraphs and repeated running headers. Every other ZIP entry is copied
unchanged, and `mimetype` stays first and stored.

usage: python3 -I fix_paragraphs.py IN.epub OUT.epub REPORT.json
Exit code 2: the book is not a PDF conversion; no OUT is written.
"""
import collections
import html
import json
import posixpath
import re
import sys
import urllib.parse
import xml.etree.ElementTree as ET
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


def attr(tag, name):
    """An attribute of one start tag, with either quote style."""
    m = re.search(r'\b' + name + r'\s*=\s*(["\'])(.*?)\1', tag)
    return m.group(2) if m else None


def resolve(from_name, href):
    """The ZIP path that a relative link in the ZIP entry `from_name` points to."""
    return posixpath.normpath(posixpath.join(posixpath.dirname(from_name), urllib.parse.unquote(href)))


def opf_tags(opf_text, local):
    """(tag, prefix, end offset) for each start tag with this local name, such as `item` or
    `opf:item`, outside XML comments."""
    comments = [m.span() for m in re.finditer(r'<!--.*?-->', opf_text, re.S)]
    found = []
    for m in re.finditer(r'<((?:[\w.-]+:)?)' + local + r'\b[^>]*>', opf_text):
        if any(a <= m.start() < b for a, b in comments):
            continue
        # The end of the element: after its end tag, when it is written as <item ...></item>.
        close = re.compile(r'\s*</' + re.escape(m.group(1) + local) + r'\s*>').match(opf_text, m.end())
        found.append((m.group(0), m.group(1), close.end() if close and not m.group(0).endswith('/>') else m.end()))
    return found


def ns_decl(tag, prefix):
    """The xmlns declaration for `prefix` on this start tag, or '' when the tag has none."""
    m = prefix and re.search(r'\sxmlns:' + re.escape(prefix[:-1]) + r'\s*=\s*(["\']).*?\1', tag)
    return m.group(0) if m else ''


def unused(make, taken):
    """The first make(0), make(1), ... that is not in `taken`; it is added to `taken`."""
    k = 0
    while (name := make(k)) in taken:
        k += 1
    taken.add(name)
    return name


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


def split_at_toc(files, opf_name, opf_text, manifest, toc_names, taken_paths, stats):
    """Split each chapter file that holds several table-of-contents targets into one file per
    target, so the reader gets one chapter per entry. `manifest` maps ZIP paths to manifest ids;
    `taken_paths` holds every ZIP path, so a new part never replaces an existing file.
    Returns the new OPF text."""
    opf_dir = posixpath.dirname(opf_name) or '.'
    item_ids = {attr(tag, 'id') for tag, _, _ in opf_tags(opf_text, 'item')}
    targets = collections.defaultdict(list)
    for name in toc_names:
        for href, frag in re.findall(r'(?:src|href)="([^"#]+)#([^"]+)"', files[name]):
            targets[resolve(name, href)].append(frag)
    moved = {}  # (old path, id) -> new path
    source_of = {}  # new part path -> the file it was cut from
    new_items = {}
    for path, ids in targets.items():
        # A split needs a manifest item to add its new parts after.
        if path not in files or manifest.get(path) not in item_ids or len(set(ids)) < 2:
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
            part_path = path if n == 0 else unused(
                lambda k: f'{stem}_ch{n:02d}' + (f'_{k}' if k else '') + f'.{ext}', taken_paths)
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
        def fix(m):
            attr_name, target, frag = m.group(1), m.group(2), m.group(3)
            path = resolve(name, target) if target else source_of.get(name, name)
            new = moved.get((path, frag))
            if new and new != (path if target else name):
                # `new` is a ZIP path, so encode it: a % in a file name must stay a literal %.
                return f'{attr_name}="{urllib.parse.quote(rel(name, new))}#{frag}"'
            return m.group(0)
        files[name] = re.sub(r'\b(href|src)="([^"#:]*)#([^"]+)"', fix, files[name])

    taken_ids = set(item_ids)
    for path, extra in new_items.items():
        item_id = manifest[path]
        item, prefix, end = next(t for t in opf_tags(opf_text, 'item') if attr(t[0], 'id') == item_id)
        media = attr(item, 'media-type')
        new_ids = [unused(lambda k: f'{item_id}_ch{n + 1:02d}' + (f'_{k}' if k else ''), taken_ids)
                   for n in range(len(extra))]
        add_items = ''.join(f'\n    <{prefix}item id="{i}" href="{urllib.parse.quote(posixpath.relpath(p, opf_dir))}" '
                            f'media-type="{media}"{ns_decl(item, prefix)}/>' for i, p in zip(new_ids, extra))
        opf_text = opf_text[:end] + add_items + opf_text[end:]
        ref = next((t for t in opf_tags(opf_text, 'itemref') if attr(t[0], 'idref') == item_id), None)
        if ref:
            ref_tag, ref_prefix, ref_end = ref
            refs = ''.join(f'\n    <{ref_prefix}itemref idref="{i}"{ns_decl(ref_tag, ref_prefix)}/>' for i in new_ids)
            opf_text = opf_text[:ref_end] + refs + opf_text[ref_end:]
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
        if a[-1] not in END and re.match(r'[a-z]{2,} ', b) and ' ' in a[-25:]:
            cut += 1
    return cut / max(prose, 1)


def main(src, dst, report_path):
    zin = zipfile.ZipFile(src)
    opf = ET.fromstring(zin.read('META-INF/container.xml')).find('.//{*}rootfile').get('full-path')
    opf_text = zin.read(opf).decode('utf8', 'replace')
    pkg = ET.fromstring(zin.read(opf))
    manifest_items = list(pkg.iterfind('{*}manifest/{*}item'))
    items = {i.get('id'): resolve(opf, i.get('href')) for i in manifest_items if i.get('id') and i.get('href')}
    spine = [items[r.get('idref')] for r in pkg.iterfind('{*}spine/{*}itemref') if r.get('idref') in items]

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

    def fragments(n):
        return re.findall(r'(?:src|href)="[^"#]*#([^"]+)"', zin.read(n).decode('utf8', 'replace'))
    toc_ids = {f for n in zin.namelist() if n.lower().endswith(('.ncx', 'nav.xhtml', 'toc.xhtml')) for f in fragments(n)}
    # Every id that a link points to: footnotes, index entries and the table of contents.
    linked_ids = {f for n in zin.namelist() if n.lower().endswith(('.ncx', '.html', '.xhtml', '.htm')) for f in fragments(n)}

    def anchors(fragment):
        """Empty elements that keep the linked ids of a removed fragment."""
        return ''.join(f'<span id="{i}"></span>' for i in re.findall(r'\bid="([^"]+)"', fragment) if i in linked_ids)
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
            holds_toc_target = any(i in toc_ids for i in re.findall(r'\bid="([^"]+)"', m.group(0)))
            if (re.fullmatch(r'\d{1,4}', s) or s in running) and not holds_toc_target:
                drop.add(k)
                stats['removed_page_numbers' if s.isdigit() else 'removed_running_headers'] += 1
                continue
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
                if k in drop:  # an absorbed paragraph's tag ids go into the paragraph it joins
                    keep = anchors(m.group(0))
                    pieces.append(f'<div>{keep}</div>' if keep else '')
                cursor = m.end()
                continue
            pieces.append(t[cursor:m.start()])
            inner = m.group(2).rstrip()
            for j in merge_into.get(k, []):
                nxt = anchors(matches[j].group(1)) + matches[j].group(2).strip()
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
    toc_names += [resolve(opf, i.get('href')) for i in manifest_items if 'nav' in (i.get('properties') or '').split()]
    for n in toc_names + [n for n in zin.namelist() if n.lower().endswith(('.html', '.xhtml', '.htm'))]:
        if n not in out_texts and n in zin.namelist():
            out_texts[n] = zin.read(n).decode('utf8', 'replace')
    # Calibre sometimes writes lang="" on <html>; use the book's declared language instead.
    language = pkg.find('{*}metadata/{*}language')
    if language is not None and language.text and language.text.strip():
        lang = html.escape(language.text.strip())
        for n, t in out_texts.items():
            fixed = re.sub(r'(<html\b[^>]*?\b(?:xml:)?lang=)(["\'])\2', lambda m: f'{m.group(1)}"{lang}"', t, count=1)
            fixed = re.sub(r'(<html\b[^>]*?\b(?:xml:)?lang=)(["\'])\2', lambda m: f'{m.group(1)}"{lang}"', fixed, count=1)
            if fixed != t:
                out_texts[n] = fixed
                stats['fixed_empty_lang'] += 1
    known = set(out_texts)
    opf_text = split_at_toc(out_texts, opf, opf_text, {path: i for i, path in items.items()},
                            [n for n in toc_names if n in out_texts], set(zin.namelist()) | known, stats)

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
