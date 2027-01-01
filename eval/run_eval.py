#!/usr/bin/env python3
"""Retrieval eval: load notes_eval corpus into a temp memhub-mcp DB,
run queries through search_notes, report nDCG@10 / Recall@10 / MRR@10. Stdlib only."""
import argparse
import json
import os
import subprocess
import sys
import tempfile
import time
from collections import defaultdict
from pathlib import Path

from strict_eval import K, baseline_gate, query_result

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "eval" / "notes_eval"



class Mcp:
    def __init__(self, binary, env):
        self.p = subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  env=env, text=True, bufsize=1)
        self.n = 0
        self.rpc("initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                                "clientInfo": {"name": "run_eval", "version": "1"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, msg):
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()

    def rpc(self, method, params):
        self.n += 1
        self.send({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params})
        while True:
            line = self.p.stdout.readline()
            if not line:
                sys.exit(f"server closed during {method}")
            msg = json.loads(line)
            if msg.get("id") == self.n:
                if "error" in msg:
                    sys.exit(f"{method}: {msg['error']}")
                return msg["result"]

    def tool(self, name, args):
        res = self.rpc("tools/call", {"name": name, "arguments": args})
        text = res["content"][0]["text"]
        if res.get("isError"):
            sys.exit(f"{name}: {text}")
        return json.loads(text)

    def close(self):
        self.p.stdin.close()
        self.p.wait(timeout=10)


def load_jsonl(path):
    return [json.loads(l) for l in path.read_text().splitlines() if l.strip()]


def seed_corpus(env, rows):
    # Legacy documents exceed the write limit. Only seed a new database, before daemon startup.
    data = "".join(json.dumps({"title": r["title"], "body": r["body"]}) + "\n" for r in rows)
    ids = subprocess.check_output(["cargo", "run", "--quiet", "--release", "--example", "seed_eval"],
                                  cwd=ROOT, env=env, input=data, text=True).splitlines()
    return {int(key): row["id"] for key, row in zip(ids, rows, strict=True)}


def load_qrels():
    q = defaultdict(dict)
    for line in (DATA / "qrels.tsv").read_text().splitlines()[1:]:
        qid, cid, s = line.split("\t")
        q[qid][cid] = int(s)
    return q


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--split", choices=["dev", "test"], default="dev")
    ap.add_argument("--binary", default=str(ROOT / "target" / "release" / "memhub-mcp"))
    ap.add_argument("--per-query", help="write per-query metrics as JSONL to this path")
    ap.add_argument("--baseline", help="require identical ordered hits and metrics for every query")
    args = ap.parse_args()
    if args.baseline and args.per_query and Path(args.per_query).exists() and Path(args.baseline).samefile(args.per_query):
        ap.error("baseline and output must be different files")
    baseline = load_jsonl(Path(args.baseline)) if args.baseline else None

    tmp = tempfile.mkdtemp(prefix="memhub_mcp_eval_")
    env = dict(os.environ, MEMHUB_MCP_DB_PATH=f"{tmp}/memory.db",
               MEMHUB_MCP_SOCKET_PATH=f"{tmp}/daemon.sock", MEMHUB_MCP_IDLE_EXIT_SECS="2")
    corpus = load_jsonl(DATA / "corpus.jsonl")
    legacy = any(len(row["body"]) > 150 for row in corpus)
    id_to_cid = seed_corpus(env, corpus) if legacy else {}
    mcp = Mcp(args.binary, env)
    if not legacy:
        seen = set()
        for row in corpus:
            title, rid = row["title"], str(row["id"])
            if title.casefold() in seen:
                title = f"{title[:200 - len(rid) - 3]} [{rid}]"
            seen.add(title.casefold())
            out = mcp.tool("remember", {"title": title, "text": row["body"], "request_key": f"eval:{row['id']}"})
            id_to_cid[out["id"]] = row["id"]

    deadline = time.monotonic() + 60
    while mcp.tool("search_notes", {"query": corpus[-1]["title"], "limit": 1}).get("pending_embeddings", 0) > 0:
        if time.monotonic() > deadline:
            sys.exit("embeddings still pending after 60 s")
        time.sleep(0.5)

    qrels = load_qrels()
    queries = [q for q in load_jsonl(DATA / "queries.jsonl") if q["split"] == args.split]
    sums = defaultdict(lambda: [0.0, 0.0, 0.0, 0])
    if not queries or len({q["id"] for q in queries}) != len(queries):
        sys.exit("empty query set or duplicate query ID")
    per_query = []
    for q in queries:
        res = mcp.tool("search_notes", {"query": q["text"], "limit": K})
        result = query_result(q, res, id_to_cid, qrels[q["id"]])
        per_query.append(result)
        for key in ("all", q["kind"]):
            s = sums[key]
            s[0] += result["ndcg10"]
            s[1] += result["recall10"]
            s[2] += result["mrr10"]
            s[3] += 1
    mcp.close()
    if args.per_query:
        Path(args.per_query).write_text("".join(json.dumps(r) + "\n" for r in per_query))

    print(f"split={args.split} queries={len(queries)} keyword_only=False")
    print(f"{'subset':<12}{'n':>5}{'nDCG@10':>10}{'R@10':>8}{'MRR@10':>9}")
    for key, (n, r, m, c) in sorted(sums.items()):
        print(f"{key:<12}{c:>5}{n / c:>10.4f}{r / c:>8.4f}{m / c:>9.4f}")
    if baseline is not None:
        sys.exit(baseline_gate(per_query, baseline))


if __name__ == "__main__":
    main()
