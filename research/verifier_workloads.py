#!/usr/bin/env python3
"""Reproduce static verifier workload measurements. Python 3.10+, stdlib.
Run python3 verifier_workloads.py [path/to/poly_ext.rs]. If omitted, fetch the
pinned RISC Zero source once over HTTPS. No proof checking or cost estimates.
See the accompanying report for the definitions of each count.
"""
import collections as co
import hashlib, pathlib, random, re, sys, urllib.request
REV = '31f6d18c3aac6032f2d1730f9886af3c2724ad6d'
URL = f'https://raw.githubusercontent.com/risc0/risc0/{REV}/risc0/circuit/recursion/src/poly_ext.rs'
SHA256 = '297599982ed571f94936060a81525ababe37f45b6cf90c61a97ddb419296918f'

def source():
    data = pathlib.Path(sys.argv[1]).read_bytes() if len(sys.argv)>1 else urllib.request.urlopen(URL,timeout=30).read()
    if hashlib.sha256(data).hexdigest()!=SHA256:
        raise ValueError("Unexpected source revision")
    return data.decode()

class Graph:
    def __init__(self):
        self.ops=[]
    def op(self,kind,*args):
        i=len(self.ops)
        assert all(0<=x<i for x in args)
        self.ops.append((kind,args))
        return i
    def inp(self): return self.op('input')
    def add(self,a,b): return self.op('+',a,b)
    def sub(self,a,b): return self.op('-',a,b)
    def mul(self,a,b): return self.op('*',a,b)

def risc(src):
    g=Graph()
    fp=[]; mix=[]
    rho=g.inp()
    steps=co.Counter()
    for tag,raw in re.findall(r'PolyExtStep::(\w+)(?:\(([\d, ]*)\))?',src):
        steps[tag]+=1
        a=list(map(int,raw.split(','))) if raw else []
        if tag in ('Const','Get','GetGlobal'): fp.append(g.inp())
        elif tag in ('Mul','Add','Sub'): fp.append(g.op({'Mul':'*','Add':'+','Sub':'-'}[tag],*(fp[j] for j in a)))
        elif tag=='True': mix.append((g.inp(),g.inp())) # constant 0,1 loads
        elif tag=='AndEqz':
            t,w=mix[a[0]]
            mix.append((g.add(t,g.mul(w,fp[a[1]])),g.mul(w,rho)))
        elif tag=='AndCond':
            t,w=mix[a[0]]; v,u=mix[a[2]]
            mix.append((g.add(t,g.mul(g.mul(fp[a[1]],v),w)),g.mul(w,u)))
        else: raise ValueError(tag)
    assert sum(steps.values())==src.count('PolyExtStep::')
    print('Source instructions:',sum(steps.values()),dict(steps))
    return g,mix[int(re.search(r'ret: (\d+)',src)[1])]

def synthetic(which):
    g=Graph()
    if which=='matrix':
        b=[g.inp() for _ in range(16)]
        outs=[]
        for _ in range(64):
            acc=g.mul(g.inp(),b[0])
            for x in b[1:]: acc=g.add(acc,g.mul(g.inp(),x))
            outs.append(acc)
    elif which=='horner':
        x=g.inp()
        outs=[]
        for _ in range(64):
            acc=g.inp()
            for _ in range(15): acc=g.add(g.inp(),g.mul(x,acc))
            outs.append(acc)
    elif which=='fold':
        a=[g.inp() for _ in range(1024)]
        while len(a)>1:
            x=g.inp()
            a=[g.add(l,g.mul(x,g.sub(r,l))) for l,r in zip(a[::2],a[1::2])]
        outs=a
    elif which=='independent':
        outs=[g.mul(g.inp(),g.inp()) for _ in range(1024)]
    return g,outs

