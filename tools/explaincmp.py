#!/usr/bin/env python3
"""Check of `explain` and `chunk stats` (Soar-Rust build) against Soar 9.6.6: for each program of
cmcsoar's chunk test sets, record everything during its run, then walk the explanations with the
same commands in both: the summary and lists, and for each recorded rule its trace, formation,
identity analysis, constraints and statistics and each of its instantiations' two traces. The
order of the lists of rules is by address in Soar, so those are compared as sets.
Also `visualize`: working memory, semantic memory and an episode at the end, and each recorded
rule's graphs. 9.6.6's three slips in those (see cli/visualize.rs) are put right before comparing,
and what goes by address there (identifiers, an identifier's augmentations, links) is sorted.
Usage: SOAR_RUST=bin tools/explaincmp.py [SET/NAME-REGEX]   (needs CMCSOAR, SOAR966)
JUST=0: without `explain justifications on`; PRE='a;b': commands before the program is sourced;
MAXR (12) and MAXI (25): rules and instantiations walked per program; VIZ=0: no graphs; SHOW=n lines of context;
JOBS (4). A program that crashes Soar is reported and not counted as a mismatch."""
import os, re, subprocess, sys, tempfile, glob
from concurrent.futures import ThreadPoolExecutor
for v in ('KJMERGE', 'KSMEMCUE', 'KLTMLINKS', 'KETRACE', 'SOAR_RETE_VALUE_ORDER', 'KMAFIRST'): os.environ.setdefault(v, '0')
HERE = os.path.dirname(os.path.abspath(__file__))
CM = os.environ['CMCSOAR']
RUST = os.environ.get('SOAR_RUST', os.path.join(HERE, '..', 'target', 'release', 'soar-lite'))
pat = re.compile(sys.argv[1] if len(sys.argv) > 1 else '.')
MAXR, MAXI, SHOW = (int(os.environ.get(k, d)) for k, d in (('MAXR', 12), ('MAXI', 25), ('SHOW', 3)))
PRE = [c for c in os.environ.get('PRE', '').split(';') if c.strip()]
SETS = os.environ.get('SETS', 'chunkall,chunkdeep,chunkdemo,chunkextra,chunkmem,svschunk').split(',')
tmp = tempfile.mkdtemp()

def run(kind, cmds, tag, cwd):
    p = os.path.join(tmp, tag + '.' + kind + '.txt')
    open(p, 'w').write('\n'.join(cmds) + '\n')
    argv = [RUST, '--commands', p] if kind == 'rust' else [sys.executable, os.path.join(HERE, 'cli', 'soarrun.py'), p]
    try:
        r = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, text=True, errors='replace', cwd=cwd, timeout=240)
        return r.stdout, r.returncode
    except subprocess.TimeoutExpired as e:
        return (e.stdout or b'').decode(errors='replace'), 'timeout'

def sections(out, cmds):
    secs, rest = [], out
    for c in cmds:
        h = rest.find('### ' + c + '\n')
        if h < 0: break
        if secs: secs[-1] += rest[:h]
        rest = rest[h + len(c) + 5:]
        secs.append('')
    if secs: secs[-1] += rest
    return secs

