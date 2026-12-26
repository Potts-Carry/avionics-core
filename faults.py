"""Puts one error after the other into X-Plane's receivers and looks whether the tests find it."""
import subprocess, sys

R = 'adapters/avionics-xplane/src/sensing/receivers.rs'
D = 'adapters/avionics-xplane/src/datarefs/receivers.rs'
S = 'adapters/avionics-xplane/src/sensing.rs'
C = [
    ('beam sign', R, 'wrap_180(bearing - course)', 'wrap_180(course - bearing)'),
    ('beam not wrapped', R, 'wrap_180(bearing - course)', '(bearing - course)'),
    ('behind not folded on the right', R, '        180.0 - right\n', '        right\n'),
    ('behind not folded on the left', R, '        -180.0 - right\n', '        right\n'),
    ('behind the other side', R, '        180.0 - right\n', '        right - 180.0\n'),
    ('beam in degrees', R, 'beam / NavSignal::NOMINAL_BEAM_FULL.0', 'beam'),
    ('beam cut off', R, 'beam / NavSignal::NOMINAL_BEAM_FULL.0', '(beam / NavSignal::NOMINAL_BEAM_FULL.0).clamp(-1.0, 1.0)'),
    ('slope sign', R, '-down / DOTS', 'down / DOTS'),
    ('slope in dots', R, '-down / DOTS', '-down'),
    ('slope never at least', R, 'down.is_some_and(|down| down.abs() >= DOTS - NEAR)', 'false'),
    ('slope at least on one side', R, 'down.abs() >= DOTS - NEAR', 'down >= DOTS - NEAR'),
    ('slope flag unread', R, 'is_there && !record.flag(&Signal::SlopeFlag.of(index))', 'is_there'),
    ('slope kind unread', R, 'is_there && !record.flag', '!record.flag'),
    ('radial is the bearing', R, 'wrap_360(bearing + 180.0)', 'wrap_360(bearing)'),
    ('radial not wrapped', R, 'wrap_360(bearing + 180.0)', '(bearing + 180.0)'),
    ('localizer failure unread', R, 'record.has_failed(LOCALIZER_FAILS) && ', 'false && '),
    ('localizer failure everywhere', R, ' && on.khz.valid().is_some_and(is_of_a_localizer)', ''),
    ('slope failure unread', R, 'if record.has_failed(SLOPE_FAILS)', 'if false'),
    ('dme failure unread', R, 'record.has_failed(DME_FAILS)', 'false'),
    ('marker failure unread', R, 'record.has_failed(MARKERS_FAIL)', 'false'),
    ('no wait after tuning', R, 'Duration::from_secs(2)', 'Duration::ZERO'),
    ('wait too long', R, 'Duration::from_secs(2)', 'Duration::from_secs(3)'),
    ('same letters not awaited', R, '!read || (before.is_some() && before == letters)', '!read'),
    ('no letters not awaited', R, '!read || (before', '(before'),
    ('wait at the first record', R, 'if self.khz.is_some() && self.khz != khz', 'if self.khz != khz'),
    ('letters stay without a station', R, 'letters: if is(SLOPE) {', 'letters: if true {'),
    ('dme without power', R, '!is_fed || number(DmePart::Power) == Some(0.0)', '!is_fed'),
    ('dme on a dead bus', R, '!is_fed || number(DmePart::Power) == Some(0.0)', 'number(DmePart::Power) == Some(0.0)'),
    ('closing sign', R, 'within(value(DmePart::Closing)', 'within(value(DmePart::Closing).map(|speed| -speed)'),
    ('markers swapped', D, 'over_outer_marker",\n    "sim/cockpit2/radios/indicators/over_middle_marker', 'over_middle_marker",\n    "sim/cockpit2/radios/indicators/over_outer_marker'),
    ('letters always asked', D, 'if fitted.letters { LETTERS } else { 0 }', 'LETTERS'),
    ('not forgotten in another flight', S, '            self.receivers = Receivers::new(self.installation.letters);\n', ''),
    ('off is no failure', S, 'if !is_fed {\n        Standing::Off', 'if false {\n        Standing::Off'),
]


def run():
    r = subprocess.run(['cargo', 'test', '--locked', '-p', 'avionics-xplane', '--lib'], capture_output=True, text=True)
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
