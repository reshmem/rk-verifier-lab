"""Merge the WHIR supplement. Keep the common harness's repeated controls out."""
import csv
from pathlib import Path
from statistics import median
r=Path('whir/results')
def read(p):
 with p.open() as fp:return list(csv.DictReader(fp))
def write(p,rows):
 with p.open('w',newline='') as fp:
  w=csv.DictWriter(fp,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
out=Path('lab/results')
base=[x for x in read(out/'summary.csv') if not x['fixture'].startswith('whir')]
time=read(r/'times.csv');mem=read(r/'alloc.csv')
records=[];clocks={};meters=[]
for f,v in sorted({(x['fixture'],x['variant']) for x in time if x['fixture'].startswith('whir')}|{('whir','native')}):
 native=f=='whir'
 def filt(xs):return [x for x in xs if (x['fixture'],x['variant'])==(f,v)]
 ts=read(r/'native.csv') if native else filt(time)
 ms=read(r/'native-mem.csv') if native else filt(mem)
 assert len(ms)==3 and len(ts)==int(base[0]['reps'])
 assert list(range(len(ts)))==[int(x['rep']) for x in ts]
 ns=[int(x['ns']) for x in ts];clocks[f,v]=ns
 peaks=[int(x['peak_heap_bytes']) for x in ms]
 row=dict.fromkeys(base[0],'')
 row.update(fixture=f,variant=v,scope='WHIR full native' if native else 'WHIR fold replay',reps=len(ns),
    p10_us=sorted(ns)[round(.1*(len(ns)-1))]/1000,p50_us=median(ns)/1000,p90_us=sorted(ns)[round(.9*(len(ns)-1))]/1000,
    peak_heap_B=max(peaks),min_peak_B=min(peaks),allocation_volume_B=median(int(x['allocation_bytes']) for x in ms))
 if native:
  assert int(ts[0]['proof_B'])==Path('whir/proof.postcard').stat().st_size
  row.update(proof_B=ts[0]['proof_B'],rejects=1)
 else:
  keys='fixture variant upstream_units vector_ticks calls recognized fused_groups indexed_reads plan_guard'.split()
  meter=dict(zip(keys,(r/f'{f}-{v}.meter').read_text().strip().split(','),strict=True));meters.append(meter);row.update(meter)
  assert int(meter['calls'])==3
  if v in ('auto','v3'):assert int(meter['recognized'])==3
  row.update(script_B=ts[0]['script_bytes'],payload_B=ts[0]['payload_bytes'],rejects=ts[0]['invalid_rejected'])
 records.append(row)
assert len(records)==15
for f in ['whir-Deg4','whir-Tower']:
 sub={x['variant']:x for x in meters if x['fixture']==f}
 assert len({m['vector_ticks'] for m in sub.values()})==1
 assert sub['ross']['upstream_units']==sub['transparent']['upstream_units']
def keep(name):return [x for x in read(out/name) if not x['fixture'].startswith('whir')]
pairs=keep('paired.csv')
for (f,v),ns in clocks.items():
 for b in ['ross','transparent','v2','v2_fused','auto','ross_region']:
  if b==v or (f,b) not in clocks:continue
  bs=clocks[f,b];xs=sorted(x/y for x,y in zip(ns,bs,strict=True))
  pairs.append(dict(fixture=f,variant=v,baseline=b,rounds=len(ns),
    ratio_of_medians=round(median(ns)/median(bs),6),paired_p10=round(xs[round((len(ns)-1)*.1)],6),
    paired_median=round(median(xs),6),paired_p90=round(xs[round((len(ns)-1)*.9)],6),wins=sum(x<1 for x in xs)))
write(out/'summary.csv',base+records);write(out/'meters.csv',keep('meters.csv')+meters);write(out/'paired.csv',pairs)
print('WHIR supplement checked and merged.')
