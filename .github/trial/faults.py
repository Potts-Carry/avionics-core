# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
import subprocess,sys
D='adapters/avionics-navpacks/src/airports'; A=D+'.rs'; T=D+'/told.rs'; Y=D+'/dates.rs'
B=[
('a missing one is said to be none',A,'found.ok_or(NavDbError::NotCovered)','found.ok_or(NavDbError::Missing)'),
('a search says it covered all',A,'    count.uncovered();\n',''),
('the farthest first',A,'one.total_cmp(other));','other.total_cmp(one));'),
('a place that is none',A,'!near.is_on_earth()','false'),
('city and name changed over',A,'let named = if city {','let named = if !city {'),
('small and large letters differ',A,'text.to_uppercase().contains(&part.to_uppercase())','text.contains(part)'),
('the date line forgotten',A,'if west <= east {','if true {'),
('any latitude',A,'across && place.lat_deg >= south_west.lat_deg && place','across && place'),
('the least first on a map',A,'(one.tier as u8).cmp(&(other.tier as u8))','(other.tier as u8).cmp(&(one.tier as u8))'),
('navaids are airports',A,'if kind != PointKind::Airport {','if kind == PointKind::User {'),
('an empty pack',A,'if pack.is_empty() {','if false {'),
('an airport that the pack has not',A,'AirportDatabase::decode_pack(pack)','flightbag_airports::decode_pack_with_surveyed(pack)'),
('metres for feet',T,'/ FOOT_M * 10.0','* 10.0'),
('the threshold not moved',T,'f64::from(end.displaced_threshold_m),','0.0,'),
('the threshold moved back',T,'        course_deg.to_radians(),','        -course_deg.to_radians(),'),
('the shortest first',T,'other.length_ft.total_cmp(&one.length_ft)','one.length_ft.total_cmp(&other.length_ft)'),
('a guess for lights',T,'record.authority != AuthoritySource::FaaNasr || ',''),
('no lights from the microphone',T,'pcl_groups.contains(LightGroupMask::EDGE)','false'),
('the common frequency not marked',T,'(stations(listed) && is_common(listed.khz))','false'),
('the common frequency lost',T,'listed.role != FrequencyRole::Ctaf || !has_station(listed.khz)','listed.role != FrequencyRole::Ctaf'),
('talk to the ATIS',T,'("ATIS", FrequencyUse::ReceiveOnly)','("ATIS", FrequencyUse::TalkAndListen)'),
('the newest day counts',Y,'.min()?','.max()?'),
('any day begins an edition',Y,'if span_utc_s.0.div_euclid(DAY_S) != first {','if false {'),
('the cycle one too low',Y,'of_year / 28 + 1','of_year / 28'),
('leap years',Y,'year.div_euclid(4) - year.div_euclid(100)','year.div_euclid(5) - year.div_euclid(100)'),
('never out of date',Y,'expires_utc_s: Some(self.span_utc_s.1)','expires_utc_s: None'),
]
def test(): return subprocess.run(['cargo','test','--locked','-p','avionics-navpacks','--lib','--no-fail-fast'],capture_output=True,text=True,encoding='utf-8')
r=test(); print('without a fault','passes' if r.returncode==0 else 'FAILS '+r.stdout[-3000:]+r.stderr[-3000:],flush=True)
if r.returncode: sys.exit(1)
got=0
for n,p,a,b in B:
    s=open(p,encoding='utf-8',newline='').read()
    if s.count(a)!=1: print('NOT PUT IN',n,s.count(a),flush=True); continue
    try: open(p,'w',encoding='utf-8',newline='').write(s.replace(a,b)); r=test()
    finally: open(p,'w',encoding='utf-8',newline='').write(s)
    f=[l.split()[1].split('::')[-1] for l in r.stdout.splitlines() if l.startswith('test ') and l.endswith('FAILED')]
    ok=bool(f) and 'could not compile' not in r.stderr; got+=ok
    print('caught    ' if ok else 'NOT CAUGHT',n,'|',', '.join(f),'' if ok else r.stderr[-900:],flush=True)
print(got,'of',len(B)); sys.exit(got!=len(B))
