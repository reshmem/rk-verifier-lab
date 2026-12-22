from pathlib import Path
import csv
def read(file):return list(csv.DictReader(open('lab/results/'+file+'.csv')))
data=read('summary');d={(r['fixture'],r['variant']):r for r in data}
pairs={(r['fixture'],r['variant'],r['baseline']):r for r in read('paired')}
assert len(data)==215 and all(int(x['reps'])==101 for x in data)
assert sum(int(x['rejects']) for x in data)==1242
st=['stwo-15','stwo-21','stwo-70']
names={'ross':'Ross','transparent':'Same script, fused','v2':'V2','v2_fused':'V2 + fusion','auto':'Auto only','v3':'V3','ross_region':'Forced kernels','direct':'Source → V3','native':'Native','gf_dag':'Binary DAG','gf_auto':'Recognized DAG','binary_native':'Fused + binary kernel'}
def table(fs,variants,unit=1000):
 text=['| Workload | Path | Median '+('ms' if unit==1000 else 'µs')+' | p10–p90 | Peak heap B | Allocation volume B | Script B | Payload B |','|---|---|---:|---:|---:|---:|---:|---:|']
 for f in fs:
  for v in variants:
   a=d[f,v]
   times=[float(a[k+'_us'])/unit for k in ('p50','p10','p90')]
   tail=' | '.join(f'{int(a[k]):,}' for k in ['peak_heap_B','allocation_volume_B','script_B','payload_B'])
   text.append(f'| {f} | {names[v]} | {times[0]:.3f} | {times[1]:.3f}–{times[2]:.3f} | {tail} |')
 return '\n'.join(text)
def grid(fs):
 return '\n'.join(['| Workload | Ross | Same script, fused | V2 | V2 + fusion | Auto only | V3 | Forced kernels |','|---|---:|---:|---:|---:|---:|---:|---:|']+['| '+f+' | '+' | '.join(f'{float(d[f,v]["p50_us"]):,.2f}' for v in list(names)[:7])+' |' for f in fs])
out=f'''# Kaspa verifier experiment 3

22 December 2026 · Rust · 101 repetitions per case · 215 cases

**Try transparent execution first.** On three complete Stwo proofs, the node saved 25.8–29.3% of the original execution time while reading Ross’s exact bytes. The programmable hybrid saved another 9.9–11.8% relative to the fused node. This is the incremental performance case for new instructions. The stronger reason to explore them is portability to future verifiers.

**The choice depends on the workload.** The live RISC Zero receipt was effectively tied. The hybrid halved the time for one SP1 Merkle opening, yet lost to the fused original on the fastest WHIR encoding. Binary fields benefited most from a packed arithmetic implementation. A generic prime-field interpreter alone cannot deliver those gains.

## 1. Same proofs, fresh baselines

{table(st,['ross','transparent','v2','v3','direct'])}

| Workload | V3 vs Ross | V3 vs V2 | V3 vs fused original | Rounds beating fused original | V3 heap vs Ross |
|---|---:|---:|---:|---:|---:|
'''
for f in st:
 a=d[f,'v3'];b=d[f,'ross']
 out+='| '+f+' | '+' | '.join(f'{100*(float(pairs[f,"v3",v]["ratio_of_medians"])-1):+.1f}%' for v in ['ross','v2','transparent'])+f' | {pairs[f,"v3","transparent"]["wins"]}/101 | {100*(int(a["peak_heap_B"])/int(b["peak_heap_B"])-1):+.1f}% |\n'
