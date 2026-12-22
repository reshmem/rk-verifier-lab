"""Check workload identity against iteration one and summarize paired runs."""
from pathlib import Path
import csv, statistics
root=Path(__file__).resolve().parent.parent
def load(p):
 with p.open() as f: return list(csv.DictReader(f))
def key(x):return x['profile'],x['fixture'],x['variant']
d=root/'lab/results'
old={key(x):x for x in load(root/'iteration-one.csv')}
new={key(x):x for x in load(d/'summary.csv')}
assert len(new)==218 and len(old)==146
for k,row in old.items():
 for col in ('script_B','payload_B','dot_sites','masked_sites','rejects','peak_heap_B'):
  assert row[col]==new[k][col],(k,col,row[col],new[k][col])
stats={x['fixture']:x for x in load(d/'regions.csv')}
assert len(stats)==18
for (profile,fixture,variant),row in new.items():
 if variant not in ('v2','ross_region'):continue
 assert int(stats[fixture]['calls'])==int(row['dot_sites'])+int(row['masked_sites'])
 assert row['script_B']==new[profile,fixture,'v2']['script_B']
 for col in ('payload_B','dot_sites','masked_sites','rejects'):
  assert row[col]==new[profile,fixture,'ross'][col]
pairs=[]
for profile,directory in [('default',d),('no_word',d/'generic')]:
 samples={}
 for x in load(directory/'times.csv'):
  v=samples.setdefault((x['fixture'],x['variant']),[])
  assert len(v)==int(x['rep'])
  v.append(int(x['ns']))
 for f in sorted(stats):
  v=samples[f,'v2']
  for base in ('ross','hybrid_gather','hybrid','ross_region'):
   b=samples[f,base]
   assert len(v)==len(b)
   ratios=sorted(x/y for x,y in zip(v,b))
   pairs.append(dict(profile=profile,fixture=f,denominator=base,n=len(v),
    median_time_ratio=round(statistics.median(v)/statistics.median(b),5),
    paired_p10=round(ratios[round((len(v)-1)*.10)],5),
    paired_median=round(statistics.median(ratios),5),
    paired_p90=round(ratios[round((len(v)-1)*.90)],5),
    faster_rounds=sum(x<1 for x in ratios)))
with open(d/'paired.csv','w') as fp:
 w=csv.DictWriter(fp,fieldnames=list(pairs[0]));w.writeheader();w.writerows(pairs)
print('Verified 146 prior cases and 72 new cases across both profiles.')
