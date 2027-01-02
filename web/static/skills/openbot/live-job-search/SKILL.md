---
name: live-job-search
description: "Discover, live-verify, deduplicate, score, and track open job listings directly from employer career pages, native ATS boards, and the optional Tsenta/openjobs.sh Jobs Database (search-only) using local search, scraping, browser fallback, and shared database tracking. Use when searching for live roles, matching a candidate profile or resume against current openings, checking whether saved listings are still open, or running recurring job radar checks."
---

# Live Job Search

Find real, currently open roles straight from employers and Applicant Tracking Systems (ATS), verify each listing live before showing it, match honestly against the user's profile or resume, and track status across runs without duplicates.

Read [references/ats-and-scoring.md](references/ats-and-scoring.md) before running discovery queries, verifying open status, scoring candidates, or creating the shared tracker table.

## Core principles

1. **Direct at the source (ATS-first):** Prefer employer career pages and native ATS job boards over stale third-party aggregators. Every recommended role must link directly to the employer or its official ATS posting.
2. **Live verification before recommendation:** Never recommend a listing from a search snippet or job index alone. Fetch the actual posting URL and confirm the role is still accepting applications.
3. **Local free tools first:** Use local search, direct public ATS JSON boards (`scripts/job_search_sources.py board`), local scraping, and local headless browser tools by default. Only use external job indexes or paid endpoints (such as Tsenta/openjobs.sh catalog search or Monid) within the user's approved budget or free allowance.
4. **Search-only by default (no auto-apply):** Never submit applications automatically through Tsenta/openjobs.sh or any auto-apply API unless the user explicitly approves a specific submission. The bundled helper script is strictly read-only.
5. **Honest, evidence-based matching:** Separate strong fit from stretch fit and real blockers. Never inflate match scores or invent missing salary, location, or remote-work facts.
6. **Persistent deduplicated tracking:** Store verified roles and status changes in the person's tables so repeat runs highlight only genuinely new openings, status changes, or newly closed listings.

## Workflow

### 1. Load candidate profile and search scope

- Check the current chat, workspace profile files, attached resumes, and channel or agent memories for the candidate's background, target tracks, languages, location, work authorization, remote/hybrid rules, salary floor, and excluded companies.
- If a critical constraint is missing (such as target role direction or allowed locations), make a sensible broad assumption only when asked for an exploratory scan, and note what was assumed. Ask concise clarifying questions only when the missing detail changes the whole search.

### 2. Discover candidate URLs

- **Direct ATS boards (free, no API key):** When targeting known companies on Greenhouse, Lever, or Ashby, query their public JSON board directly with:
  `python3 scripts/job_search_sources.py board --source <greenhouse|lever|ashby> --board <company-slug> [--q "<keywords>"] [--location "<place>"]`
- **Local web search:** Use local search (`searxng_search`, `searcharvester_search`, or `firecrawl_search`) with targeted ATS queries (see [references/ats-and-scoring.md](references/ats-and-scoring.md)) and `firecrawl_map` on specific company career domains.
- **Tsenta / openjobs.sh Jobs Database (search-only, optional):** If `TSENTA_PARTNER_KEY` is saved as a secret, use `scripts/job_search_sources.py tsenta-usage` first to check remaining free searches (100 free searches per org, up to 50 jobs per search), then run `scripts/job_search_sources.py tsenta-search` with focused filters (`--q`, `--country`, `--workplace-type`, `--posted-within-days`, `--limit 25` to `50`). Always stay within the free allowance unless the user explicitly approves paid credit usage ($5 per 1,000 jobs). Never call Tsenta application endpoints.
- **Other external indexes:** Only use Firecrawl Alexandria / Hirebase Cloud or paid Monid endpoints if the user explicitly approves or has configured them.

### 3. Verify live status and extract clean fields

- Scrape each candidate URL with `firecrawl_scrape` (or `searcharvester_extract`).
- If a career portal relies heavily on client-side JavaScript or returns an empty shell, fall back to the local browser (`camofox` or its own browser) to read the rendered posting.
- If a site presents a CAPTCHA or anti-bot wall, stop on that URL, mark it as unverified/blocked, and do not bypass it.
- Check live status signals (see [references/ats-and-scoring.md](references/ats-and-scoring.md)). Drop closed, expired, 404, or filled listings immediately (and mark them `closed` if already tracked).
- Extract: exact job title, company, canonical apply URL, location(s), work mode (`remote`, `hybrid`, `onsite`, or `unspecified`), posted/updated date (only if shown), salary range (only if shown; discard junk numbers), language requirements, and core must-have requirements.