def inspect(name,graph,outputs):
    ops=graph.ops
    uses=co.Counter(x for _,args in ops for x in args)
    uses.update(outputs)
    arithmetic=[i for i,(op,args) in enumerate(ops) if args]
    # Original streaming order, loads just in time. Free inputs after the last
    # read and before writing the result. No register reserved for scratch.
    left=uses.copy()
    live=peak=0
    for i,(_,args) in enumerate(ops):
        for a in args:
            left[a]-=1
            if left[a]==0: live-=1
        live+=int(uses[i]>0)
        peak=max(peak,live)
    assert live==len(set(outputs))
    # Collapse a single-use product into acc +/- a*b. No reassociation.
    fused={}; consumed=set()
    for i in arithmetic:
        op,(a,b)=ops[i]
        choices=[(b,a),(a,b)] if op=='+' else [(b,a)] if op=='-' else []
        for product,acc in choices:
            if ops[product][0]=='*' and uses[product]==1:
                fused[i]=(op,acc,*ops[product][1]); consumed.add(product)
                break
    # Fully matched add trees only, without shared internal nodes. A shared
    # result can serve as root. This tests syntax, not optimal compilation.
    trees={}; hidden=set()
    for i in arithmetic:
        op,(a,b)=ops[i]
        if op=='*' and uses[i]==1: trees[i]=[i]
        if op=='+' and a in trees and b in trees and uses[a]==uses[b]==1:
            trees[i]=trees[a]+trees[b]; hidden.update([a,b])
    sizes=[len(leaves) for i,leaves in trees.items() if i not in hidden and len(leaves)>=2]
    # Structural rewrite sanity check. Random inputs include independent
    # stand-ins for constants. This is not evaluation of a RISC Zero proof.
    for seed in range(3):
        rng=random.Random(seed); p=2013265921
        orig=[]; new=[]
        for i,(op,args) in enumerate(ops):
            if not args:
                x=rng.randrange(p); orig.append(x); new.append(x); continue
            a,b=args
            def calc(x,y): return (x*y if op=='*' else x+y if op=='+' else x-y)%p
            orig.append(calc(orig[a],orig[b]))
            if i in consumed: new.append(None)
            elif i in fused:
                _,acc,x,y=fused[i]; new.append(calc(new[acc],new[x]*new[y]))
            else: new.append(calc(new[a],new[b]))
            if i not in consumed: assert orig[i]==new[i]
        assert [orig[i] for i in outputs]==[new[i] for i in outputs]
    n=len(arithmetic); mul=sum(ops[i][0]=='*' for i in arithmetic)
    print(name,dict(arithmetic=n,mul=mul,add_sub=n-mul,after_mac=n-len(consumed),
          merged=len(consumed),peak_live=peak,dot_lengths=dict(sorted(co.Counter(sizes).items())),
          dot_muls=sum(sizes),dot_muls_ge8=sum(s for s in sizes if s>=8)))

    # More permissive compiler. Follow single-use +/- nodes through a
    # linear region. Collect single-use products (both signs) and leave
    # every other term as a residual. Test equality on the final sample.
    extended=[]
    parent_add=set(a for i in arithmetic if ops[i][0] in ('+','-')
                   for a in ops[i][1] if uses[a]==1 and ops[a][0] in ('+','-'))
    for root in arithmetic:
        if root in parent_add or ops[root][0] not in ('+','-'): continue
        work=[(1,root)]; terms=[]; rest=[]
        while work:
            sign,i=work.pop()
            op,args=ops[i]
            if i!=root and uses[i]!=1:
                rest.append(sign*orig[i])
            elif op in ('+','-'):
                work.extend([(sign,args[0]),(sign if op=='+' else -sign,args[1])])
            elif op=='*':
                terms.append(sign*orig[args[0]]*orig[args[1]])
            else: rest.append(sign*orig[i])
        assert (sum(terms)+sum(rest))%p==orig[root]
        if len(terms)>=2: extended.append(len(terms))
    print('  Relaxed signed products:',sum(extended),'in groups >=8:',sum(x for x in extended if x>=8),
          'largest:',max(extended,default=0),'groups:',len(extended))


def shared_point():
    # Powers x^2..x^15 cost 14 multiplications. Products by x^0 are elided.
    p=2013265921; rng=random.Random(120)
    for batch in (1,4,16,64):
        x=rng.randrange(p)
        powers=[pow(x,j,p) for j in range(16)]
        for _ in range(batch):
            a=[rng.randrange(p) for _ in range(16)]
            h=a[-1]
            for v in reversed(a[:-1]): h=(v+x*h)%p
            assert h==sum(b*q for b,q in zip(a,powers))%p
        print("shared x, rows",batch,"Horner mul",15*batch,"powers mul",15*batch+14,
              "plain dense mul incl 1",16*batch+14,"extra power products per row",14/batch)


if __name__=='__main__':
    inspect("recursion",*risc(source()))
    for name in ['matrix','horner','fold','independent']:
        inspect(name,*synthetic(name))
    shared_point()
