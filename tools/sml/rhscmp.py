#!/usr/bin/env python3
"""Client right-hand-side functions over SML: rhscmp_client.py (Soar 9.6.6's Python client)
against a Soar 9.6.6 kernel (soarserver.py) and against soar-sml; the transcripts must match.
Usage: SOAR966=... SOAR_SML=.../soar-sml tools/sml/rhscmp.py"""
import os, socket, subprocess, sys, time
HERE = os.path.dirname(os.path.abspath(__file__))
RUST = os.environ.get('SOAR_SML', os.path.join(HERE, '..', '..', 'target', 'release', 'soar-sml'))
def free_port():
    s = socket.socket(); s.bind(('127.0.0.1', 0)); p = s.getsockname()[1]; s.close(); return p
def run(server):
    port = free_port()
    cmd = [sys.executable, os.path.join(HERE, 'soarserver.py'), str(port)] if server == 'soar' else [RUST, '--port', str(port), '--agent', 'soar1']
    srv = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    for _ in range(100):
        try: socket.create_connection(('127.0.0.1', port)).close(); break
        except OSError: time.sleep(0.1)
    try:
        env = dict(os.environ, SML_PORT=str(port))
        env.pop('GRAPH', None)
        out = subprocess.run([sys.executable, os.path.join(HERE, 'rhscmp_client.py')], capture_output=True, text=True, env=env, timeout=120).stdout
        return [l for l in out.splitlines() if 'permissions for client' not in l]
    finally:
        srv.kill()
s, r = run('soar'), run('rust')
print('same (%d lines)' % len(s) if s == r else 'DIFF\n' + '\n'.join(s) + '\n----\n' + '\n'.join(r))
