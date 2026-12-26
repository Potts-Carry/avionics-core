set -u; bad=0; git config core.autocrlf false; git rm -rq --cached . && git reset -q --hard
b() { C=$1; F=adapters/$C/src/$2; perl -0pi -e "$3" "$F"; if git diff --quiet -- "$F"; then echo "NO CHANGE $*"; bad=$((bad+1)); return; fi
 if [ "$C" = cockpit-xplane ]; then set -- "$@" --; out=$(timeout 300 cargo test --locked -p cockpit-xplane --lib 2>&1); else out=$(timeout 400 cargo test --locked -p cockpit-xplane-plugin --features plugin --test loads 2>&1); fi; s=$?
 r=$(grep -E "^test .*FAILED|panicked at" <<< "$out" | tr '\n' ';'); [ -z "$r" ] || r="$r $(grep -A2 'panicked at' <<< "$out" | sed -n 2,3p | tr '\n' ' ')"
 [ $s = 124 ] && r="HANGS; $r"; [ $s != 0 ] && [ -z "$r" ] && r="ENDS WITH $s"
 if grep -q "is not built" <<< "$out"; then echo "THE TEST CANNOT RUN"; exit 1; fi
 if grep -q "could not compile" <<< "$out"; then r=; echo "DOES NOT COMPILE"; grep -m3 '^error' <<< "$out"; fi
 [ -n "$r" ] || bad=$((bad+1)); echo "$1 $2 $3 => ${r:-NOT SEEN}"; git checkout -q -- "$F"; }
