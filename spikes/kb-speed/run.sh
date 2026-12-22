#!/bin/bash
# Usage: run.sh <kb-speed binary> <work folder> <report.md>. Five invented worlds at each size, a fresh process for each.
set -euo pipefail
bin=$1 work=$2 report=$3
rm -rf "$work"; mkdir -p "$work"
"$bin" check
for facts in 1000 10000 100000; do
  for seed in 1 2 3 4 5; do
    dir="$work/$facts-$seed"; mkdir "$dir"
    printf 'load\t%s\n' "$(sysctl -n vm.loadavg | awk '{print $2}')" > "$work/$facts-$seed.tsv"
    { "$bin" make "$dir" "$facts" "$seed"; "$bin" ask "$dir" "$seed"; } >> "$work/$facts-$seed.tsv"
    rm -rf "$dir"
  done
done
python3 - "$work" > "$report" <<'P'
import sys,statistics as st
w=sys.argv[1]; D={}; order=[]
for n in (1000,10000,100000):
    for s in range(1,6):
        for l in open(f"{w}/{n}-{s}.tsv"):
            k,v=l.rstrip("\n").split("\t")
            if k not in order: order.append(k)
            D.setdefault((k,n),[]).append(v)
print("| Measure (median of 5 worlds, lowest to highest) | 1,000 facts | 10,000 | 100,000 |\n| --- | --- | --- | --- |")
for k in order:
    if k=="sqlite": continue
    c=[]
    for n in (1000,10000,100000):
        v=[float(x) for x in D[k,n]]; f=lambda x:f"{x:,.0f}" if x>=100 else f"{x:.2f}" if x<10 else f"{x:.1f}"
        c.append(f"{f(st.median(v))} ({f(min(v))} to {f(max(v))})")
    print("|",k,"|"," | ".join(c),"|")
print("\nSQLite",D["sqlite",1000][0])
P
cat "$report"
