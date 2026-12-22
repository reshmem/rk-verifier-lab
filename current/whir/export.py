"""Replay the linear evaluation of every authenticated STIR answer.
The query weights are captured outside the measured script by evaluating
the multilinear extension of each basis vector at the live query point.
"""
import json,struct
from pathlib import Path
from collections import defaultdict
d=Path(__file__).parent
rows=defaultdict(list)
for line in (d/'folds.txt').read_text().splitlines():
 r,n,x=line.split(' ',2)
 n=int(n)
 assert n==16
 row=json.loads(x)
 assert len(row)==4*(2*n+1)
 rows[int(r)].append((row[:4*n],row[4*n:-4],row[-4:]))
def enc(v):return b''.join(struct.pack('<I',x) for x in v)
def push(x):assert len(x)<=75;return bytes([len(x)])+x
def num(k):return bytes([k+80 if k else 0]) if k<=16 else push(k.to_bytes((k.bit_length()+8)//8,'little'))
for tower in (True,False):
 def encode(v):
  if not tower:return enc(v)
  return enc([v[i+j] for i in range(0,len(v),4) for j in (0,2,1,3)])
 s=bytearray(push(enc([2130706433]))+push(bytes([2])+enc([3,0])+bytes([2])+enc([0,1,0,0]) if tower else bytes([4])+enc([3,0,0,0]))+bytes([224]))
 p=bytearray()
 def read(x):
  start=len(p);p.extend(x);s.extend(num(start)+num(len(p))+bytes([184]))
 for i,rs in rows.items():
  assert all(row[0]==rs[0][0] for row in rs)
  flat=sum([row[1] for row in rs],[])
  if i==0:
   assert all(val==0 for j,val in enumerate(flat) if j%4)
   read(enc(flat[::4]))
  else: read(encode(flat))
  read(encode(rs[0][0]))
  s.extend(num(n)+num(len(rs))+bytes([225]))
  read(encode(sum([row[2] for row in rs],[])))
  s.append(136)
 s.append(81)
 path=d/'fixtures'
 path.mkdir(exist_ok=True)
 stem=path/('whir-'+('Tower' if tower else 'Deg4')+'-0')
 stem.with_suffix('.dat').write_bytes(p);stem.with_suffix('.bin').write_bytes(s)
 stem.with_suffix('.tamper').write_text('0,'+str(len(p)//2)+','+str(len(p)-1))
