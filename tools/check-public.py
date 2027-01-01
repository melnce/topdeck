#!/usr/bin/env python3
"""Checks that a folder is safe to put in the public repo: no printed card texts,
card images or keys. Usage: check-public.py FOLDER CARDS_JSON  (exit 1 = problems)"""
import base64, json, os, re, sys
root, cards = sys.argv[1], sys.argv[2]
IMG = ('.jpg', '.jpeg', '.png', '.webp', '.avif', '.gif')
KEY = re.compile(r'gh[pousr]_\w{20,}|github_pat_\w{20,}|sk-[\w-]{20,}|AKIA[A-Z0-9]{16}|BEGIN [A-Z ]*PRIVATE KEY')
SKIP = {'.git', 'target', 'node_modules'}

def norm(s):
    return re.sub(r'\s+', ' ', s.replace('\\n', ' ').replace('\\"', '"'))

lines = {norm(l).strip() for c in json.load(open(cards))['cards'] for l in (c.get('oracle_text') or '').split('\n')}
lines = {l for l in lines if len(l) > 25}   # shorter lines are bare keywords and mana abilities
if not lines: sys.exit('no card texts to compare with')
bad = 0
for d, ds, fs in os.walk(root):
    ds[:] = [x for x in ds if x not in SKIP]
    for f in fs:
        p = os.path.join(d, f); why = []
        raw = open(p, 'rb').read().decode('utf8', 'ignore')
        body = raw
        for m in re.findall(r'[A-Za-z0-9+/]{1000,}={0,2}', raw):   # wasm packed into engine.js
            body += base64.b64decode(m + '=' * (-len(m) % 4)).decode('utf8', 'ignore')
        b = norm(body); n = sum(l in b for l in lines)
        if n: why.append(f'{n} card text lines')
        if f.lower().endswith(IMG): why.append('image file')
        if KEY.search(raw): why.append('looks like a key')
        if f.endswith('.env'): why.append('env file')
        if why: bad += 1; print(p, '-', ', '.join(why))
print('problems in', bad, 'files' if bad != 1 else 'file')
sys.exit(bool(bad))
