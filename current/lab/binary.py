"""Generate a Ross script for every interpolation in the captured verifier trace."""
from pathlib import Path
from struct import pack
out=Path('lab/fixtures')
def push(x):
 n=len(x)
 return (bytes([n]) if n<=75 else bytes([76,n]))+x
def num(x):
 if x<=16:return bytes([80+x if x else 0])
 return push(x.to_bytes((x.bit_length()+8)//8,'little'))
def at(start,n):return num(start)+num(start+n)+bytes([0xb8])
def gather(ids):return push(b''.join(pack('<H',i) for i in ids))+num(16)+bytes([0xe8])
def elem(v):return v.to_bytes(16,'little')
for name in ['fib','keccak-f1600']:
 d=Path('lab/results')
 code=(d/(name+'.dag')).read_bytes()
 weights={}
 while code:
  n=code[0];weights[n]=code[1:1+16*n]
  k=int.from_bytes(code[1+16*n:3+16*n],'little')
  code=code[3+16*n+5*k:]
 trace=(d/(name+'.trace')).read_bytes()
 s=bytearray(push(bytes([2]))+push(bytes([128])+elem(135))+bytes([0xe0]))
 data=bytearray()
 calls=0
 while trace:
  n=trace[0];trace=trace[1:]
  length=16*(n+2)
  offset=len(data);data.extend(trace[:length]);trace=trace[length:]
  # term_i = y_i * weight_i * product_{j!=i}(r + j)
  s+=at(offset+16,16*n)+at(offset,16)+gather([0]*n)
  s+=push(b''.join(elem(i) for i in range(n)))+bytes([0x86])
  s+=push(weights[n])+bytes([0x7e])
  ids=[]
  for i in range(n):ids+=[n+i]+[j for j in range(n) if j!=i]
  s+=gather(ids)+num((1<<n)-1)+num(0)+num(n)+num(n)+bytes([0xea])
  s+=push(elem(1)*n)+num(n)+num(1)+bytes([0xe1])+at(offset+16*(n+1),16)+bytes([0x88])
  calls+=1
 s+=bytes([81])
 assert calls=={'fib':255,'keccak-f1600':389}[name]
 f=out/('om-'+name+'-0')
 f.with_suffix('.bin').write_bytes(s);f.with_suffix('.dat').write_bytes(data)
 f.with_suffix('.tamper').write_text('0,16,'+str(len(data)-1))
 print(f,calls,len(s),len(data))