### 4. Deduplicate and persist

- Normalize URLs (strip tracking parameters like `utm_*`, `gh_src`, `lever-source`, `ref`) and fold duplicate postings of the same role at the same company across multiple locations or boards into one record.
- Check `list_tables` first. Reuse the existing `job_listings` table if present, or create it using the schema in [references/ats-and-scoring.md](references/ats-and-scoring.md).
- Upsert records with `INSERT ... ON CONFLICT DO UPDATE` so existing user statuses (`applied`, `interviewing`, `dismissed`, `rejected`) are never overwritten by a new scan.
- Speak about the tracked roles in plain language; do not expose SQL, table names, or internal keys unless asked.

### 5. Score honestly against the profile

- Score each verified open role from 0 to 100 using the rubric in [references/ats-and-scoring.md](references/ats-and-scoring.md).
- For every shortlisted role, state:
  - What aligns strongly (specific overlap with experience, tools, or languages).
  - Key gaps, stretch requirements, or unknowns (for example missing salary, unclear timezone/residency restriction, or required sales quota).
  - Which existing CV variant (if the user keeps multiple) is the best starting point.

### 6. Present a clean action shortlist

- Lead with a 1-sentence summary of how many listings were scanned, verified live, newly added, or closed since the last check.
- Present the top matches as a scannable list or compact table with: **Role & company**, **Location / work mode**, **Pay (if listed)**, **Score**, **Why it fits / watch-out**, and a **direct clickable apply link**.
- Clearly separate strong matches from stretch ideas, and briefly mention any blocked or unverified sites.
- Offer logical next steps only when useful (tailoring a CV/cover letter for a specific role, re-checking saved links, or setting up a recurring radar routine). Never submit an application or message a recruiter without explicit user approval.

## Verification checklist

Before finishing a job search run, confirm:
- Every recommended role was fetched live and showed an active apply path or open status.
- Every link points to the employer or official ATS posting (not a dead redirect or stale aggregator snippet).
- No duplicates were introduced in the shortlist or tracker.
- Unlisted fields (salary, posting date, remote eligibility) are marked as not stated rather than guessed.
- Existing user statuses in the tracker were preserved.


## Files of this skill

When a step names one of these files, write it to that path first, in a folder of your own.

### `references/ats-and-scoring.md`

~~~~~markdown
# ATS Sources, Verification, Scoring, and Storage Reference

## 1. High-signal ATS domains and discovery patterns

Target official ATS domains directly to bypass stale aggregators and reach employer application forms.

### Common global & European ATS hosts
- Greenhouse: `site:boards.greenhouse.io` or `site:job-boards.greenhouse.io`
- Lever: `site:jobs.lever.co`
- Ashby: `site:jobs.ashbyhq.com`
- Workable: `site:apply.workable.com`
- Recruitee: `site:recruitee.com`
- SmartRecruiters: `site:jobs.smartrecruiters.com`
- Teamtailor: `site:teamtailor.com`
- Workday: `site:myworkdayjobs.com`
- BambooHR: `site:bamboohr.com/careers`
- Rippling: `site:ats.rippling.com`
- Personio: `site:jobs.personio.de` or `site:jobs.personio.com`
- Pinpoint: `site:pinpointhq.com`
- Homerun: `site:homerun.co`

### Direct public ATS board lookups (free, no key)
Use the bundled helper script `scripts/job_search_sources.py` to query public JSON endpoints directly without an account:
- Greenhouse: `python3 scripts/job_search_sources.py board --source greenhouse --board <slug> --q "<query>" --location "<location>"`
- Lever: `python3 scripts/job_search_sources.py board --source lever --board <slug> --q "<query>" --location "<location>"`
- Ashby: `python3 scripts/job_search_sources.py board --source ashby --board <slug> --q "<query>" --location "<location>"`

### Query construction tips
- Combine 2 to 4 ATS domains per search query with role keywords and region/language terms, for example:
  - `(site:boards.greenhouse.io OR site:jobs.ashbyhq.com OR site:jobs.lever.co) ("Customer Success" OR "Community Lead") ("Ireland" OR "EMEA" OR "Remote")`
  - `(site:apply.workable.com OR site:recruitee.com OR site:jobs.smartrecruiters.com) ("Technical Support" OR "Product Support") ("Dutch" OR "Ireland")`
