#!/usr/bin/env python3
"""`source` of files whose commands act on the agent (run, print, init-soar, wm add, ...):
Soar sources such a file command by command, so rules after a `run` load after it. Each case
below is written to a temporary folder, sourced by Soar 9.6.6's CLI and by soar-lite
(`-s main.soar -s mark.soar -s after.soar`), and the outputs are compared after the banners.

Env: SOAR966, SOAR_RUST (soar-lite). Usage: tools/srccmp/srccmp.py [-v]
"""
import os, re, subprocess, sys, tempfile
os.environ.setdefault('KJMERGE', '0')  # compare with Soar: Soar-Rust's merge-justifications off
os.environ.setdefault('KSMEMCUE', '0')  # compare with Soar: Soar-Rust's smem-cue-tests off
os.environ.setdefault('KLTMLINKS', '0')  # compare with Soar: Soar-Rust's add-ltm-links off
os.environ.setdefault('KETRACE', '0')  # compare with Soar: Soar-Rust's eligibility traces off
os.environ.setdefault('SOAR_RETE_VALUE_ORDER', '0')  # compare with Soar: Soar-Rust's value-join reordering off (it changes firing order within a wave)
os.environ.setdefault('KMAFIRST', '0')  # compare with Soar: multi-attributes --whole-file off

S966 = os.environ['SOAR966']
RUST = os.environ['SOAR_RUST']
senv = dict(os.environ, LD_LIBRARY_PATH=S966, SOAR_HOME=S966)
AFTER = 'print --stack\nfc\nprint -d 2 s1\nsoar max-elaborations\nsoar max-goal-depth\n'

