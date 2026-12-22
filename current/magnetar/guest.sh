set -eu
cd mag
export RAYON_NUM_THREADS=1
cc="python3 -m ziglang cc -target riscv64-freestanding -mcpu=generic_rv64 -mabi=lp64 -mcmodel=medany -mno-relax -O2 -nostdlib -ffreestanding -fno-pic -fno-builtin -Iguest -c"
mkdir -p bench
for g in fib keccak-f1600;do
$cc guest/rt/start.S -o start.o
$cc guest/examples/$g.c -o main.o
"$(rustc --print sysroot)/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" -flavor gnu -static -T guest/link.ld -z max-page-size=8 --defsym=__stack_top=2147745792 --defsym=__input_base=2147745792 --defsym=__output_base=2147876864 --defsym=__stack_size=65536 start.o main.o -o bench/$g.elf
done
cd bench
printf '\x13\0\0\0\0\0\0\0' >fib.in
head -c200 /dev/zero >keccak-f1600.in
for g in fib keccak-f1600;do
om=../target/release/om
$om keygen --elf $g.elf --out $g.vk --ram-log-words 16 --input-log-words 14 --output-log-words 14 --profile provable-120
$om prove --elf $g.elf --vk $g.vk --input $g.in --out $g.pf --instance $g.inst
$om verify --vk $g.vk --instance $g.inst --proof $g.pf
done
