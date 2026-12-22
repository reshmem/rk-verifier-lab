"""Cross-check the reruns, alignment of paired measurements and abstract meters."""
from pathlib import Path
from collections import defaultdict
from statistics import median
import csv,hashlib
root=Path(__file__).resolve().parent.parent
d=root/'lab'/'results'
def read(p):
 with p.open() as fp:return list(csv.DictReader(fp))
def write(name,rows):
 with (d/name).open('w',newline='') as fp:
  w=csv.DictWriter(fp,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
def group(p):
 groups=defaultdict(list)
 for r in read(p):
  vs=groups[r['fixture'],r['variant']]
  assert len(vs)==int(r['rep']),(p,r)
  vs.append(r)
 return groups
def pct(v,p):
 return sorted(v)[round((len(v)-1)*p)]
def role(f):
 if f.startswith('om-'):return 'binary replay'
 if f.startswith('lean-'):return 'leanVM section'
 if f.startswith('sp1-'):return 'SP1 section'
 if f.startswith('stwo'):return 'full Stwo script'
 if f=='r0-live':return 'full receipt with native host'
 if f.startswith('r0-'):return 'RISC Zero section'
 return 'full Open Magnetar verifier'
def digest(path):
 return hashlib.sha256(path.read_bytes()).hexdigest()
def key(f,v):return (f,v)
old={(r['fixture'],r['variant']):r for r in read(root/'iteration-two.csv') if r['profile']=='default'}
clock=group(d/'times.csv');heap=group(d/'alloc.csv')
assert len(clock)==194 and set(clock)==set(heap)
om=group(d/'om-time.csv');oh=group(d/'om-mem.csv')
assert len(om)==6 and set(om)==set(oh)
clock.update(om);heap.update(oh)
names=sorted(set(k[0] for k in clock))
assert len(names)==32
fields='fixture variant upstream_units vector_ticks calls recognized fused_groups indexed_reads plan_guard'.split()
meters={}
for p in sorted(d.glob('*.meter')):
 r=dict(zip(fields,p.read_text().strip().split(','),strict=True))
 meters[r['fixture'],r['variant']]=r
assert len(meters)==186
write('meters.csv',list(meters.values()))
for (f,v),m in meters.items():
 base=meters[f,'ross']
 for k in ['vector_ticks','calls','indexed_reads']:assert m[k]==base[k],(f,v,k)
 if v in ['transparent','binary_native']:assert m['upstream_units']==base['upstream_units']
 if v in ['v2_fused','auto','v3']:
  for k in ['plan_guard','upstream_units']:assert m[k]==meters[f,'v2'][k],(f,v,k)
 if v in ['auto','v3','direct','binary_native']:assert m['recognized']==m['calls'],(f,v,m)
 if v=='v3':assert m['fused_groups']==meters[f,'v2_fused']['fused_groups']
for f in ('fib','keccak-f1600'):
 assert (d/(f+'.dag')).read_bytes()==(root/'om/bench'/(f+'.dag')).read_bytes()
 b=(d/(f+'.trace')).read_bytes();n=0;payload=bytearray()
 while b:
  length=(b[0]+2)*16
  payload.extend(b[1:1+length]);b=b[1+length:];n+=1
 assert payload==(root/f'lab/fixtures/om-{f}-0.dat').read_bytes()
 assert n==int(clock[f,'gf_auto'][0]['calls'])
 assert int(meters['om-'+f,'ross']['calls'])==n*2
 assert clock[f,'gf_auto'][0]['logical_gates']==clock[f,'gf_dag'][0]['logical_gates']
rows=[];paired=[];identity=[]
for f,v in sorted(clock):
 ok=(f,v) in om
 ts=clock[f,v];ms=heap[f,v]
 assert len(ms)==3 and len(ts)==len(clock['fib','native'])
 assert all(int(x['peak_heap_bytes'])==0 for x in ts)
 times=[int(x['ns']) for x in ts]
 assert min(times)>0
 peaks=[int(x['peak_heap_bytes']) for x in ms]
 total=[int(x['allocation_bytes']) for x in ms]
 values=ts+ms
 def one(col):
  x={int(r[col]) for r in values};assert len(x)==1,(f,v,col,x)
  return x.pop()
 size=one('callback_B' if ok else 'script_bytes')
 payload=one('proof_B' if ok else 'payload_bytes')
 rejects=one('invalid_rejected')
 if (f,v) in old:
  prev=old[f,v]
  assert (size,payload,rejects)==tuple(int(prev[z]) for z in ('script_B','payload_B','rejects'))
  identity.append((f,v))
 if not ok and v!='native':
  origin='r0-Tower-poly' if f=='r0-live' else f
  path=(root/'lab/fixtures'/f'{origin}-0.bin') if v in ('ross','transparent','binary_native') else d/f'{origin}-{"direct" if v=="direct" else "v2"}.bin'
  assert path.stat().st_size==size,(path,size)
  assert (root/'lab/fixtures'/f'{origin}-0.dat').stat().st_size==payload
  if v=='direct':
   print(f,'same wire as V2?',digest(path)==digest(d/f'{f}-v2.bin'))
  if f!='r0-live':assert one('dots')+one('masked')==int(meters[f,v]['calls'])
 for base in (['native','gf_dag'] if ok else ['ross','transparent','v2','v2_fused','auto','ross_region']):
  if base==v or (f,base) not in clock:continue
  b=[int(x['ns']) for x in clock[f,base]]
  ratios=[x/y for x,y in zip(times,b,strict=True)]
  paired.append(dict(fixture=f,variant=v,baseline=base,rounds=len(times),
   ratio_of_medians=round(median(times)/median(b),6),paired_p10=round(pct(ratios,.10),6),paired_median=round(median(ratios),6),paired_p90=round(pct(ratios,.90),6),wins=sum(r<1 for r in ratios)))
 rows.append(dict(fixture=f,scope=role(f),variant=v,reps=len(times),p10_us=pct(times,.1)/1000,p50_us=median(times)/1000,p90_us=pct(times,.9)/1000,
  peak_heap_B=max(peaks),min_peak_B=min(peaks),allocation_volume_B=int(median(total)),script_B=size if not ok else '',payload_B=payload if not ok else '',
  callback_B=size if ok else '',proof_B=payload if ok else '',rejects=rejects,
  **{k:meters.get((f,v),{}).get(k,'') for k in fields[2:]},gf_calls=one('calls') if ok else '',gf_gates=one('logical_gates') if ok else ''))
assert len(identity)==55
write('summary.csv',rows);write('paired.csv',paired)
print('Checked',len(rows),'cases,',len(identity),'archived baselines,',len(meters),'meter pairs')
print('Negative checks per pass',sum(r['rejects'] for r in rows))
print('Heap ranges',[(r['fixture'],r['variant'],r['min_peak_B'],r['peak_heap_B']) for r in rows if r['min_peak_B']!=r['peak_heap_B']])
