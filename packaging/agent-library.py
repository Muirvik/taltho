#!/usr/bin/env python3
"""Builds web/static/agent-library.json from the agent catalog of Hermes Agent (MIT).

    git clone https://github.com/NousResearch/hermes-agent && git -C hermes-agent checkout COMMIT
    python3 packaging/agent-library.py hermes-agent

The catalog files are read as data only; nothing from them is run.
"""
import json
import re
import subprocess
import sys
from pathlib import Path

import yaml

COMMIT = "c50cac7b30b1ebfe0d4daa2f9081140c0cf82592"

# Smidvi draws its own faces, so each agent gets a colour and something to wear.
LOOKS = {
    "competitor-watch": ("#6c86ea", "glasses"),
    "daily-newspaper": ("#c9a227", "cap"),
    "decision-coach": ("#9b6fd4", "bow_tie"),
    "design-critic": ("#d9679a", "shades"),
    "game-development-studio": ("#e5675c", "headphones"),
    "inbox-manager": ("#38a889", "cap"),
    "meeting-recap": ("#4f9dc4", "glasses"),
    "pr-supervisor": ("#7a8aa0", "headphones"),
    "qa-walker": ("#c97a3d", "beanie"),
    "refund-tracker": ("#5aa55a", "flower"),
    "research-desk": ("#38a889", "glasses"),
    "study-coach": ("#6c86ea", "wizard"),
    "x-pulse": ("#5b5f6b", "shades"),
}
# What an agent wants that Smidvi does not have.
LIMITS = {
    "x-pulse": "Made for X search with an xAI sign-in. Smidvi has no X search of its own, "
    "so this one only works with an AI that can search X itself.",
}

SMIDVI = """

## Running in Smidvi

These instructions and your skills were written for Hermes Agent. Here:
- `clarify` is the `ask` tool, or simply a short question in chat.
- `cronjob` and `cronjob_manage` are your routines. Yours are paused under Planning. Once the
  owner agrees on a time, use `make_routine`, then `delete_routine` for the paused one.
- `memory` is `remember` and `memories`; `session_search` is `search_messages`.
- `delegate_task` is `start_thread`; `skill_view` is `read_skill`. Files that come with a skill
  are at the end of its text; write one to disk before you use it.
- `manage_connections` does not exist. Ask the owner to set up the connection in Smidvi.
- Smidvi has no silent answer. Where you read `[SILENT]`, answer with one short line that
  there is nothing new.
- Use the terminal, file, web and browser tools that your own AI gives you. If one is missing,
  say so instead of pretending."""

ROUTINE = "(Smidvi has no silent answer: where this says [SILENT], answer with one short line that there is nothing new.)\n\n"


def front(text):
    """The front matter and the rest of a skill."""
    found = re.match(r"\A---\n(.*?)\n---\n(.*)\Z", text, re.S)
    if not found:
        return {}, text
    return yaml.safe_load(found[1]) or {}, found[2]


def times(expr):
    """The cron lines of the catalog as the daily times of Smidvi, days 1 (Monday) to 7."""
    minute, hours, month_day, month, week = expr.split()
    assert month_day == month == "*", expr
    days = []
    if week != "*":
        for part in week.split(","):
            low, _, high = part.partition("-")
            days += [d or 7 for d in range(int(low), int(high or low) + 1)]
    every = []
    for part in hours.split(","):
        low, _, high = part.partition("-")
        every += range(int(low), int(high or low) + 1)
    # A routine for every hour of a working day would be ten of them, so take three.
    if len(every) > 3:
        every = [every[0], every[len(every) // 2], every[-1]]
    return [{"hour": h, "minute": int(minute), "days": days} for h in every]


def skill(folder):
    head, body = front((folder / "SKILL.md").read_text(encoding="utf-8"))
    for extra in sorted(p for p in folder.rglob("*") if p.is_file() and p.name != "SKILL.md"):
        assert not extra.is_symlink(), extra
        name = extra.relative_to(folder).as_posix()
        body += f"\n\n## File: {name}\n\n~~~~\n{extra.read_text(encoding='utf-8').rstrip()}\n~~~~"
    return {
        "name": folder.name,
        "description": " ".join(str(head.get("description", folder.name)).split())[:300],
        "body": body.strip(),
    }


def agent(folder):
    about = yaml.safe_load((folder / "distribution.yaml").read_text(encoding="utf-8"))
    shop = about["marketplace"]
    assert about["license"] == "MIT", folder
    routines = []
    jobs = folder / "cron" / "jobs.json"
    if jobs.exists():
        notes = {r["id"]: r.get("description", "") for r in shop.get("routines", [])}
        for job in json.loads(jobs.read_text(encoding="utf-8"))["jobs"]:
            at = times(job["schedule"]["expr"])
            for n, when in enumerate(at):
                name = job["name"] if len(at) == 1 else f"{job['name']} {n + 1}"
                routines.append({
                    "name": name[:80],
                    "description": notes.get(job["id"], ""),
                    "prompt": ROUTINE + job["prompt"],
                    **when,
                })
    color, accessory = LOOKS[folder.name]
    licence = folder / "LICENSE"
    return {
        "id": folder.name,
        "name": shop["title"],
        "category": shop["category"],
        "author": about["author"],
        "color": color,
        "accessory": accessory,
        "summary": about["description"],
        "job": shop.get("job", ""),
        "not_job": shop.get("not_my_job", ""),
        "limit": LIMITS.get(folder.name, ""),
        "starters": [s["prompt"] for s in shop.get("starters", [])],
        "needs": [c["name"] for c in about.get("connectors", [])],
        "instructions": (folder / "SOUL.md").read_text(encoding="utf-8").strip() + SMIDVI,
        "skills": [skill(p) for p in sorted((folder / "skills").iterdir()) if p.is_dir()],
        "routines": routines,
        "notice": licence.read_text(encoding="utf-8") if licence.exists() else "",
    }


def main():
    repo = Path(sys.argv[1]).resolve()
    head = subprocess.run(["git", "-C", str(repo), "rev-parse", "HEAD"],
                          capture_output=True, text=True, check=True).stdout.strip()
    assert head == COMMIT, f"check out {COMMIT} first, this is {head}"
    catalog = repo / "agent-catalog" / "bundled"
    library = {
        "source": "https://github.com/NousResearch/hermes-agent/tree/" + COMMIT + "/agent-catalog",
        "license": (repo / "LICENSE").read_text(encoding="utf-8"),
        "agents": [agent(p) for p in sorted(catalog.iterdir()) if p.is_dir()],
    }
    out = Path(__file__).resolve().parent.parent / "web" / "static" / "agent-library.json"
    out.write_text(json.dumps(library, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(len(library["agents"]), "agents,", out.stat().st_size, "bytes")


main()
