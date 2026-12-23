# rust-exception: existing - a second count of the same people and rules, written apart from the Rust engine, to check it
# usage, from the top of the repository: python tools/second_count.py <use-id> <NCT> [<NCT> ...]
import json, re, sys
SALT = set("hydrochloride sodium potassium calcium maleate besylate mesylate succinate tartrate fumarate citrate acetate sulfate phosphate bromide chloride hcl carbonate".split())
P = json.load(open("data/people.json", encoding="utf-8")); F = P["facts"]; W = P["weight"]; D = P["drugs"]; T = P["takes"]; N = P["n"]
TOK = re.compile(r'\s*(?:(\d+(?:\.\d+)?)|("(?:[^"\\]|\\.)*")|(<=|>=|==|<|>|\(|\)|,)|([A-Za-z_][A-Za-z0-9_]*))')
def lex(s):
    out, i = [], 0
    while i < len(s):
        if s[i:].strip() == "": break
        m = TOK.match(s, i)
        if not m or m.end() == i: raise ValueError(f"cannot read at {i}: {s[i:i+20]!r}")
        num, st, op, word = m.groups(); i = m.end()
        out.append(("num", float(num)) if num else ("str", json.loads(st)) if st else ("op", op) if op else ("word", word))
    return out
class Parser:
    def __init__(s, toks): s.t, s.i = toks, 0
    def peek(s): return s.t[s.i] if s.i < len(s.t) else (None, None)
    def eat(s, v=None):
        k = s.peek(); s.i += 1
        if v is not None and k[1] != v: raise ValueError(f"wanted {v}, got {k}")
        return k
    def expr(s): return s.orr()
    def orr(s):
        a = [s.andd()]
        while s.peek() == ("word", "or"): s.eat(); a.append(s.andd())
        return ("or", a) if len(a) > 1 else a[0]
    def andd(s):
        a = [s.nott()]
        while s.peek() == ("word", "and"): s.eat(); a.append(s.nott())
        return ("and", a) if len(a) > 1 else a[0]
    def nott(s):
        if s.peek() == ("word", "not"): s.eat(); return ("not", s.nott())
        return s.cmp()
    def cmp(s):
        first = s.atom(); parts = []
        while s.peek()[0] == "op" and s.peek()[1] in ("<", "<=", ">", ">=", "=="): op = s.eat()[1]; parts.append((op, s.atom()))
        if not parts: return first
        chain, left = [], first
        for op, right in parts: chain.append(("cmp", op, left, right)); left = right
        return ("and", chain) if len(chain) > 1 else chain[0]
    def atom(s):
        k, v = s.eat()
        if k == "num": return ("num", v)
        if k == "op" and v == "(": e = s.expr(); s.eat(")"); return e
        if k == "word" and v in ("true", "false"): return ("lit", v == "true")
        if k == "word" and v in ("count", "takes", "ask", "promise", "judge", "vague"):
            s.eat("("); args = [s.expr() if v == "count" else ("str", s.eat()[1])]
            while s.peek() == ("op", ","): s.eat(); args.append(s.expr() if v == "count" else ("str", s.eat()[1]))
            s.eat(")"); return (v, args)
        if k == "word": return ("fact", v)
        raise ValueError(f"unexpected {k} {v}")
def parts(name): return [p for p in re.split(r";\s*|\s+", name.lower()) if p and p not in SALT]
def takes(i, names):
    t = T[i]
    if t is None: return None
    hit = any(D[j] != "?" and (n in [D[j].lower()] + parts(D[j]) + [" ".join(parts(x)) for x in D[j].lower().split("; ")]) for j in t for n in names)
    return True if hit else (None if any(D[j] == "?" for j in t) else False)
def ev(e, i):
    k = e[0]
    if k == "num": return e[1]
    if k == "lit": return e[1]
    if k == "fact": v = F[e[1]][i]; return None if v is None else v
    if k == "promise": return True
    if k in ("ask", "judge", "vague"): return None
    if k == "takes": return takes(i, [a[1].lower() for a in e[1]])
    if k == "count": vals = [None if (v := ev(a, i)) is None else truthy(v) for a in e[1]]; return ("range", sum(v is True for v in vals), sum(v is True or v is None for v in vals))
    if k == "not": v = ev(e[1], i); return None if v is None else not truthy(v)
    if k in ("and", "or"):
        vals = [ev(a, i) for a in e[1]]; vals = [None if v is None else truthy(v) for v in vals]
        if k == "and": return False if False in vals else (True if all(v is True for v in vals) else None)
        return True if True in vals else (False if all(v is False for v in vals) else None)
    if k == "cmp":
        a, b = ev(e[2], i), ev(e[3], i)
        if a is None or b is None: return None
        A = list(range(a[1], a[2] + 1)) if isinstance(a, tuple) else [float(a)]; B = list(range(b[1], b[2] + 1)) if isinstance(b, tuple) else [float(b)]
        op = {"<": lambda x, y: x < y, "<=": lambda x, y: x <= y, ">": lambda x, y: x > y, ">=": lambda x, y: x >= y, "==": lambda x, y: x == y}[e[1]]
        r = {op(x, y) for x in A for y in B}; return r.pop() if len(r) == 1 else None
    raise ValueError(k)
def truthy(v): return bool(v) if not isinstance(v, tuple) else (v[1] > 0)
facts = {f["name"] for f in json.load(open("data/facts.json", encoding="utf-8"))["facts"]}
use = next(u for u in json.load(open("data/drugs.json", encoding="utf-8"))["uses"] if u["id"] == sys.argv[1])
group = [i for i in range(N) if ev(Parser(lex(use["for_expr"])).expr(), i) is True]; gw = sum(W[i] for i in group)
print(use["id"], "group", len(group), f"weighted {gw:,}", f"{100 * gw / sum(W):.1f}% of survey")
for nct in sys.argv[2:]:
    d = json.load(open(f"data/rules/{nct}.json", encoding="utf-8")); rules = d["rules"] if isinstance(d, dict) else d
    doors = []
    for r in rules:
        e = Parser(lex(r["expr"])).expr()
        doors.append((r["side"], r.get("kind"), r.get("settled_by"), e))
    sw = sa = 0
    for i in group:
        who = anyshut = False
        for side, kind, by, e in doors:
            if by == "open": continue
            v = ev(e, i); v = None if v is None else truthy(v)
            shut = (v is False) if side == "admit" else (v is True)
            if shut: anyshut = True; who = who or kind == "who"
        sw += W[i] * who; sa += W[i] * anyshut
    print(f"  {nct} doors {len(doors)}  shut_who {100 * sw / gw:.1f}%  shut_any {100 * sa / gw:.1f}%")