- For specific target companies, map their careers URL with `firecrawl_map` using `search: "careers"` or a role keyword, then scrape only matching job URLs.
- Keep queries focused and avoid overloading a single search string with too many OR clauses, because some local search engines truncate long queries.

## 2. Live open-status verification

Treat a posting as **open** only when the live fetched page shows clear active signals:
- Active "Apply", "Apply for this job", or embedded application form.
- Full job description with HTTP 200 and no closure notice.

Treat a posting as **closed** when the live page shows:
- HTTP 404 or 410, or redirect to a generic `/careers` landing page without the specific role.
- Explicit text such as "This job is no longer available", "Position filled", "Applications closed", "No longer accepting applications", or "Expired".

Treat a posting as **unverified** when:
- A CAPTCHA, login wall, or hard anti-bot block prevents reading the page. Do not bypass it; report it honestly.

### Freshness hygiene
- Record `posted_at` only when a clear date appears on the posting or structured metadata. Otherwise leave it null and note "date not stated".
- When re-checking tracked `new` or `shortlisted` roles, fetch their canonical URL again and set `status = 'closed'` if the role is gone.

## 3. URL normalization and deduplication

Before saving or presenting results:
1. Strip tracking query parameters (`utm_*`, `gh_src`, `gh_jid` only if duplicated, `lever-source`, `ref`, `source`, `trk`, `fbclid`, `gclid`). Keep required job ID query params (such as `gh_jid` on embedded Greenhouse pages when it identifies the role).
2. Normalize trailing slashes and lowercase the host.
3. Build a secondary deduplication key from `lowercase(company) + "::" + lowercase(normalized_title)` to catch the same role listed across two portals or multiple city pages. When one company lists the same role in multiple locations, fold them into one entry and list all locations together.
4. Reject obviously invalid salary numbers (such as `0`, `1`, or placeholder values) and store salary only when clearly stated as compensation.

## 4. Honest 0 to 100 matching rubric

Score every verified open listing transparently against the candidate profile:
- **Role & day-to-day scope (0 to 35):** Core responsibilities match real proven experience.
- **Skills, tools & language fit (0 to 25):** Overlap with technical tools, domain knowledge, and required languages (plus bonus when rare language pairs like native Dutch + fluent English are requested).
- **Location, remote & eligibility fit (0 to 20):** Matches country/city, remote/hybrid expectations, timezone, and work authorization.
- **Seniority, growth & motivation fit (0 to 10):** Realistic step forward without severe overqualification or missing hard prerequisites.
- **Cleanliness & signal quality (0 to 10):** Clear role definition, direct employer posting, transparent pay or team context, no red-flag mismatches (for example heavy cold-calling quota when candidate is non-sales).

### Band interpretation
- **80 to 100 (Strong match):** High overlap, worth prioritizing immediately.
- **65 to 79 (Good / solid stretch):** Realistic opportunity with 1 or 2 addressable gaps.
- **50 to 64 (Exploratory stretch):** Interesting company or adjacent track, mention only if requested or when shortlist is small.
- **Below 50:** Skip from the shortlist (optionally record as `dismissed` if relevant to avoid re-evaluating).

## 5. Table schema

Check `list_tables` first. If `job_listings` does not exist yet, create it once with `create_table`, with the fields below, and keep rows with `query_rows` and `write_rows`. The SQL shows the fields and the rules, for wherever you keep them:

```sql
CREATE TABLE IF NOT EXISTS job_listings (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  canonical_url TEXT NOT NULL UNIQUE,
  dedupe_key TEXT NOT NULL,
  company TEXT NOT NULL,
  title TEXT NOT NULL,
  track TEXT,
  ats_source TEXT,
  locations TEXT,
  work_mode TEXT,
  salary_text TEXT,
  languages TEXT,
  posted_at TEXT,
  first_seen_at TEXT NOT NULL,
  last_verified_at TEXT NOT NULL,
  is_open INTEGER NOT NULL DEFAULT 1,
  match_score INTEGER,
  fit_summary TEXT,
  gaps_summary TEXT,
  recommended_cv TEXT,
  status TEXT NOT NULL DEFAULT 'new',
  notes TEXT
)
```

### Safe upsert rule
When saving or refreshing listings, preserve user-managed statuses (`shortlisted`, `applied`, `interviewing`, `rejected`, `dismissed`):