ELAB = '''sp {p (state <s> ^superstate nil) --> (<s> ^operator <o> +) (<o> ^name x)}
sp {q (state <s> ^operator <o>) --> (<s> ^done yes)}
'''
CASES = {
    'nested': {
        'main.soar': 'sp {a (state <s> ^superstate nil) --> (<s> ^a 1)}\nsource t1.soar\nsp {b (state <s> ^superstate nil) --> (<s> ^b 1)}\n',
        't1.soar': 'srand 3\n' + ELAB + 'run 2\nprint --stack\nsp {r (state <s> ^done yes) --> (write |r fired| (crlf))}\necho hi\nrun 1\n',
    },
    'run-first': {
        'main.soar': 'run 1\n' + ELAB + 'run 2\n',
    },
    'replace-excise': {
        'main.soar': ELAB + 'run 1\nsp {q (state <s> ^operator <o>) --> (<s> ^done2 yes)}\nexcise p\nrun 2\nmatches\n',
    },
    'init': {
        'main.soar': ELAB + 'run 2\ninit-soar\nrun 1\npreferences s1 operator\nfc\n',
    },
    'pushd': {
        'main.soar': 'pushd sub\nsource s.soar\npopd\nrun 1\n',
        'sub/s.soar': ELAB + 'source t.soar\nrun 1\n',
        'sub/t.soar': 'sp {t (state <s> ^done yes) --> (<s> ^t 1)}\n',
    },
    'error': {
        'main.soar': ELAB + 'run 1\nrun -x\nsp {never (state <s> ^done yes) --> (<s> ^never 1)}\n',
    },
    'settings': {
        'main.soar': ELAB + 'run 1\nsoar max-elaborations 5\nsoar max-elaborations\nrun 1\n',
    },
    'second-source': {
        'main.soar': 'source r1.soar\nsource r2.soar\nrun 1\nsoar max-elaborations\n',
        'r1.soar': 'sp {a (state <s> ^superstate nil) --> (<s> ^a 1)}\n',
        'r2.soar': 'srand 7\nsp {b (state <s> ^superstate nil) --> (write (rand-int 1000) (crlf))}\nsoar max-elaborations 3\n',
    },
    'wm-add': {
        'main.soar': ELAB + 'run 1\nwm add s1 foo bar\nprint s1\nsp {f (state <s> ^foo bar) --> (<s> ^seen-foo yes)}\nrun 1\n',
    },
    'trace-change': {
        'main.soar': ELAB + 'trace 0\nrun 1\ntrace 1\nsp {g (state <s> ^done yes) --> (<s> ^g 1)}\nrun 1\n',
    },
    'aliases': {
        'main.soar': ELAB + 'd\np s1\nstep\ne\n',
    },
    'init-overwrite': {
        'main.soar': 'sp {p (state <s> ^superstate nil) --> (<s> ^x 1)}\necho ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789abcdefghijklmnopqrstuvwxyz\ninit-soar\n',
    },
    'dup-after-run': {
        'main.soar': ELAB + 'run 1\nsp {qtwo (state <s> ^operator <o>) --> (<s> ^done yes)}\ngp {g (state <s> ^done [yes no]) --> (<s> ^gp 1)}\nrun 1\n',
    },
    'newline-count': {
        'main.soar': ELAB + 'source n.soar\nrun 1\n',
        'n.soar': 'echo nested\n',
    },
    'newline-count-norun': {
        'main.soar': ELAB + 'source n.soar\necho done\n',
        'n.soar': 'echo nested\n',
    },
    'multi-attr': {
        'main.soar': ELAB + 'run 1\nmulti-attributes foo 5\nsp {m (state <s> ^foo <f> ^bar <b> ^operator <o>) --> (<s> ^m 1)}\nrun 1\nprint m\n',
    },
    'indiff': {
        'main.soar': 'sp {pa (state <s> ^superstate nil) --> (<s> ^operator <o> + =) (<o> ^name a)}\nsp {pb (state <s> ^superstate nil) --> (<s> ^operator <o> + =) (<o> ^name b)}\nsrand 1\nrun 1\ndecide indifferent-selection --first\ndecide indifferent-selection\ninit-soar\nrun 1\n',
    },
    'smem': {
        'main.soar': 'smem --enable\nsmem --add {(@1 ^name foo)}\n' + ELAB + 'run 1\nsmem --print\nsmem --add {(@2 ^name bar)}\nsmem --print\n',
    },
    'max-elab-getter-only': {
        'main.soar': ELAB + 'soar max-elaborations\n',
    },
    'bad-names': {
        'main.soar': ELAB + 'sp {p1a (state <s> ^superstate nil) --> (<s> ^ok 1)}\nsp {p1 (state <s> ^superstate nil) --> (<s> ^x 1)}\n',
    },
    'bad-name-int': {
        'main.soar': ELAB + 'sp {12 (state <s> ^superstate nil) --> (<s> ^x 1)}\n',
    },
    'bad-name-var': {
        'main.soar': ELAB + 'run 1\nsp {<x> (state <s> ^superstate nil) --> (<s> ^x 1)}\n',
    },
    'bad-setting-0': {'main.soar': ELAB + 'foo bar\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-1': {'main.soar': ELAB + 'decide indifferent-selection --zz\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-2': {'main.soar': ELAB + 'numeric-indifferent-mode --zz\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-3': {'main.soar': ELAB + 'decide zz\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-4': {'main.soar': ELAB + 'soar zz 1\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-5': {'main.soar': ELAB + 'multi-attributes foo x\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-6': {'main.soar': ELAB + 'multi-attributes foo 3 4\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-7': {'main.soar': ELAB + 'smem --zz\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-8': {'main.soar': ELAB + 'smem --set bogus 1\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-9': {'main.soar': ELAB + 'srand x\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-10': {'main.soar': ELAB + 'soar max-elaborations x\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-11': {'main.soar': ELAB + 'soar max-elaborations -3\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-12': {'main.soar': ELAB + 'soar max-goal-depth 5x\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'bad-setting-13': {'main.soar': ELAB + 'soar max-goal-depth x\n' + 'sp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'nested-error': {
        'main.soar': ELAB + 'source sub/a.soar\nsp {never (state <s> ^done yes) --> (<s> ^never 1)}\n',
        'sub/a.soar': 'sp {a (state <s> ^superstate nil) --> (<s> ^a 1)}\nsource b.soar\n',
        'sub/b.soar': 'sp {b (state <s> ^superstate nil) --> (<s> ^b 1)}\nfoo bar\n',
    },
    'dup-names': {
        'main.soar': ELAB + 'sp {q2 (state <x> ^operator <y>) --> (<x> ^done yes)}\nsp {q3 (state <x> ^operator <y>) --> (<x> ^done no)}\nsp {q4 (state <s> ^operator <o>) --> (<s> ^done no)}\nrun 1\n',
    },
    'dup-order': {
        'main.soar': ELAB + 'sp {r (state <s> ^a <x> ^b <y>) (<x> ^c <y>) --> (<s> ^d <x>)}\nsp {r2 (state <t> ^b <v> ^a <u>) (<u> ^c <v>) --> (<t> ^d <u>)}\nsp {r3 (state <t> ^b <v> ^a <u>) (<u> ^c <v>) --> (<t> ^d <v>)}\n',
    },
    'replaced': {
        'main.soar': ELAB + 'sp {q (state <s> ^operator <o>) --> (<s> ^done2 yes)}\nsp {q (state <s> ^operator <o>) --> (<s> ^done3 yes)}\nprint\nrun 1\n',
    },
    'gp-rules': {
        'main.soar': ELAB + 'gp {g (state <s> ^done [yes no] ^superstate [nil <x>]) --> (<s> ^gp [1 2])}\nprint -f g*3\nprint\nexcise g*2\nrun 1\n',
    },
    'pushd-missing': {'main.soar': ELAB + 'pushd nodir\nsp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'popd-empty': {'main.soar': ELAB + 'popd\nsp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n'},
    'pushd-no-arg': {'main.soar': ELAB + 'pushd\n'},
    'pushd-dots': {
        'main.soar': ELAB + 'pushd sub/../sub/.\nsource s.soar\npopd\nrun 1\nprint --filename s\n',
        'sub/s.soar': 'sp {s (state <s> ^superstate nil) --> (<s> ^a 1)}\n',
    },
    'gp-error': {
        'main.soar': ELAB + 'gp {g (state <s> ^done [yes]) --> (<s> ^gp 1)}\nsp {b (state <s> ^superstate nil) --> (<s> ^y 1)}\n',
    },
    'smem-ops': {
        'main.soar': 'smem --enable\nsmem --add {(@1 ^name foo) (@2 ^name bar ^num 3)}\nsmem --remove {(@2 ^num 3)}\nsmem --print\nsmem --clear\nsmem --print\n' + ELAB,
    },
    'no-run': {
        'main.soar': ELAB + 'echo plain\n',
    },
}


def strip_soar(t):
    ls = t.split('\n')
    i = next(k for k, l in enumerate(ls) if l.startswith('Sourcing input file'))
    t = '\n'.join(l for l in ls[i + 1:] if not l.startswith('Sourcing input file'))
    # (its prompt shows when it reads the end of its input before it quits)
    t = re.sub(r'\n+soar % \n*$', '\n', t)
    # (Soar's CLI ends each -s file's result with a newline of its own)
    return re.sub(r'\n\n(##### after\nTotal: 0 productions sourced\.\n)\n', r'\n\1', t)


def strip_rust(t):
    ls = t.split('\n')
    i = next(k for k, l in enumerate(ls) if l.startswith('Mirrors Soar'))
    t = '\n'.join(ls[i + 1:])
    return re.sub(r'soar % $', '', t)


bad = 0
for name, files in CASES.items():
    d = tempfile.mkdtemp()
    for f, txt in files.items():
        os.makedirs(os.path.dirname(os.path.join(d, f)), exist_ok=True)
        open(os.path.join(d, f), 'w').write(txt)
    open(os.path.join(d, 'after.soar'), 'w').write(AFTER)
    open(os.path.join(d, 'mark.soar'), 'w').write('echo "##### after"\n')
    s = strip_soar(subprocess.run([os.path.join(S966, 'soar'), '-n', '-s', 'main.soar', '-s', 'mark.soar', '-s', 'after.soar'], cwd=d, env=senv,
                                  stdin=subprocess.DEVNULL, capture_output=True, text=True).stdout)
    r = strip_rust(subprocess.run([RUST, '-s', 'main.soar', '-s', 'mark.soar', '-s', 'after.soar'], cwd=d, stdin=subprocess.DEVNULL,
                                  capture_output=True, text=True).stdout)
    ok = s.rstrip('\n') == r.rstrip('\n')
    bad += not ok
    print('%-16s %s' % (name, 'same' if ok else 'DIFFERS'))
    if not ok or '-v' in sys.argv:
        import difflib
        print(''.join(difflib.unified_diff(s.splitlines(1), r.splitlines(1), 'soar', 'rust')))
print('%d / %d cases match' % (len(CASES) - bad, len(CASES)))
sys.exit(bad > 0)
