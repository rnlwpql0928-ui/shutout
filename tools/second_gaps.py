# rust-exception: existing - a second count of who is shut out more, written apart from the Rust engine, to check web/public/gaps.json
# usage, from the top of the repository: python tools/second_gaps.py [<use-id> ...]   it stops with an error if any number differs
import json, math, sys
from collections import defaultdict
wanted = sys.argv[1:]; source = open("tools/second_count.py", encoding="utf-8").read()
exec(source[:source.index("facts = {f[")])                      # the reader and the evaluator of the second count
truthy = lambda v: bool(v) if not isinstance(v, tuple) else v[1] > 0
A = P["about"]; race, stratum, psu = A["race"], A["stratum"], A["psu"]; male = F["male"]
GROUP = {"Black": lambda i: race[i] == 4, "White": lambda i: race[i] == 3, "Hispanic": lambda i: race[i] in (1, 2), "Asian": lambda i: race[i] == 6,
         "Women": lambda i: male[i] is not None and not male[i], "Men": lambda i: bool(male[i])}
places = defaultdict(set)
for h, p in zip(stratum, psu): places[h].add(p)
free = sum(map(len, places.values())) - len(places)
T975 = {25: 2.05954}[free]                                      # from the t table
def share(ids, hit): return sum(W[i] for i in ids if hit[i]) / sum(W[i] for i in ids)
def gap(one, other, hit):
    a, b, pull = share(one, hit), share(other, hit), defaultdict(float)
    for ids, s, sign in ((one, a, 1), (other, b, -1)):
        total = sum(W[i] for i in ids)
        for i in ids: pull[stratum[i], psu[i]] += sign * W[i] * (hit[i] - s) / total
    var = 0
    for h, ps in places.items():
        mean = sum(pull[h, p] for p in ps) / len(ps); var += len(ps) / (len(ps) - 1) * sum((pull[h, p] - mean) ** 2 for p in ps)
    return a - b, a - b - T975 * math.sqrt(var), a - b + T975 * math.sqrt(var)
bundle = json.load(open("web/public/bundle.json", encoding="utf-8")); report = json.load(open("web/public/gaps.json", encoding="utf-8"))
assert report["freedom"] == free
old = [0 if a < 45 else 1 if a < 65 else 2 for a in F["age"]]
def error(pull):
    var = 0
    for h, ps in places.items():
        mean = sum(pull[h, p] for p in ps) / len(ps); var += len(ps) / (len(ps) - 1) * sum((pull[h, p] - mean) ** 2 for p in ps)
    return T975 * math.sqrt(var)
def even_gap(one, other, members, hit):                         # the gap at each age, weighed by the ages of everyone the label covers
    at = lambda ids, k: [i for i in ids if old[i] == k]; ages = [k for k in range(3) if at(one, k) and at(other, k)]
    size = {k: sum(W[i] for i in at(members, k)) for k in ages}; total = sum(size.values()); pull = defaultdict(float); by = {}
    for k in ages:
        a, b = share(at(one, k), hit), share(at(other, k), hit); by[k] = a - b
        for ids, s, sign in ((at(one, k), a, 1), (at(other, k), b, -1)):
            weight = sum(W[i] for i in ids)
            for i in ids: pull[stratum[i], psu[i]] += sign * size[k] / total * W[i] * (hit[i] - s) / weight
    mid = sum(size[k] / total * by[k] for k in ages)
    for k in ages:
        for i in at(members, k): pull[stratum[i], psu[i]] += W[i] * (by[k] - mid) / total
    return mid, mid - error(pull), mid + error(pull)
even = defaultdict(lambda: [0, 0, 0])
checked = 0; higher = defaultdict(int); clear = defaultdict(int); lower = defaultdict(int)
for use in bundle["uses"]:
    if wanted and use["id"] not in wanted: continue
    group = Parser(lex(use["for_expr"])).expr(); members = [i for i in range(N) if ev(group, i) is True]; out = {i: True for i in members}
    read = [nct for nct in use["trials"] if bundle["trials"][nct].get("rules")]
    if not read: assert use["id"] not in report["uses"], use["id"]; continue
    for nct in read:
        hit = {i: False for i in members}
        for r in bundle["trials"][nct]["rules"]:
            if r["kind"] != "who" or r["settled_by"] == "open": continue
            e = Parser(lex(r["expr"])).expr()
            for i in members:
                v = ev(e, i)
                if v is not None and truthy(v) == (r["side"] != "admit"): hit[i] = True
        for i in members: out[i] = out[i] and hit[i]
    for axis in report["uses"][use["id"]].values():
        for band in axis["bands"]:
            ids = [i for i in members if GROUP[band["band"]](i)]; assert len(ids) == band["n"], (use["id"], band)
            if len(ids) >= 30: assert abs(share(ids, out) - band["shut_everywhere_who"]) < 1e-9, (use["id"], band); checked += 1
        for g in axis["gaps"]:
            sides = [[i for i in members if GROUP[g[k]](i)] for k in ("band", "against")]; mine = gap(*sides, out)
            assert all(abs(m - g[k]) < 1e-4 for m, k in zip(mine, ("by", "low", "high"))), (use["id"], g, mine)
            higher[g["band"]] += mine[0] > 0; clear[g["band"]] += mine[1] > 0; lower[g["band"]] += mine[2] < 0; checked += 1
            for k, yes in enumerate((lambda m: (m[0] > 0, m[1] > 0, m[2] < 0))(even_gap(*sides, members, out))): even[g["band"]][k] += yes
    print(use["id"], "same", flush=True)
if not wanted:
    for tallies in report["summary"].values():
        for t in tallies: assert (higher[t["band"]], clear[t["band"]], lower[t["band"]]) == (t["higher"], t["clearly_higher"], t["clearly_lower"]), t
        for t in tallies: assert even[t["band"]] == [t["same_ages_higher"], t["same_ages_clearly_higher"], t["same_ages_clearly_lower"]], (t, even[t["band"]])
print(f"{checked} shares and gaps are the same in both programs")
