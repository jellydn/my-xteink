"""Print KOReader's partial MD5 of each file: the hash KOSync and BookOrbit use to match a book.

KOReader reads 1024 bytes at offsets 1024 << (2*i) for i = -1..10. LuaJIT's bit.lshift(1024, -2)
is 0, so the first sample is at offset 0.

usage: python3 -I kohash.py FILE...
"""
import hashlib
import sys


def kohash(path):
    md5 = hashlib.md5()
    with open(path, 'rb') as f:
        for i in range(-1, 11):
            f.seek(1024 << (2 * i) if i >= 0 else 0)
            sample = f.read(1024)
            if not sample:
                break
            md5.update(sample)
    return md5.hexdigest()


if __name__ == '__main__':
    for p in sys.argv[1:]:
        print(kohash(p), p)
