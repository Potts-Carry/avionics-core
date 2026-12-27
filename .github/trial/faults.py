# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
import subprocess,sys
D='adapters/avionics-navpacks/src/airports'; A=D+'.rs'; T=D+'/told.rs'; Y='adapters/avionics-navpacks/src/dates.rs'; H='adapters/avionics-navpacks/src/search.rs'; W='adapters/avionics-navpacks/src/waypoints.rs'; V='adapters/avionics-navpacks/src/waypoints/told.rs'
B=[
('a missing one is said to be none',A,'found.ok_or(NavDbError::NotCovered)','found.ok_or(NavDbError::Missing)'),
('a search says it covered all',H,'    count.uncovered();\n',''),
('the farthest first',H,'one.total_cmp(other));','other.total_cmp(one));'),
('a place that is none',H,'!near.is_on_earth()','false'),
('city and name changed over',A,'let named = if city {','let named = if !city {'),
('small and large letters differ',H,'text.to_uppercase().contains(&part.to_uppercase())','text.contains(part)'),
('the date line forgotten',H,'if west <= east {','if true {'),
('any latitude',H,'across && place.lat_deg >= south_west.lat_deg && place','across && place'),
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
('the newest day counts',A,'record.effective_ymd).min()','record.effective_ymd).max()'),
('any day begins an edition',Y,'if span_utc_s.0.div_euclid(DAY_S) != first {','if false {'),
('the cycle one too low',Y,'of_year / 28 + 1','of_year / 28'),
('leap years',Y,'year.div_euclid(4) - year.div_euclid(100)','year.div_euclid(5) - year.div_euclid(100)'),
('never out of date',Y,'expires_utc_s: Some(self.span_utc_s.1)','expires_utc_s: None'),
('any file is read',W,'if !sum.eq_ignore_ascii_case(listed.sha256_hex) {','if false {'),
('a sum in large letters is refused',W,'!sum.eq_ignore_ascii_case(listed.sha256_hex)','sum != listed.sha256_hex'),
('a pack of nothing readable',W,'if read.record_count() == 0 {','if false {'),
('those passed over are not counted',W,'lost: entries.saturating_sub(good)','lost: 0'),
('those passed over not told on a map of navaids',W,'Ok(self.found(give(found, told::mark, most, each)))','Ok(give(found, told::mark, most, each).found())'),
('the dates of the list lost',W,'listed.effective_ymd.and_then(Dates::beginning)','None'),
('airports among them',W,'told::kind(record.kind).is_some() && wanted(record)','wanted(record)'),
('the least first on a map of navaids',W,'record.kind.prominence_rank()','core::cmp::Reverse(record.kind.prominence_rank())'),
('no corners',W,'wanted(record) && there(record)','wanted(record) && (there(record) || true)'),
('a city is a name',W,'if city {','if false {'),
('asked for airports',W,'if !told::KINDS.contains(&kind) {','if false {'),
('a map of airports',W,'if !kinds.iter().any(|kind| told::KINDS.contains(kind)) {','if false {'),
('a name need not be whole',W,'|record| record.ident == ident','|record| record.ident.starts_with(ident)'),
('a DME among the ranges',V,'&& !matches!(found, NavPointKind::Dme | NavPointKind::Tacan)',''),
('a TACAN marked as a VORTAC',V,'Some(NavaidKind::Tacan)','Some(NavaidKind::Vortac)'),
('a beacon is a range',V,'=> Some(PointKind::Ndb)','=> Some(PointKind::Vor)'),
('the short fraction',V,'{part:0<3}','{part:0>3}'),
('a long fraction',V,'if part.len() > 3 {','if false {'),
('half a kilohertz dropped',V,'(fine % 1_000 == 0).then_some(fine / 1_000)','Some(fine / 1_000)'),
('too large a number',V,'whole.checked_mul(1_000)?','whole.wrapping_mul(1_000)'),
('the centre as a name',V,'navaid(record.kind).is_none() || ',''),
('the identifier as a name',V,' || text == record.ident',''),
('nowhere on earth',V,'if !at.is_on_earth() {','if false {'),
('no state',V,'region: Region::new(&record.state).ok()?,',''),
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
