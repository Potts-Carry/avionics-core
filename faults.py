"""Puts one error after the other into the Mach number and the temperature and looks whether the tests find it."""
import subprocess, sys

L = 'crates/avionics-base/src/laws/air.rs'
A = 'adapters/avionics-xplane/src/sensing/air.rs'
S = 'adapters/avionics-xplane/src/sensing.rs'
D = 'adapters/avionics-xplane/src/datarefs.rs'
C = [
    ('law: exponent', L, '1.0 + 0.2 * mach * mach, 3.5', '1.0 + 0.2 * mach * mach, 2.5'),
    ('law: incompressible', L, 'SEA_PA * (pow(1.0 + 0.2 * mach * mach, 3.5) - 1.0)', 'SEA_PA * 0.7 * mach * mach'),
    ('law: total pressure', L, '(pow(1.0 + 0.2 * mach * mach, 3.5) - 1.0)', 'pow(1.0 + 0.2 * mach * mach, 3.5)'),
    ('law: no end', L, '(0.0..=1.0).contains(&mach).then_some(impact_pa)', 'Some(impact_pa)'),
    ('law: below zero', L, '(0.0..=1.0).contains(&mach).then_some(impact_pa)', '(mach <= 1.0).then_some(impact_pa)'),
    ('pressure of sea level', A, 'static_pressure(Feet(feet))', 'static_pressure(Feet(0.0 * feet))'),
    ('no number is out of range', A, 'if !knots.is_finite() || !feet.is_finite() {', 'if false {'),
    ('failure lost where no law holds', A, 'speed_and_altitude.filter(|_| !failed)', 'speed_and_altitude'),
    ('beyond the law is no data', A, 'mach.map_or(Reading::failed(Failure::OutOfRange),', 'mach.map_or(Reading::no_data(),'),
    ('airspeed failure lost', S, 'failed(datarefs::AIRSPEED_FAILS) || failed(datarefs::ALTITUDE_FAILS)', 'failed(datarefs::ALTITUDE_FAILS)'),
    ('altitude failure lost', S, 'failed(datarefs::AIRSPEED_FAILS) || failed(datarefs::ALTITUDE_FAILS)', 'failed(datarefs::AIRSPEED_FAILS)'),
    ('thermometer never fails', S, 'reading(failed(datarefs::THERMOMETER_FAILS), celsius, range)', 'reading(unit, celsius, range)'),
    ('thermometer outlives its unit', S, 'reading(failed(datarefs::THERMOMETER_FAILS), celsius, range)', 'reading(record.has_failed(datarefs::THERMOMETER_FAILS), celsius, range)'),
    ('asked without a thermometer', D, 'if fitted.ranges.outside_temperature.is_some() {', 'if true {'),
]


def run():
    r = subprocess.run(['cargo', 'test', '--locked', '--no-fail-fast', '-p', 'avionics-base', '-p', 'avionics-xplane', '--lib'], capture_output=True, text=True)
    if r.returncode == 0:
        return 'passes', r
    return ('caught' if 'test result: FAILED' in r.stdout else 'NO BUILD'), r


state, r = run()
print('without an error:', state, flush=True)
if state != 'passes':
    print(r.stdout[-3000:], r.stderr[-3000:])
    sys.exit(1)
bad = 0
for name, path, a, b in C:
    s = open(path, encoding='utf8').read()
    n = s.count(a)
    if n != 1:
        bad += 1
        print(name, 'NOT PUT IN', n, flush=True)
        continue
    try:
        open(path, 'w', encoding='utf8', newline='\n').write(s.replace(a, b))
        state, r = run()
    finally:
        open(path, 'w', encoding='utf8', newline='\n').write(s)
    bad += state != 'caught'
    print(name, '-', 'NOT CAUGHT' if state == 'passes' else state, flush=True)
    if state == 'NO BUILD':
        print(r.stderr[-1500:], flush=True)
print('END', len(C), 'bad', bad)
sys.exit(bad != 0)