```sql
INSERT INTO job_listings (
  canonical_url, dedupe_key, company, title, track, ats_source, locations,
  work_mode, salary_text, languages, posted_at, first_seen_at,
  last_verified_at, is_open, match_score, fit_summary, gaps_summary,
  recommended_cv, status, notes
) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
ON CONFLICT(canonical_url) DO UPDATE SET
  locations = excluded.locations,
  work_mode = excluded.work_mode,
  salary_text = COALESCE(excluded.salary_text, job_listings.salary_text),
  posted_at = COALESCE(excluded.posted_at, job_listings.posted_at),
  last_verified_at = excluded.last_verified_at,
  is_open = excluded.is_open,
  match_score = COALESCE(excluded.match_score, job_listings.match_score),
  fit_summary = COALESCE(excluded.fit_summary, job_listings.fit_summary),
  gaps_summary = COALESCE(excluded.gaps_summary, job_listings.gaps_summary),
  recommended_cv = COALESCE(excluded.recommended_cv, job_listings.recommended_cv),
  status = CASE
    WHEN excluded.is_open = 0 AND job_listings.status IN ('new', 'shortlisted') THEN 'closed'
    ELSE job_listings.status
  END
```

## 6. Optional external sources (search-only)

- **Tsenta / openjobs.sh Jobs Database (search-only):**
  - Endpoints used by `scripts/job_search_sources.py` (strictly read-only, no auto-apply):
    - `GET /catalog/usage` (`tsenta-usage`): checks `enabled`, `plan`, `freeRemaining` (100 free searches per organization, up to 50 jobs per search), `remaining`, and `chargedCents`.
    - `GET /catalog/jobs` (`tsenta-search`): searches classified active listings across 100+ ATS platforms. Requires at least one of `q`, `roleFamily`, `jobType`, `state`, `city`, `companyName`, `companyDomain`, or `ats`. Useful filters: `country` (2-letter ISO code such as `IE`, `NL`, `GB`), `workplaceType` (`REMOTE`, `HYBRID`, `ONSITE`), `employmentType` (`FULL_TIME`, `PART_TIME`, `CONTRACT`), `postedWithinDays` (1 to 30, default 7), `sort` (`relevance` or `newest`), `limit` (1 to 50 to stay within free search size).
    - `GET /catalog/jobs/{listingId}` (`tsenta-job`): fetches stored description and metadata for one listing.
  - Key handling: the script reads `TSENTA_PARTNER_KEY` from the environment, or from a file with `--key-file <path>` (never print or echo the key). Keys starting with `sk_live_` use `https://api.tsenta.com/api/v1/partner`; keys starting with `sk_test_` use `https://api-staging.autojobs.me/api/v1/partner`.
  - Cost guard: always check `tsenta-usage` before broad scans and stop before spending paid credit ($5 per 1,000 jobs after the 100 free searches) unless the user explicitly approves.
  - Verification rule: still verify every shortlisted URL live on the employer's ATS before recommending it.
  - Prohibition: never call Tsenta application or auto-apply endpoints from this skill.
- **Monid (paid per call):** Only invoke after explicit user approval or when local free search cannot reach a required portal (for example `litescrape` `/workday/jobs` or `serpapi` `/google/jobs`). Always check price with `monid_discover` / `monid_inspect` first.
- **Firecrawl Alexandria / Hirebase Cloud:** If the user later connects a Firecrawl Cloud API key with Alexandria enabled, query Hirebase for broad discovery and salary benchmarks, then store and track results in the same `job_listings` schema.
~~~~~

### `scripts/job_search_sources.py`

