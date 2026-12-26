# Puts one fault after another into the crate and tells whether a test sees it.
D=adapters/avionics-xplane/src; seen=0; all=0
t() { f=$D/$1; cp $f /tmp/keep.rs; python3 - "$f" "$2" "$3" <<'P' || { echo "NO CHANGE: $2"; return; }
import sys
p,a,b=sys.argv[1:]; s=open(p,encoding='utf8').read()
if a not in s or a==b: sys.exit(1)
open(p,'w',encoding='utf8',newline='\n').write(s.replace(a,b,1))
P
 all=$((all+1)); if timeout 300 cargo test --locked -p avionics-xplane --lib >/tmp/out 2>&1; then echo "NOT SEEN: $2 -> $3"; elif grep -q '^test result: FAILED' /tmp/out; then seen=$((seen+1)); echo "seen: $2 -> $3 | $(grep -E '^test .*FAILED' /tmp/out | head -2 | cut -d' ' -f2 | tr '\n' ' ')"; else echo "DOES NOT BUILD: $2"; grep -m2 ^error /tmp/out; fi; cp /tmp/keep.rs $f; }
A=sensing/attitude.rs; S=sensing.rs; P=sensing/powerplant.rs
t $S 'attitude::upward_m_s2(record).filter(|_| lies)' 'attitude::upward_m_s2(record)'
t $S '            self.climb = Climb::default();
            None' '            None'
t $S 'has_power(record, supplies.attitude)' 'has_power(record, supplies.air_data)'
t $S 'has_power(record, supplies.air_data)' 'has_power(record, supplies.receiver)'
t $S 'has_power(record, supplies.receiver)' 'true'
t $S 'has_power(record, supplies.engine_interface)' 'true'
t $S 'supplies.coms, ranges.com' 'supplies.navs, ranges.com'
t $S 'supplies.navs, ranges.nav' 'supplies.coms, ranges.nav'
t $S 'heading: lies.then' 'heading: true.then'
t $S 'track: receives.then' 'track: true.then'
t $S 'position: receives.then' 'position: true.then'
t $S 'variation: receives.then' 'variation: true.then'
t $S 'let failed = failed && is_fed;' 'let failed = failed;'
t $S 'let is_off = !is_fed || ' 'let is_off = '
t $S 'usize::from(*bus).checked_sub(1)' 'usize::from(*bus).checked_sub(0)'
t $S 'usize::from(*bus).checked_sub(1)?' 'usize::from(*bus).saturating_sub(1)'
t $S 'volts >= least.0' 'volts > least.0'
t $S 'supply.is_none_or' 'supply.is_some_and'
t $S 'volts.any(|volts| volts >= least.0)' 'volts.all(|volts| volts >= least.0)'
echo "$seen of $all seen"