out+='''
Percentages compare medians. Lower is better. The full CSV includes exact bytes. The paired file includes the distribution of within-round ratios. Only the serialized script contributes to the script column. The input proof payload is separate.

## 2. Five experiments

**Automatic recognition.** At dictionary installation the engine compares complete arithmetic descriptors with compiler-generated templates, including wiring, constants, flags and outputs. Exact matches use the corresponding optimized field operation. Other programs run through the original interpreter. The contract test changes a single multiply to an addition, checks fallback and verifies the result and budget. This recognizes canonical programs, so algebraically equivalent rewrites can miss. The frontend targets these templates. A 100% match on the generated corpus does not estimate arbitrary third-party code coverage.

**Transparent fusion.** The VM scans the original bytes at execution time. It combines literal arguments with operations such as Pick, Roll, slice, payload read, Gather, Dot and BitProduct. Unmatched instructions use upstream decoding. The original P2SH commitment, operands, serialized bytes and measured upstream script units were unchanged on the tested scripts. It performed 5,500, 7,331 and 33,146 fused groups on the three Stwo proofs. This experiment fuses instruction sequences around individual operations. The hybrid additionally shares buffers across vector calls.

**Metering.** Before vector work, both implementations debit a common experimental counter. A vector with input byte lengths A and B, n columns and m rows costs 32 + A + B + n × m × w², where w is the wider logical input element in four-byte words, accounting for row broadcast and initial state. An indexed read of c elements of width b costs 32 + c × (b + 2). The scripts passed at the measured budget and failed one tick below it. Hybrid plans separately bound dictionary and region bytes plus n × m × virtual slots. The ordinary host continues to enforce its own script units.

The common vector counter deliberately excludes hashing, scalar work and other host costs. It gave each equivalent vector schedule the same price. It does not capture the large cost disparity between generic and packed binary arithmetic. Upstream script units on hybrid programs omit a production price for the new instructions. Do not interpret the lower upstream total as a gas saving. Production adoption still requires full accounting and validation of all paths, including inactive branches, malformed scripts and maximum stack use.

**Source compilation.** A new backend captures typed vector sites from the original Stwo generator, interleaved with opaque host fragments. It compiles without reading proof operands to infer vector widths. Reference execution is used separately for validation. The backend keeps the original verifier schedule and merges adjacent payload spans. It produced identical bytes to V3 on 15 and 21 queries and saved just seven bytes on 70. Timing differences between identical programs reflect measurement variation. This experiment leaves an independent whole-verifier rewrite open.

**New systems.** The extra cases cover two full Open Magnetar proofs, a full Plonky3 WHIR opening proof, and SP1 and leanVM sections. Scope is specified below. OpenVM, Binius and Flock have no standalone results in this package. The binary examples are separate implementations and should not be extrapolated to those systems.

## 3. Isolate the execution effects

Median microseconds. V2 is the prior generic region evaluator rebuilt with the shared laboratory meter and validation hooks. V2 + fusion combines it with host superinstructions. Auto only enables pattern recognition without host fusion. V3 enables both. Forced kernels reproduces the earlier control with unconditional Ross kernels inside the same regions and no transparent host fusion.

'''+grid(st+['r0-live','r0-Tower-poly','r0-Deg4-poly'])+'''

On Stwo, automatic recognition alone landed within 2.3% of the forced control. The additional V3 gain comes from also fusing host instructions. The comparison would be misleading if all gains were attributed to recognizing arithmetic.

## 4. RISC Zero

'''+table(['r0-live'],['native','ross','transparent','v2','v3'])+'''

The complete legacy 222,668-byte seal ran through risc0-zkp 3.0.6. Only the live constraint polynomial callback ran in Script. Its inputs are bound to actual verifier values. The other phases stayed native. Script and payload sizes cover the callback. Timing includes setup inside it. The receipt result moved by just 0.09% between V3 and Ross. The standalone RISC Zero parts in the CSV overlap that workload.

## 5. Open Magnetar

I used the independent [Open Magnetar](https://github.com/Lulzx/open-magnetar) implementation. These are local measurements of that Rust code. They cannot be attributed to Microsoft’s implementation. I compiled two RV64I ELF guests, generated proofs using the upstream profile named `provable-120`, and verified both. The profile name is an upstream parameter choice, with no independent security assessment here.

| Full check | Path | Median ms | p10–p90 ms | Peak heap B | Proof B | Callback code B |
|---|---|---:|---:|---:|---:|---:|
'''
for f in ['fib','keccak-f1600']:
 for v in ['native','gf_dag','gf_auto']:
  x=d[f,v]
  out+=f'| {f} | {names[v]} | {float(x["p50_us"])/1000:.3f} | {float(x["p10_us"])/1000:.3f}–{float(x["p90_us"])/1000:.3f} | {int(x["peak_heap_B"]):,} | {int(x["proof_B"]):,} | {x["callback_B"]} |\n'
