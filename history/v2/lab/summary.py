"""Combine measured hot wall-clock times with the separate heap runs."""
from collections import defaultdict
from pathlib import Path
from statistics import median
import csv
root=Path(__file__).parent/'results'
rows=[]
for profile,d in [('default',root),('no_word',root/'generic')]:
 def read(file):
  with open(d/file) as f:
   data=defaultdict(list)
   for row in csv.DictReader(f):
    data[(row['fixture'],row['variant'])].append(row)
  assert len(data)==109
  return data
 timings,mem=read('times.csv'),read('alloc.csv')
 assert set(timings)==set(mem)
 for key,vals in timings.items():
  name,variant=key
  def field(key):return [int(x[key]) for x in mem[(name,variant)]]
  assert len(field('ns'))==3
  assert len(set(field('peak_heap_bytes')))==1, (key,field('peak_heap_bytes'))
  times=[int(x['ns']) for x in vals]
  baseline=[int(x['ns']) for x in timings[(name,'ross')]]
  assert len(times)==len(baseline)
  assert all(x>0 for x in times)
  assert all(int(x['peak_heap_bytes'])==0 for x in vals)
  def q(v,f):return sorted(v)[round(f*(len(v)-1))]
  paired=[t/b for t,b in zip(times,baseline)]
  rows.append(dict(profile=profile,fixture=name,variant=variant,reps=len(times),
    p10_us=q(times,.1)/1000,p50_us=median(times)/1000,p90_us=q(times,.9)/1000,
    ratio_of_medians=round(median(times)/median(baseline),4),
    paired_p50_ratio=round(median(paired),4),peak_heap_B=max(field('peak_heap_bytes')),
    allocation_volume_B=int(median(field('allocation_bytes'))),
    script_B=field('script_bytes')[0],payload_B=field('payload_bytes')[0],
    dot_sites=field('dots')[0],masked_sites=field('masked')[0],rejects=field('invalid_rejected')[0]))
with open(root/'summary.csv','w') as f:
 w=csv.DictWriter(f,fieldnames=list(rows[0]));w.writeheader();w.writerows(rows)
for x in rows:
 if x['fixture'].startswith(('stwo','r0-live','r0-Tower-poly','r0-Deg4-poly')):
  print(x['profile'],x['fixture'],x['variant'],x['p50_us'],x['ratio_of_medians'],x['peak_heap_B'],x['script_B'])
with open(root/'regions.csv','w') as f:
 f.write('fixture,regions,multi_call_regions,calls,indexed_reads,dependent_calls,direct_calls,max_calls_per_region,max_buffer_ids,max_virtual_words,max_physical_words,fused_products_in_dictionary\n')
 for p in sorted(root.glob('*.stats')):
  assert p.read_bytes()==(root/'generic'/p.name).read_bytes()
  f.write(p.read_text())