~~~~~python
#!/usr/bin/env python3
"""Read-only job discovery helper for the Live Job Search skill.

Supports two search-only modes:
1. Direct free public ATS JSON boards (Greenhouse, Lever, Ashby) without any API key.
2. Optional Tsenta / openjobs.sh Jobs Database read-only catalog endpoints
   (GET /catalog/usage, GET /catalog/jobs, GET /catalog/jobs/{listingId}).

This script intentionally contains no application submission or auto-apply endpoints.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any

USER_AGENT = "LiveJobSearch/2.0"
TSENTA_LIVE_BASE = "https://api.tsenta.com/api/v1/partner"
TSENTA_SANDBOX_BASE = "https://api-staging.autojobs.me/api/v1/partner"


def http_get_json(url: str, headers: dict[str, str] | None = None, timeout: int = 25) -> Any:
    req_headers = {"User-Agent": USER_AGENT, "Accept": "application/json"}
    if headers:
        req_headers.update(headers)
    req = urllib.request.Request(url, headers=req_headers, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            return json.loads(raw)
    except urllib.error.HTTPError as exc:
        body = exc.read().decode("utf-8", errors="replace")
        try:
            err_payload = json.loads(body)
        except Exception:
            err_payload = body[:500]
        print(
            json.dumps(
                {
                    "error": True,
                    "status": exc.code,
                    "url": url,
                    "detail": err_payload,
                },
                indent=2,
            ),
            file=sys.stderr,
        )
        sys.exit(2)
    except urllib.error.URLError as exc:
        print(
            json.dumps({"error": True, "url": url, "detail": str(exc.reason)}, indent=2),
            file=sys.stderr,
        )
        sys.exit(2)


def matches_filters(text_fields: list[str], loc_fields: list[str], q: str | None, location: str | None) -> bool:
    if q:
        haystack = " ".join(f for f in text_fields if f).lower()
        terms = [t for t in q.lower().split() if t]
        if not all(term in haystack for term in terms):
            return False
    if location:
        loc_haystack = " ".join(f for f in loc_fields if f).lower()
        loc_terms = [t for t in location.lower().split() if t]
        if not all(term in loc_haystack for term in loc_terms):
            return False
    return True


def cmd_board(args: argparse.Namespace) -> None:
    slug = urllib.parse.quote(args.board.strip(), safe="")
    source = args.source.lower()
    results: list[dict[str, Any]] = []

    if source == "greenhouse":
        url = f"https://boards-api.greenhouse.io/v1/boards/{slug}/jobs"
        data = http_get_json(url)
        for job in data.get("jobs", []):
            title = job.get("title") or ""
            loc = (job.get("location") or {}).get("name") or ""
            depts = [d.get("name") or "" for d in job.get("departments", [])]
            if not matches_filters([title, *depts], [loc], args.q, args.location):
                continue
            results.append(
                {
                    "source": "greenhouse",
                    "board": args.board,
                    "id": str(job.get("id") or ""),
                    "title": title,
                    "location": loc,
                    "departments": [d for d in depts if d],
                    "updated_at": job.get("updated_at"),
                    "url": job.get("absolute_url"),
                }
            )

    elif source == "lever":
        url = f"https://api.lever.co/v0/postings/{slug}?mode=json"
        data = http_get_json(url)
        if not isinstance(data, list):
            data = []
        for job in data:
            title = job.get("text") or ""
            cats = job.get("categories") or {}
            loc = cats.get("location") or ""
            all_locs = cats.get("allLocations") or ([loc] if loc else [])
            team = cats.get("team") or ""
            dept = cats.get("department") or ""
            workplace = job.get("workplaceType") or ""
            if not matches_filters([title, team, dept], [*all_locs, workplace], args.q, args.location):
                continue
            results.append(
                {
                    "source": "lever",
                    "board": args.board,
                    "id": str(job.get("id") or ""),
                    "title": title,
                    "location": ", ".join(x for x in all_locs if x),
                    "workplace_type": workplace,
                    "team": team,
                    "department": dept,
                    "created_at": job.get("createdAt"),
                    "url": job.get("hostedUrl"),
                }
            )

    elif source == "ashby":
        url = f"https://api.ashbyhq.com/posting-api/job-board/{slug}"
        data = http_get_json(url)
        for job in data.get("jobs", []):
            title = job.get("title") or ""
            loc = job.get("location") or ""
            sec_locs = [
                (s.get("location") or "") if isinstance(s, dict) else str(s)
                for s in (job.get("secondaryLocations") or [])
            ]
            dept = job.get("department") or ""
            team = job.get("team") or ""
            workplace = job.get("workplaceType") or ("Remote" if job.get("isRemote") else "")
            if not matches_filters([title, dept, team], [loc, *sec_locs, workplace], args.q, args.location):
                continue
            results.append(
                {
                    "source": "ashby",
                    "board": args.board,
                    "id": str(job.get("id") or ""),
                    "title": title,
                    "location": ", ".join(dict.fromkeys(x for x in [loc, *sec_locs] if x)),
                    "workplace_type": workplace,
                    "employment_type": job.get("employmentType"),
                    "department": dept,
                    "published_at": job.get("publishedAt"),
                    "url": job.get("jobUrl") or job.get("applyUrl"),
                }
            )
    else:
        print(f"Unsupported board source: {source}", file=sys.stderr)
        sys.exit(1)

    total = len(results)
    if args.limit and args.limit > 0:
        results = results[: args.limit]

    print(
        json.dumps(
            {
                "source": source,
                "board": args.board,
                "query": args.q,
                "location_filter": args.location,
                "total_matching": total,
                "returned": len(results),
                "jobs": results,
            },
            indent=2,
        )
    )


def load_tsenta_key(key_file: str | None) -> tuple[str, str]:
    key = ""
    if key_file:
        p = Path(key_file)
        if not p.is_file():
            print(json.dumps({"error": True, "detail": f"Key file not found: {key_file}"}), file=sys.stderr)
            sys.exit(1)
        key = p.read_text(encoding="utf-8").strip()
    else:
        key = os.environ.get("TSENTA_PARTNER_KEY", "").strip()

    if not key:
        print(
            json.dumps(
                {
                    "error": True,
                    "detail": "Missing TSENTA_PARTNER_KEY. Save TSENTA_PARTNER_KEY as a secret and pass --key-file <path> or set TSENTA_PARTNER_KEY.",
                }
            ),
            file=sys.stderr,
        )
        sys.exit(1)

    base = TSENTA_SANDBOX_BASE if key.startswith("sk_test_") else TSENTA_LIVE_BASE
    return key, base


def cmd_tsenta_usage(args: argparse.Namespace) -> None:
    key, base = load_tsenta_key(args.key_file)
    data = http_get_json(f"{base}/catalog/usage", headers={"Authorization": f"Bearer {key}"})
    print(json.dumps({"environment": "sandbox" if base == TSENTA_SANDBOX_BASE else "live", "usage": data}, indent=2))


def cmd_tsenta_search(args: argparse.Namespace) -> None:
    key, base = load_tsenta_key(args.key_file)
    params: dict[str, str] = {}
    mapping = {
        "q": args.q,
        "sort": args.sort,
        "includeDescription": "true" if args.include_description else None,
        "roleFamily": args.role_family,
        "seniority": args.seniority,
        "jobType": args.job_type,
        "employmentType": args.employment_type,
        "country": args.country,
        "state": args.state,
        "city": args.city,
        "workplaceType": args.workplace_type,
        "postedWithinDays": str(args.posted_within_days) if args.posted_within_days is not None else None,
        "salaryMin": str(args.salary_min) if args.salary_min is not None else None,
        "salaryMax": str(args.salary_max) if args.salary_max is not None else None,
        "salaryCurrency": args.salary_currency,
        "salaryPeriod": args.salary_period,
        "sponsorship": args.sponsorship,
        "companyName": args.company_name,
        "companyDomain": args.company_domain,
        "ats": args.ats,
        "limit": str(min(max(args.limit, 1), 50)) if args.limit is not None else "25",
        "cursor": args.cursor,
    }
    for k, v in mapping.items():
        if v is not None and v != "":
            params[k] = v

    required_any = {"q", "roleFamily", "jobType", "state", "city", "companyName", "companyDomain", "ats"}
    if not any(k in params for k in required_any):
        print(
            json.dumps(
                {
                    "error": True,
                    "detail": "Tsenta /catalog/jobs requires at least one of: --q, --role-family, --job-type, --state, --city, --company-name, --company-domain, or --ats.",
                }
            ),
            file=sys.stderr,
        )
        sys.exit(1)

    query_str = urllib.parse.urlencode(params)
    url = f"{base}/catalog/jobs?{query_str}"
    data = http_get_json(url, headers={"Authorization": f"Bearer {key}"})

    jobs_out = []
    for j in data.get("jobs", []):
        jobs_out.append(
            {
                "listingId": j.get("listingId"),
                "title": j.get("title"),
                "companyName": j.get("companyName"),
                "companyDomain": j.get("companyDomain"),
                "locations": j.get("locations"),
                "countries": j.get("countries"),
                "workplaceType": j.get("workplaceType"),
                "employmentType": j.get("employmentType"),
                "jobType": j.get("jobType"),
                "roleFamily": j.get("roleFamily"),
                "salaryMin": j.get("salaryMin"),
                "salaryMax": j.get("salaryMax"),
                "salaryCurrency": j.get("salaryCurrency"),
                "salaryPeriod": j.get("salaryPeriod"),
                "postedAt": j.get("postedAt"),
                "ats": j.get("ats"),
                "url": j.get("url"),
                "otherListingsCount": len(j.get("otherListings") or []),
            }
        )

    print(
        json.dumps(
            {
                "environment": "sandbox" if base == TSENTA_SANDBOX_BASE else "live",
                "returned": len(jobs_out),
                "pagination": data.get("pagination"),
                "jobs": jobs_out,
            },
            indent=2,
        )
    )


def cmd_tsenta_job(args: argparse.Namespace) -> None:
    key, base = load_tsenta_key(args.key_file)
    listing_id = urllib.parse.quote(args.listing_id.strip(), safe="")
    data = http_get_json(f"{base}/catalog/jobs/{listing_id}", headers={"Authorization": f"Bearer {key}"})
    print(json.dumps(data, indent=2))


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Read-only job search helper (ATS public boards + optional Tsenta catalog search).")
    sub = parser.add_subparsers(dest="command", required=True)

    p_board = sub.add_parser("board", help="Search a public Greenhouse, Lever, or Ashby board directly (free, no key).")
    p_board.add_argument("--source", required=True, choices=["greenhouse", "lever", "ashby"])
    p_board.add_argument("--board", required=True, help="Company board slug (e.g. canonical, n8n, smartling, reddit).")
    p_board.add_argument("--q", help="Case-insensitive keyword filter matched against title and department.")
    p_board.add_argument("--location", help="Case-insensitive location/workplace filter.")
    p_board.add_argument("--limit", type=int, default=30, help="Max results to return (default: 30).")
    p_board.set_defaults(func=cmd_board)

    p_usage = sub.add_parser("tsenta-usage", help="Check Tsenta Jobs Database free searches and quota (read-only).")
    p_usage.add_argument("--key-file", help="Path to a file holding TSENTA_PARTNER_KEY.")
    p_usage.set_defaults(func=cmd_tsenta_usage)

    p_search = sub.add_parser("tsenta-search", help="Search Tsenta Jobs Database catalog (read-only, capped at 50/page).")
    p_search.add_argument("--key-file", help="Path to a file holding TSENTA_PARTNER_KEY.")
    p_search.add_argument("--q", help="Job title query (2 to 120 chars).")
    p_search.add_argument("--sort", choices=["relevance", "newest"])
    p_search.add_argument("--include-description", action="store_true")
    p_search.add_argument("--role-family")
    p_search.add_argument("--seniority")
    p_search.add_argument("--job-type", choices=["INTERNSHIP", "ENTRY_LEVEL", "MID_LEVEL", "EXPERIENCED"])
    p_search.add_argument("--employment-type", choices=["FULL_TIME", "PART_TIME", "CONTRACT"])
    p_search.add_argument("--country", help="2-letter ISO country code (e.g. IE, NL, GB).")
    p_search.add_argument("--state")
    p_search.add_argument("--city")
    p_search.add_argument("--workplace-type", choices=["REMOTE", "HYBRID", "ONSITE"])
    p_search.add_argument("--posted-within-days", type=int, default=7, help="1 to 30 (default: 7).")
    p_search.add_argument("--salary-min", type=float)
    p_search.add_argument("--salary-max", type=float)
    p_search.add_argument("--salary-currency", help="3-letter currency code (e.g. EUR, USD).")
    p_search.add_argument("--salary-period", choices=["hourly", "weekly", "monthly", "yearly"])
    p_search.add_argument("--sponsorship", choices=["SPONSORS", "NO_SPONSORSHIP", "CASE_BY_CASE", "UNKNOWN"])
    p_search.add_argument("--company-name")
    p_search.add_argument("--company-domain")
    p_search.add_argument("--ats")
    p_search.add_argument("--limit", type=int, default=25, help="1 to 50 (default: 25, stays within free search size).")
    p_search.add_argument("--cursor")
    p_search.set_defaults(func=cmd_tsenta_search)

    p_job = sub.add_parser("tsenta-job", help="Fetch stored detail for one Tsenta catalog listingId (read-only).")
    p_job.add_argument("--key-file", help="Path to a file holding TSENTA_PARTNER_KEY.")
    p_job.add_argument("--listing-id", required=True)
    p_job.set_defaults(func=cmd_tsenta_job)

    return parser


def main() -> None:
    parser = build_parser()
    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
~~~~~
