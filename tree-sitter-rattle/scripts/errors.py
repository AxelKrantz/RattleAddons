"""Summarizes the ERROR and MISSING nodes in `tree-sitter parse` output.

Arguments: the list of files, the trees that `tree-sitter parse` printed for them in that order,
and how many rows to show.
"""
import collections
import re
import sys

paths = [line.rstrip("\n") for line in open(sys.argv[1]) if line.strip()]
top = int(sys.argv[3])
node = re.compile(r"^(\s*)(?:[a-z_]+: )?\((\w+)(?: (\"(?:[^\"\\]|\\.)*\"|\w+))? \[(\d+), (\d+)\]")

trees = []
current = []
for line in open(sys.argv[2], errors="replace"):
    if line.startswith("(source_file") and current:
        trees.append(current)
        current = []
    current.append(line)
if current:
    trees.append(current)

by_parent = collections.Counter()
by_site = collections.Counter()
examples = {}
missing = collections.Counter()
summary = re.compile(r"\((ERROR|MISSING)(?: (\"(?:[^\"\\\\]|\\\\.)*\"|\w+))? \[(\d+), (\d+)\]")
for path, tree in zip(paths, trees):
    first = summary.search(tree[-1]) if "Parse:" in tree[-1] else None
    if first and first.group(1) == "MISSING":
        missing[("(first in file)", first.group(2) or "")] += 1
    try:
        source = open(path, errors="replace").read().split("\n")
    except OSError:
        continue
    stack = []  # (indent, node type)
    for line in tree:
        m = node.match(line)
        if not m:
            continue
        indent, kind = len(m.group(1)), m.group(2)
        while stack and stack[-1][0] >= indent:
            stack.pop()
        parent = next((k for _, k in reversed(stack) if k != "ERROR"), "source_file")
        if kind == "MISSING":
            missing[(parent, m.group(3) or "")] += 1
        elif kind == "ERROR" and all(k != "ERROR" for _, k in stack):
            row, col = int(m.group(4)), int(m.group(5))
            text = source[row][col:].strip()[:50] if row < len(source) else ""
            word = re.match(r"[A-Za-z_]+|\S{1,3}", text)
            key = (parent, word.group(0) if word else "")
            by_parent[parent] += 1
            by_site[key] += 1
            examples.setdefault(key, f"{path}:{row + 1}:{col + 1}: {text}")
        stack.append((indent, kind))

print(f"\ntop ERROR parents ({sum(by_parent.values())} outermost ERROR nodes):")
for parent, n in by_parent.most_common(top):
    print(f"  {n:6}  {parent}")
print("\ntop ERROR sites (parent, first word at the error), with one example:")
for (parent, word), n in by_site.most_common(top):
    print(f"  {n:6}  {parent:26} {word!r:12} {examples[(parent, word)]}")
if missing:
    print("\ntop MISSING:")
    for (parent, what), n in missing.most_common(top):
        print(f"  {n:6}  {parent:26} {what}")