def graph(c, s):
    s = s.replace('<FONTCOLOR', '<FONT COLOR')
    s = re.sub(r'</TD>( (?:[+\-!~=]|&[lg]t;)) </TR>', r'\1</TD> </TR>', s)
    s = re.sub(r'</TD>([+\-!~=]|&[lg]t;)<TD', r' \1</TD><TD', s)
    s = re.sub(r'(PORT="c_\d+_)r("> <TABLE)', r'\1l\2', s)
    if 'shape = "box" style = "rounded"' in s:
        s = re.sub(r'-> chunk(\d+)\[', r'-> rule\1[', s)
    if c.startswith('visualize epmem'): return sorted(re.sub(r'\b(ID|C)_\d+', r'\1', s).split('\n'))
    if c.startswith(('visualize wm', 'visualize smem')):
        # (a node format's constants are numbered as they come; two of 9.6.6's can share a name)
        names, L = {}, s.split('\n')
        for i, x in enumerate(L):
            m = re.fullmatch(r'   "([^"]*)" \[', x)
            if m and i + 3 < len(L) and 'shape = "box"' in L[i + 2]:
                names[m[1]] = re.search(r'label = "([^"]*)"', L[i + 3])[1] + '#'
            L[i] = re.sub(r'"([^"]*)"(?= \[$|:n)', lambda m: '"' + names.get(m[1], m[1]) + '"', x)
        s = '\n'.join(L)
        s = re.sub(r'(\n   graph .*)', r'\1\n', s)
        out = []
        for b in re.split(r'\n\n+|\n(?="[^\n]*:s -> )', re.sub(r'\n}$', '', s)):
            t = re.search(r'COLSPAN="3">(.*?)</TD>', b)
            if t: out += [t[1]] + [t[1] + ' ' + x.strip() for x in b.split('\n') if x.strip().startswith('<TR>')]
            else: out.append(b.strip())
        return sorted(out)
    # (a rule's instantiations are recorded in the order of their addresses, and their conditions
    # and actions numbered, and colors given out, in that order)
    s = re.sub(r'(\n   graph .*)', r'\1\n', s)
    s = re.sub(r'(\n   (?:rule|chunk)\d+(?::\S+)?\s?-> )', r'\n\1', s, count=1)
    B = [b.strip('\n') for b in re.split(r'\n\n(?=   (?:rule|chunk)\d+)', s)]
    num = lambda b: int(re.match(r'   (?:rule|chunk)(\d+) \[', b)[1])
    N = [b for b in B if re.match(r'   (?:rule|chunk)\d+ \[', b)]
    s = '\n'.join([b for b in B if b not in N][:1] + sorted(N, key=num) + [b for b in B if b not in N][1:])
    seen = {}
    for x in re.findall(r'(?<=PORT=")[ac]_\d+|BGCOLOR="#\w+"', s): seen.setdefault(x, x[0] + str(len(seen)))
    s = re.sub(r'(?<=[":])[ac]_\d+|BGCOLOR="#\w+"', lambda m: seen.get(m[0], m[0]), s)
    L = s.split('\n')
    ch = [x for x in L if re.match(r'   rule\d+(:\S+)?\s?-> ', x)]
    return [x for x in L if x not in ch] + sorted(ch)

def norm(c, s):
    if c.startswith('visualize ') and 'digraph' in s: return graph(c, s.rstrip('\n'))
    L = [x.rstrip() for x in s.rstrip('\n').split('\n')]
    if c == 'explain' or c.startswith('explain list'):
        # (which ten rules a summary shows is by address too)
        L = [y for x in L for y in (x.split(': ', 1) if 'available for explanation: ' in x else [x])]
        rules = [x for x in L if re.search(r'\(c \d+\)$', x) and not x.startswith('Current')]
        L = [x for x in L if x not in rules] + ([] if c == 'explain' and any('Only listed the first' in x or len(rules) >= 10 for x in L) else sorted(x.strip() for x in rules))
    if c == 'explain formation':
        # (the rule firings behind a chunk are in address order too)
        n = [k for k, x in enumerate(L) if re.match(r'   i \d+ \(', x)]
        if n: L[n[0]:n[-1]+1] = sorted(L[n[0]:n[-1]+1])
        # (and so are the instantiations that made extra results)
        n = next((k for k, x in enumerate(L) if 'instantiation(s) that created extra results' in x), None)
        if n is not None:
            m = next((k for k, x in enumerate(L) if x.startswith('This chunk summarizes')), len(L))
            L[n+1:m] = sorted(L[n+1:m])
    if c == 'explain stats':
        n = [k for k, x in enumerate(L) if re.match(r'(Child result instantiations:)? +i \d+ \(', x)]
        if n: L[n[0]:n[-1]+1] = sorted(x.split(':')[-1].strip() for x in L[n[0]:n[-1]+1])
    return L

