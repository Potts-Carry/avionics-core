# What keeps the hole in the map: the frames' time, or the clock on the wall?
import subprocess,sys
L='adapters/sim-glass-maps/src/tests/late.rs'; M='adapters/sim-glass-maps/src/surface.rs'
NAME='tests::late::a_still_map_fills_a_hole_once_its_tiles_can_be_had'
new=open(L,encoding='utf-8').read(); surface=open(M,encoding='utf-8').read()
old=subprocess.run(['git','show',sys.argv[1]+':'+L],capture_output=True,text=True,encoding='utf-8',check=True).stdout
def put(s,a,b):
    assert s.count(a)==1,(a,s.count(a)); return s.replace(a,b)
def told(s,now):
    s=put(s,'let mut maps = maps(&gpu, SharedLoader::new(busy), world.sources());\n    let projection','let asked = Arc::clone(&busy.asked);\n    let began = std::time::Instant::now();\n    let mut maps = maps(&gpu, SharedLoader::new(busy), world.sources());\n    let projection')
    say='eprintln!("TOLD filled {} wall {:?} frames {:?} asked {:?}", %s, began.elapsed(), '+now+', asked.lock().unwrap().values().collect::<Vec<_>>());\n'
    s=put(s,'                return;\n','                '+say%'true'+'                return;\n')
    return put(s,'    panic!("holed {holed}',say%'false'+'    panic!("holed {holed}')
old=told(old,'now'); new=told(new,'begun.elapsed()')
draw='        maps.draw(now, &frame, 1.0).expect("the map draws");\n'
cases=[
 ('old',old,surface,3,False),
 ('old, refused with 500 and not 503',put(old,'http_response(url, 503','http_response(url, 500'),surface,3,None),
 ('old, 10 ms of rest a frame',put(old,draw,'        std::thread::sleep(Duration::from_millis(10));\n'+draw),surface,3,None),
 ('new',new,surface,8,True),
 ('new, a map that stands is never drawn again',new,put(surface,'STANDS_FOR: Duration = Duration::from_secs(1)','STANDS_FOR: Duration = Duration::from_secs(100_000)'),1,False),
 ('new, the engine is not told to draw',new,put(surface,'if self.engine_drew_at.is_none_or(stood) {','if self.engine_drew_at.is_none_or(stood) && self.engine_drew_at.is_none() {'),1,False),
 ('new, the server never recovers',put(new,'const TIMES: u32 = 3;','const TIMES: u32 = 1_000_000;'),surface,1,False),
]
bad=0
for name,l,m,times,passes in cases:
    open(L,'w',encoding='utf-8').write(l); open(M,'w',encoding='utf-8').write(m)
    for n in range(times):
        r=subprocess.run(['cargo','test','--locked','-p','sim-glass-maps','--lib','--','--nocapture','--exact',NAME],capture_output=True,text=True,encoding='utf-8')
        out=(r.stdout+r.stderr).splitlines()
        says=[x for x in out if x.startswith(('TOLD','holed','test result')) or 'panicked' in x or x.startswith('error')]
        print(name,'|',n+1,'|',' | '.join(says),flush=True)
        if not any('test result' in x for x in out): bad+=1; print('\n'.join(out[-30:]))
        elif passes is not None and passes!=(r.returncode==0): bad+=1; print('NOT AS EXPECTED',name,flush=True)
sys.exit(bad!=0)
