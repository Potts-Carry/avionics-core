# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
import json, re, subprocess, sys
shard, of = int(sys.argv[1]), int(sys.argv[2])
faults = json.load(open('.github/trial/faults.txt', encoding='utf-8'))[shard - 1::of]
def run(crate, name):
    c = ['cargo', 'test', '--locked', '-p', crate, '--lib', '--no-fail-fast', name]
    try: r = subprocess.run(c, capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired: return 'HUNG', ''
    out = re.sub(r'\x1b\[[0-9;]*m', '', r.stdout + r.stderr)
    ran = re.search(r'test result: .*? failed', out)
    if not ran: return 'NOT BUILT' if 'could not compile' in out else 'NOTHING RUN', out[-1500:]
    if ' 0 passed; 0 failed' in ran.group(0): return 'NOTHING RUN', name
    failed = sorted(set(re.findall(r'^test (\S+) \.\.\. FAILED', out, re.M)))
    return ('FAILS' if failed else 'passes'), f'{failed} {ran.group(0)}'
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