def one(f):
    name = os.path.relpath(f, os.path.join(CM, 'tests'))[:-5]
    tag = name.replace('/', '_')
    n = open(f[:-5] + '.n').read().strip()
    head = ['explain all on'] + (['explain justifications on'] if os.environ.get('JUST') != '0' else []) + \
        ['decide indifferent-selection --first', 'srand 0'] + PRE + ['source ' + f, 'run ' + n]
    cmds = head + ['chunk stats', 'explain', 'explain list-chunks', 'explain list-justifications']
    out, rc = run('rust', cmds, tag, os.path.dirname(f))
    s = sections(out, cmds)
    if rc != 0 or len(s) < len(cmds): return name, 'bad', [f'rust failed ({rc}) in `{cmds[len(s)-1]}`']
    ids = []
    for t in s[-2:]: ids += re.findall(r'\(c (\d+)\)$', t, re.M)[-MAXR:]
    walk = []
    for i in ids:
        walk.append((i, ['explain chunk ' + i, 'explain formation', 'explain identity', 'explain constraints', 'explain stats', 'explain wm-trace', 'explain formation']))
    # (the instantiations are those the rule's formation names)
    c2 = cmds + [c for _, w in walk for c in w + ['explain explanation-trace']]
    out, rc = run('rust', c2, tag, os.path.dirname(f))
    s = sections(out, c2)
    full, k = list(cmds), len(cmds)
    viz = os.environ.get('VIZ') != '0'
    if viz:
        full += ['visualize generate-image off', 'visualize viewer-launch off', 'visualize use-same-file on', 'visualize print on',
                 'visualize file-name ' + os.path.join(tmp, tag), 'visualize wm', 'visualize wm s1 3', 'visualize smem', 'visualize epmem 1',
                 'visualize memory-format node', 'visualize architectural-wmes on', 'visualize wm', 'visualize separate_states off', 'visualize wm s1 2']
    for i, w in walk:
        form = s[k + 1] if k + 1 < len(s) else ''
        inst = sorted({int(x) for x in re.findall(r'^   i (\d+) \(', form, re.M)})[:MAXI]
        v1 = ['visualize ebc_analysis', 'visualize identity_graph', 'visualize color-identities on', 'visualize use-joined-identities off', 'visualize instantiations',
              'visualize last-item-printed', 'visualize color-identities off', 'visualize use-joined-identities on'] if viz else []
        v2 = ['visualize last-item-printed', 'visualize ebc_analysis', 'visualize rule-format name', 'visualize ebc_analysis', 'visualize rule-format full'] if viz else []
        full += w[:5] + v1 + [f'explain instantiation {x}' for x in inst] + w[5:] + v2 + [f'explain instantiation {x}' for x in inst] + ['explain explanation-trace']
        k += len(w) + 1
    a, ra = run('rust', full, tag, os.path.dirname(f))
    b, rb = run('soar', full, tag, os.path.dirname(f))
    sa, sb = sections(a, full), sections(b, full)
    bad, seen = [], 0
    crash = rb != 0
    for j, c in enumerate(full):
        if j >= len(sb) or (crash and j == len(sb) - 1): break
        x, y = norm(c, sb[j]), norm(c, sa[j]) if j < len(sa) else ['<missing>']
        if x != y:
            seen += 1
            if seen > 1: continue
            q = next((q for q in range(max(len(x), len(y))) if x[q:q+1] != y[q:q+1]), 0)
            under = next((full[t] for t in range(j, -1, -1) if full[t].startswith('explain chunk ')), '')
            bad.append(f'`{c}` ({under}) line {q+1}')
            if c.startswith('visualize'):
                x, y, q = [z for z in x if z not in y] or x, [z for z in y if z not in x] or y, 1
            bad += ['   soar| ' + L for L in x[max(0, q-1):q+SHOW]] + ['   rust| ' + L for L in y[max(0, q-1):q+SHOW]]
    if ra != 0: bad.append(f'rust exit {ra}')
    if seen > 1: bad.append(f'   ({seen} of {len(full)} commands differ)')
    if bad: return name, 'bad', bad
    return (name, 'crash', [f'Soar stopped ({rb}) in `{full[min(len(sb), len(full)) - 1]}` after {len(sb)} of {len(full)} commands, same until then']) if crash else (name, 'ok', [str(len(full))])

progs = [f for s in SETS for f in sorted(glob.glob(os.path.join(CM, 'tests', s, '*.soar')))
         if os.path.exists(f[:-5] + '.n') and not f.endswith('.pre.soar') and pat.search(os.path.relpath(f, os.path.join(CM, 'tests')))]
count, ncmd = {'ok': 0, 'bad': 0, 'crash': 0}, 0
with ThreadPoolExecutor(int(os.environ.get('JOBS', 4))) as ex:
    for name, st, why in ex.map(one, progs):
        count[st] += 1
        if st == 'ok': ncmd += int(why[0])
        else: print(f'== {name} {st}: ' + '\n'.join(why), flush=True)
print(f"TOTAL {count['ok']} same ({ncmd} commands), {count['bad']} differ, {count['crash']} crash Soar and are the same until then, of {len(progs)}")
