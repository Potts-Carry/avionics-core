"""Puts one error after the other into the receivers and looks whether their tests find it."""
import subprocess, sys

P = 'adapters/avionics-simulate/src/radios.rs'
s = open(P, encoding='utf8').read()
NOTHING = 'Ok(None) => NavSignal {\n                heard: Reading::told(Heard::Nothing),\n                ..on\n            },'
SILENT = 'Ok(None) => Dme {\n                is_heard: Reading::told(false),\n                ..on\n            },'
assert NOTHING in s and SILENT in s
C = [
    ('beam sign', 'scales(ddm / LOCALIZER_FULL_SCALE_DDM)', 'scales(-ddm / LOCALIZER_FULL_SCALE_DDM)'),
    ('beam scale', 'scales(ddm / LOCALIZER_FULL_SCALE_DDM)', 'scales(ddm / GLIDE_FULL_SCALE_DDM)'),
    ('slope sign', 'scales(ddm / GLIDE_FULL_SCALE_DDM)', 'scales(-ddm / GLIDE_FULL_SCALE_DDM)'),
    ('slope scale', 'scales(ddm / GLIDE_FULL_SCALE_DDM)', 'scales(ddm / LOCALIZER_FULL_SCALE_DDM)'),
    ('never at least', 'is_least: ddm.abs() >= CLEARANCE_DDM', 'is_least: false'),
    ('always at least', 'is_least: ddm.abs() >= CLEARANCE_DDM', 'is_least: true'),
    ('at least on one side', 'is_least: ddm.abs() >= CLEARANCE_DDM', 'is_least: ddm >= CLEARANCE_DDM'),
    ('at least only beyond', 'ddm.abs() >= CLEARANCE_DDM', 'ddm.abs() > CLEARANCE_DDM'),
    ('slope at least', 'is_least: false,', 'is_least: true,'),
    ('slope where none is', 'hears_slope: Reading::told(glide_ddm.is_some())', 'hears_slope: Reading::told(true)'),
    ('dme is a nav', 'UnitKind::Dme => &mut self.dmes,', 'UnitKind::Dme => &mut self.navs,'),
    ('dme follows the radio', '        receiver.active = active.or(receiver.active);\n        receiver.standby = standby.or(receiver.standby);\n        Ok(())',
     '        receiver.active = active.or(receiver.active);\n        receiver.standby = standby.or(receiver.standby);\n        if tune.radio.kind == UnitKind::Nav {\n            for dme in &mut self.dmes {\n                dme.active = active.or(dme.active);\n            }\n        }\n        Ok(())'),
    ('half tuned', '        let standby = tune.standby.map(channel).transpose()?;\n        receiver.active = active.or(receiver.active);',
     '        receiver.active = active.or(receiver.active);\n        let standby = tune.standby.map(channel).transpose()?;'),
    ('active lost', 'active.or(receiver.active)', 'active'),
    ('standby lost', 'standby.or(receiver.standby)', 'standby'),
    ('standby of a dme taken', 'tune.radio.kind == UnitKind::Dme && tune.standby.is_some()', 'false'),
    ('any frequency', 'CHANNELS.step_by(CHANNEL)', 'CHANNELS.step_by(1)'),
    ('last channel missing', '108_000..=117_950', '108_000..=117_900'),
    ('markers blink', 'Duration::from_millis(250)', 'Duration::from_millis(0)'),
    ('markers too short', 'Duration::from_millis(250)', 'Duration::from_millis(100)'),
    ('markers too long', 'Duration::from_millis(250)', 'Duration::from_millis(500)'),
    ('markers stay', 'since.is_some_and(|since| since <= BETWEEN_TONES)', 'since.is_some()'),
    ('switch dead', 'markers.sensitivity = at;', 'let _ = at;'),
    ('stations not forgotten', 'receiver.set = NavReceiver::default();', 'let _ = &receiver;'),
    ('markers not forgotten', 'markers.lit = [None; 3];', 'let _ = &markers;'),
    ('frequencies forgotten', 'receiver.set = NavReceiver::default();', '*receiver = Tuned::default();'),
    ('unread is nothing heard', NOTHING + '\n            // Where a way cannot be worked out nobody knows whether a station is heard.\n            Err(_) => on,',
     NOTHING.replace('Ok(None)', 'Ok(None) | Err(_)')),
    ('unread is no distance', SILENT + '\n            Err(_) => on,', SILENT.replace('Ok(None)', 'Ok(None) | Err(_)')),
    ('nothing heard is no data', NOTHING, 'Ok(None) => on,'),
    ('no distance is no data', SILENT, 'Ok(None) => on,'),
    ('closing sign', 'closing_m_s * KNOTS', '-closing_m_s * KNOTS'),
    ('radial the other way', 'within(radial_deg, 0.0, 360.0)', 'within((radial_deg + 180.0) % 360.0, 0.0, 360.0)'),
]


def run():
    r = subprocess.run(['cargo', 'test', '--locked', '-p', 'avionics-simulate', '--lib', 'radios::'], capture_output=True, text=True)
    if r.returncode == 0:
        return 'passes', r
    return ('caught' if 'test result: FAILED' in r.stdout else 'NO BUILD'), r


state, r = run()
print('without an error:', state, flush=True)
if state != 'passes':
    print(r.stdout[-3000:], r.stderr[-3000:])
    sys.exit(1)
bad = 0
try:
    for name, a, b in C:
        n = s.count(a)
        if n != 1:
            bad += 1
            print(name, 'NOT PUT IN', n, flush=True)
            continue
        open(P, 'w', encoding='utf8', newline='\n').write(s.replace(a, b))
        state, r = run()
        bad += state != 'caught'
        print(name, '-', 'NOT CAUGHT' if state == 'passes' else state, flush=True)
        if state == 'NO BUILD':
            print(r.stderr[-1500:], flush=True)
finally:
    open(P, 'w', encoding='utf8', newline='\n').write(s)
print('END', len(C), 'bad', bad)
sys.exit(bad != 0)
