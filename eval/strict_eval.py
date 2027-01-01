"""Exact comparison of completed hybrid notes searches."""
import hashlib
import math
import sys

K = 10


def metrics(ranked, rel):
    gains = [rel.get(c, 0) for c in ranked[:K]]
    dcg = sum((2 ** g - 1) / math.log2(i + 2) for i, g in enumerate(gains))
    ideal = sorted((g for g in rel.values() if g > 0), reverse=True)[:K]
    idcg = sum((2 ** g - 1) / math.log2(i + 2) for i, g in enumerate(ideal))
    relevant = {c for c, g in rel.items() if g > 0}
    recall = len(relevant & set(ranked[:K])) / len(relevant) if relevant else 0.0
    mrr = next((1 / (i + 1) for i, g in enumerate(gains) if g > 0), 0.0)
    return (dcg / idcg if idcg else 0.0), recall, mrr


def query_result(query, response, corpus_ids, rel):
    qid = query["id"]
    if (response.get("keyword_only") is not False or response.get("pending_embeddings") != 0
            or response.get("failed_embeddings") != 0 or response.get("embedder_changed")):
        sys.exit(f"{qid}: incomplete hybrid search or changed embedder")
    hits = [{"id": corpus_ids[h["note_id"]], "rank": h["rank"],
             "version": h["version"], "title_sha256": hashlib.sha256(h["title"].encode()).hexdigest(),
             "body_sha256": hashlib.sha256(h["body"].encode()).hexdigest()}
            for h in response["hits"]]
    ranked = [h["id"] for h in hits]
    if len(set(ranked)) != len(ranked):
        sys.exit(f"{qid}: duplicate hit")
    ndcg, recall, mrr = metrics(ranked, rel)
    return dict(id=qid, kind=query["kind"], hits=hits, ndcg10=ndcg, recall10=recall, mrr10=mrr)


def baseline_gate(current, baseline):
    expected = {row.get("id"): row for row in baseline}
    actual = {row.get("id"): row for row in current}
    if (not actual or None in actual or None in expected or len(actual) != len(current)
            or len(expected) != len(baseline) or actual.keys() != expected.keys()):
        print("baseline gate FAIL: missing, duplicate or unexpected query IDs")
        return 1
    changed = [qid for qid in actual if actual[qid] != expected[qid]]
    if changed:
        print("baseline gate FAIL: changed hits or metrics for", ", ".join(changed))
        return 1
    print(f"baseline gate PASS: identical hits and metrics for {len(actual)} queries")
    return 0
