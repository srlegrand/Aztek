#!/usr/bin/env python3
"""Runs open source scripts people use with the reference through Aztek's batch mode.

    tools/compat/run.py [--aztek build/Aztek/AppRun] [--dir build/compat] [--update] [case ...]

sources.tsv names each project, the commit it is pinned to, its licence, and under `needs` the packages from PyPI it
expects to find beside it (the reference's Python comes with some; they are installed into --dir/site, pinned). Nothing of theirs is kept in this
repository: each is fetched at its pin into --dir the first time. cases/ holds one script per thing checked; its first
line, `# sources: a b`, says which projects it needs on the path. expected.tsv says which cases pass today, so a run
fails only when one that passed stops passing; --update rewrites it from this run.
"""
import argparse
import csv
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))


def sources():
    with open(os.path.join(HERE, "sources.tsv"), newline="") as f:
        return {r["name"]: r for r in csv.DictReader(f, delimiter="\t")}


def fetch(src, base):
    """The project at its pinned commit, in base/<into>. Fetched once."""
    dest = os.path.join(base, src["into"])
    if os.path.isdir(os.path.join(dest, ".git")):
        have = subprocess.run(["git", "-C", dest, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        if have == src["commit"]:
            return dest
    os.makedirs(dest, exist_ok=True)
    run = lambda *a: subprocess.run(["git", "-C", dest, *a], check=True, capture_output=True, text=True)
    if not os.path.isdir(os.path.join(dest, ".git")):
        run("init", "-q")
        run("remote", "add", "origin", src["repo"])
    run("fetch", "-q", "--depth", "1", "origin", src["commit"])
    run("checkout", "-q", "--detach", "FETCH_HEAD")
    return dest


def needs(src, base):
    """The PyPI packages a project expects, installed once into base/site. Returns that folder."""
    site = os.path.join(base, "site")
    for spec in filter(None, src.get("needs", "").split(",")):
        marker = os.path.join(site, "." + spec.replace("=", "_"))
        if not os.path.exists(marker):
            subprocess.run([sys.executable, "-m", "pip", "install", "-q", "--no-deps", "--target", site, spec], check=True, capture_output=True, text=True)
            open(marker, "w").close()
    return site


def case_sources(path):
    with open(path) as f:
        first = f.readline()
    return first.split(":", 1)[1].split() if first.startswith("# sources:") else []


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--aztek", default=os.environ.get("AZTEK_BIN", os.path.join(ROOT, "build", "Aztek", "AppRun")))
    ap.add_argument("--dir", default=os.path.join(ROOT, "build", "compat"))
    ap.add_argument("--update", action="store_true", help="rewrite expected.tsv from this run")
    ap.add_argument("--timeout", type=int, default=300)
    ap.add_argument("cases", nargs="*")
    args = ap.parse_args()
    if not os.path.exists(args.aztek):
        sys.exit(f"{args.aztek}: not found. Build Aztek first, or give --aztek.")
    known = sources()
    expected_path = os.path.join(HERE, "expected.tsv")
    expected = {}
    if os.path.exists(expected_path):
        with open(expected_path, newline="") as f:
            expected = {r["case"]: r for r in csv.DictReader(f, delimiter="\t")}
    names = sorted(n[:-3] for n in os.listdir(os.path.join(HERE, "cases")) if n.endswith(".py"))
    if args.cases:
        names = [n for n in names if n in args.cases]
    results, regressions = [], []
    for name in names:
        script = os.path.join(HERE, "cases", name + ".py")
        paths, site = [], ""
        try:
            for s in case_sources(script):
                dest = fetch(known[s], args.dir)
                if known[s].get("needs"):
                    site = needs(known[s], args.dir)
                paths += [os.path.normpath(os.path.join(dest, p)) for p in known[s]["paths"].split(",")]
        except (subprocess.CalledProcessError, KeyError) as e:
            results.append((name, "fetch", getattr(e, "stderr", "") or str(e)))
            continue
        env = dict(os.environ, AZTEK_COMPAT_PATHS=os.pathsep.join(paths), AZTEK_COMPAT_SITE=site, AZTEK_COMPAT_TMP=os.path.join(args.dir, "tmp", name))
        os.makedirs(env["AZTEK_COMPAT_TMP"], exist_ok=True)
        start = time.time()
        try:
            p = subprocess.run([args.aztek, "--batch", "--script", script], env=env, capture_output=True, text=True, timeout=args.timeout)
            status, log = ("pass" if p.returncode == 0 else "fail"), (p.stdout + p.stderr)
        except subprocess.TimeoutExpired as e:
            status, log = "fail", f"timed out after {args.timeout}s\n{e.stdout or ''}{e.stderr or ''}"
        last = [l for l in log.strip().splitlines() if l.strip()][-1:] or [""]
        results.append((name, status, "" if status == "pass" else last[0][:200]))
        print(f"{status:5} {name:28} {time.time() - start:5.1f}s  {results[-1][2]}")
        if status != "pass":
            with open(os.path.join(env["AZTEK_COMPAT_TMP"], "log.txt"), "w") as f:
                f.write(log)
            if expected.get(name, {}).get("status") == "pass":
                regressions.append(name)
        elif expected.get(name, {}).get("status") == "fail":
            print(f"      {name} passes now: run with --update to record it")
    if args.update:
        with open(expected_path, "w", newline="") as f:
            w = csv.writer(f, delimiter="\t", lineterminator="\n")
            w.writerow(["case", "status", "note"])
            for name, status, note in results:
                w.writerow([name, "pass" if status == "pass" else "fail", note])
    passed = sum(1 for r in results if r[1] == "pass")
    print(f"{passed} of {len(results)} pass" + (f"; stopped passing: {', '.join(regressions)}" if regressions else ""))
    sys.exit(1 if regressions else 0)


if __name__ == "__main__":
    main()