out+='''
Fibonacci ran for 256 cycles and Keccak-f1600 for 32,768. The timed SDK call decodes the key, instance and proof. A separate GF(2¹²⁸) adapter replaces only interpolation during live verification. The compiler emits a 1,340-byte dictionary containing weights and gate programs for sizes 3 through 7. Both implementations reuse precomputed inverse denominators. Automatic recognition additionally uses prefix and suffix products. All 255 and 389 interpolations were compared against upstream in an untimed pass. Recognition showed no clear further win over the generic binary DAG. The dictionary is trusted compiler output and is not a Kaspa script.

### Same interpolation values in Kaspa

'''+table(['om-fib','om-keccak-f1600','lean-eq','lean-tensor','lean-row'],['ross','transparent','binary_native'])+'''

These are separate P2SH replays. Each Magnetar script checks every captured interpolation output using Gather, BitProduct, Dot and byte operations. Each leanVM script checks one exported calculation over GF(2⁶⁴) or its cubic extension. No complete leanVM proof was executed. The binary specialization detects exact field descriptors and uses fixed-width polynomial arithmetic for supported vector shapes, falling back otherwise. All three paths consume the same scripts. Ross’s branch has a prime-field word fast path and uses generic coefficient arithmetic here. The speedups are relative to that implementation. V2 does not support these binary programs. The full-proof timings above cannot be compared directly with isolated replays.

## 6. SP1 and WHIR

'''+grid(sorted({k[0] for k in d if k[0].startswith(('sp1','whir-'))}))+'''

Median microseconds. SP1 scripts use the pinned Hypercube compressed-proof dump, including one Poseidon2 Merkle opening, a query fold, batched openings and the jagged sumcheck. The Merkle case fell from 2.118 ms to 0.975 ms but grew from 29,057 to 33,342 script bytes. The smaller sections have mixed results. There is no full SP1 receipt result.

The [Plonky3 WHIR](https://docs.rs/p3-whir/0.7.0/p3_whir/) example generated a deterministic 38,615-byte opening proof with 16 variables, folding factor four and a PoW setting of eight. Native verification took 2.242 ms and 62,872 peak heap bytes. Changing an out-of-domain answer failed verification. The separate script replays all 122 authenticated rows in three batches using the weights captured from the native verifier. Each row has 16 entries. The replay excludes transcript, authentication and weight generation. On the tower encoding, transparent fusion was the fastest of the three primary candidates. The original script was just 109 bytes against 289 bytes for V3.

## 7. Measurement details

- Linux x86-64 virtual AMD EPYC 9V74, Rust 1.95.0, release, 16 codegen units, no LTO. Timed runs used CPU 2 for the main suite and CPU 6 for the separate WHIR supplement. Some build and supplement work overlapped on other cores. Wall-clock distributions reflect shared-machine noise. This is one host and one run per fixture, with repeated observations of the same proof.
- Five warmups then 101 measured rounds. Competing paths rotate order by one slot per round. The clock spans VM execution, parsing, P2SH checks and runtime matching. Standalone script timing excludes file I/O, offline lowering, transaction setup and VM construction. The native WHIR timer includes challenger initialization and verification of a decoded proof, excluding proof generation and serialization. Native Open Magnetar timing includes adapter setup and teardown.
- Peak memory is the largest incremental live Rust allocation size over three separate allocator-instrumented passes. Cumulative bytes charge the new size on reallocation. Preallocated inputs, stack, allocator overhead and program image are excluded. No process RSS claims are made.
- The 215 rows include 1,242 rejection checks per pass counted across modes, including repeated mutations of the same fixture. These are functional checks, not a soundness audit. The 200 standalone script-mode cases have separate meter records. The experiment compares optimized execution under a permissive host-unit ceiling. V3 script plus payload remains 197,194, 264,428 and 1,108,409 bytes before framing. The two larger Stwo proofs exceed the earlier harness’s 250,000-byte transaction equivalent.
- Pinned source, raw data, exact scripts, manifests, compiler code and reproducibility instructions are in Verifier-lab-v3.zip. Verifier-results-v3.csv contains all measurements. Empty fields mean the quantity is inapplicable or unmeasured. Native callbacks have no full Script size.

## Recommendation

First validate transparent fusion against the upstream interpreter on a larger corpus, including exact failure and resource accounting. It preserves the wire format. Next test packed binary kernels independently. Keep the circuit design experimental until it demonstrates an advantage on independently authored programs after full pricing. A consensus extension adds bytecode validation, register lifetime rules, deterministic charging and compiler support. The Stwo figures measure the incremental benefit that needs to justify this cost.
'''
assert d['stwo-21','transparent']['fused_groups'] in out.replace(',','')
Path('Benchmark-v3.md').write_text(out)