x() { b cockpit-xplane "$@"; }
p() { b cockpit-xplane-plugin "$@"; }
if [ "$RUNNER_OS" != Windows ]; then
x run.rs 's/ \^ \(seed >> 24\)//'
x run.rs 's/ \^ \(seed >> 48\)//'
x run.rs 's/folded & LARGEST_RUN/folded/'
x commands.rs 's/\("hdg", large/("hdg", large/; s/\("baro", large\(TwoRings::SettingAndCourse\)\)/("baro", small(TwoRings::SettingAndCourse))/'
x commands.rs 's/Does::Turn\(-1\), false/Does::Turn(1), false/'
x commands.rs 's/const SOFTKEYS: u8 = 12/const SOFTKEYS: u8 = 11/'
x commands.rs 's/\("pan_left", Direction::Left\)/("pan_left", Direction::Right)/'
x commands.rs 's/Some\(begins\) => name\.starts_with\(begins\)/Some(begins) => name == begins/'
x commands.rs 's/takes\.is_some_and\(\|takes\| !is_named\(takes, name\)\)/takes.is_some_and(|_| false)/'
x commands.rs 's/is_named\(leaves, name\) \|\| /is_named(\&[], name) || /'
x commands.rs 's/words\.find\(\|word\| !is_known\(word\)\)/words.find(|word| !is_known(word) \&\& false)/'
x commands.rs 's/if !is_left\(BACKUP\)/if true/'
x held.rs 's/if command\.anywhere/if false/'
x held.rs 's/is_first\.then_some\(Movement::Press\)/Some(Movement::Press)/'
x held.rs 's/\*begun > 1/*begun > 9/'
x held.rs 's/!matches!\(command\.does, Does::Turn\(_\)\)/true/'
x held.rs 's/self\.0\.remove\(place\);//'
x settings.rs 's/\(1\.\.=LONGEST_NAME\)/(0..=LONGEST_NAME)/'
x settings.rs 's/ \|\| value\.chars\(\)\.any\(char::is_control\)//'
x settings.rs 's/\*port > 0/*port < 65535/'
x settings.rs 's/other\.bezel == shown\.bezel/false/'
x settings.rs 's/\(1\.\.=LARGEST\)\.contains\(&side\)/(LARGEST > 0)/'
x settings.rs 's/words\.next\(\)\.is_none\(\)/true/'
x settings.rs 's/index\.saturating_add\(1\)/index/'
x settings.rs 's/lines\.flies\.unwrap_or_default\(\)/lines.flies.unwrap_or(true)/'
x settings.rs "s/text\.split\('#'\)\.next\(\)\.unwrap_or_default\(\)/text/"
x touch.rs 's/y \* height \/ down/y/'
x screen.rs 's/screen_of\(&text, bezel\.screen\(\)\)/screen_of(\&text, Bezel::Left.screen())/'
x screen.rs 's/object\.moved && !found\.is_empty\(\)/false/'
x screen/view.rs 's/inside && depth > 0\.0/inside/'
x servos.rs 's/self\.ours && !live/!live/'
x servos.rs 's/ && stood\.frames >= FRAMES//'
else
cargo test --locked -p cockpit-xplane-plugin --features plugin || { echo "FAILS WITHOUT A FAULT"; exit 1; }
p display.rs 's/Glass::Same => self\.is_filled/Glass::Same => true/'
p display.rs 's/self\.is_filled = texture\.fill\(&picture\);/texture.fill(\&picture); self.is_filled = true;/'
p display.rs 's/true if self\.is_powered\(\) => Shows::Deck/true if self.device.volts_ratio() < 9.0 => Shows::Deck/'
p display.rs 's/self\.is_live\(\) && self\.device\.is_fitted\(\)/self.is_live()/'
p display.rs 's/        self\.tell_power\(\);//'
p display.rs 's/ && \(told > 0\.0\) == \(volts > 0\.0\)//'
p display.rs 's/if volts >= 0\.0/if volts >= -2.0/'
p display.rs 's/on_picture\(said, self\.bezel\(\)\.texels\(\), self\.shown\.size\)/said/'
p display.rs 's/let lit = is_shown && self\.is_powered\(\)/let lit = is_shown/'
p display.rs 's/            self\.lift\(Phase::Cancelled\);\n        \}\n        self\.log_link/        }\n        self.log_link/'
p display.rs 's/place: bezel\.place\(\)/place: Place::LEFT/'
p display.rs 's/            aim\.forget\(\);/            let _ = aim;/'
p display.rs 's/told\.or\(aimed\)/told/'
p plugin.rs 's/display\.place\(\) == place && display\.is_shown\(\)/display.place() == place/'
p plugin.rs 's/display\.place\(\) == place && display\.is_shown\(\)/display.is_shown()/'
p plugin.rs 's/own\.or_else\(\|\| linked\.next\(\)\)/own/'
p plugin.rs 's/        taken == Taken::No/        false/'
p plugin.rs 's/        self\.tell_pause\(\);//'
p plugin.rs 's/        self\.watch_servos\(\);//'
p plugin.rs 's/        return \(theirs, None\);/        let _ = theirs;/'
p plugin.rs 's/settings\.flies\.then\(\|\| Servos::of\(sim\)\)\.flatten\(\)/None/'
p plugin.rs 's/self\.window\.hide\(\)/self.window.show()/'
p entry.rs 's/avionics\.cockpit\.\{deck\}/avionics.cockpit/'
p entry.rs 's/refcon: reference\(index\.unwrap_or\(usize::MAX\)\)/refcon: reference(index.map_or(0, |_| 0))/'
p entry.rs 's/RUN\.with\(\|run\| \*run\.get_or_init\(\|\| (run_of\(nanos \^ u64::from\(std::process::id\(\)\)\))\)\)/$1/'
p gl.rs 's/if integer::<1>\(UNPACK_BUFFER_BINDING\) != \[0\]/if false/'
p gl.rs 's/        unsafe \{ bind\(0, 0\) \}/        unsafe { bind(0, 1) }/'
p gl.rs 's/bind\(0, theirs\.cast_unsigned\(\)\)/bind(0, 0)/'
p gl.rs 's/\(0\.0, 0\.0, 0\.0, top\),\n        \(1\.0, 0\.0, right, top\),\n        \(1\.0, 1\.0, right, 0\.0\)/(1.0, 1.0, right, 0.0),\n        (1.0, 0.0, right, top),\n        (0.0, 0.0, 0.0, top)/'
p sim.rs 's/        unsafe \{ XPLMUnregisterDataAccessor\(self\.handle\.as_ptr\(\)\) \}//'
p sim.rs 's/        unsafe \{ XPLMUnregisterAvionicsCallbacks\(self\.handle\.as_ptr\(\)\) \}//'
fi
echo "survivors: $bad"; [ "$bad" = 0 ]
