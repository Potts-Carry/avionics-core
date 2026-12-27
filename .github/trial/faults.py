# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
import json, re, subprocess, sys
shard, of = int(sys.argv[1]), int(sys.argv[2])
faults = json.load(open('.github/trial/faults.txt', encoding='utf-8'))[shard - 1::of]
def run(crate, name):
    c = ['cargo', 'nextest', 'run', '--locked', *crate.split(), '--lib', '--no-fail-fast', '-E', f'test(/{name}/)']
    try: r = subprocess.run(c, capture_output=True, text=True, timeout=1500)
    except subprocess.TimeoutExpired: return 'HUNG', ''
    out = re.sub(r'\x1b\[[0-9;]*m', '', r.stdout + r.stderr)
    ran = re.search(r'Summary .*', out)
    if not ran: return 'NOT BUILT' if 'could not compile' in out else 'NOTHING RUN', out[-1500:]
    failed = sorted(set(re.findall(r'(?:FAIL|SIGABRT|SIGSEGV) \[[^\]]*\](?: *\([^)]*\))? *(.*)', out)))
    why = re.findall(r'panicked at [^\n]*\n([^\n]*)', out)[:1]
    return ('FAILS' if failed else 'passes'), f'{failed} {why} {ran.group(0)}'
sound = {}
for name, path, a, b, test, crate in faults:
    if (crate, test) not in sound: sound[crate, test] = run(crate, test); print('whole |', test, '|', *sound[crate, test], flush=True)
wrong = [t for t, (v, _) in sound.items() if v != 'passes']
for name, path, a, b, test, crate in faults:
    s = open(path, encoding='utf-8', newline='').read()
    assert s.count(a) == 1, name
    open(path, 'w', encoding='utf-8', newline='').write(s.replace(a, b))
    try: v, why = run(crate, test)
    finally: open(path, 'w', encoding='utf-8', newline='').write(s)
    if v != 'FAILS': wrong.append(name)
    print('caught' if v == 'FAILS' else 'NOT CAUGHT ' + v, '|', name, '|', why, flush=True)
print(len(faults), 'faults, wrong:', wrong); sys.exit(bool(wrong))
