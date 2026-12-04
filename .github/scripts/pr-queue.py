"""WoggleSL review queue: run pull request reviews from the "PR review queue" board
(org project 4) or from PR comments.

Board columns:
  Waiting for review  new PRs, and PRs with new commits after changes were requested
  Approve             review the checks, approve, then squash-merge once they pass
  Deny                request changes, using the mover's latest PR comment as the reason
  Waiting on author   changes requested; back to Waiting for review when new commits arrive
  Merged              merged PRs (closed and draft PRs are archived)

Comment commands (maintainers and above only):
  @wogglesl-review approve | deny <reason> | review | status | run     (@WoggleSL/review is the team mention that autocompletes; @WoggleSL works too)
  run processes every approved card on the board, not just this PR.

Usage:
  pr-queue.py               sync the board and act on moved cards
  pr-queue.py command       act on a PR comment (COMMENT_BODY, COMMENT_AUTHOR, PR_NUMBER, REPO_NAME)

Tokens: REVIEW_TOKEN (WoggleSL Review app) for reviews, comments and merges; GH_TOKEN for the
board. Without REVIEW_TOKEN, GH_TOKEN is used for everything.
"""
import json
import os
import re
import subprocess
import sys
import time

ORG = "WoggleSL"
PROJECT = int(os.environ.get("QUEUE_PROJECT", "4"))
REPOS = ["woggle", "woggle-scripts", "wogglesl" + ".github.io", ".github"]
WAITING, APPROVE, DENY, AUTHOR, MERGED = "Waiting for review", "Approve", "Deny", "Waiting on author", "Merged"
REVIEW_TOKEN = os.environ.get("REVIEW_TOKEN") or None
BOT = "WoggleSL Review"
PR_FIELDS = """id number title state isDraft reviewDecision mergeable mergeStateStatus headRefOid url baseRefName
  changedFiles additions deletions author{login} repository{name} commits_total: commits{totalCount}
  closingIssuesReferences(first:10){nodes{id number state}}
  labels(first:20){nodes{name}}
  commits(last:1){nodes{commit{statusCheckRollup{state contexts(first:50){nodes{
    ... on CheckRun{name conclusion status} ... on StatusContext{context state}}}}}}}
  latestReviews(last:10){nodes{state commit{oid}}}
  comments(last:20){nodes{author{login} body createdAt}}"""


def gql(query, check=True, token=None, **v):
    args = ["gh", "api", "graphql", "-f", f"query={query}"]
    for k, x in v.items():
        args += ["-F" if isinstance(x, int) else "-f", f"{k}={x}"]
    env = dict(os.environ, GH_TOKEN=token) if token else None
    r = subprocess.run(args, capture_output=True, text=True, env=env)
    data = json.loads(r.stdout or "{}")
    if check and (r.returncode or "errors" in data):
        raise RuntimeError(r.stderr or data.get("errors"))
    return data


def rest(path, token=None):
    env = dict(os.environ, GH_TOKEN=token) if token else None
    r = subprocess.run(["gh", "api", path], capture_output=True, text=True, env=env)
    return json.loads(r.stdout) if r.returncode == 0 else {}


def is_maintainer(repo, login):
    perm = rest(f"repos/{ORG}/{repo}/collaborators/{login}/permission", token=REVIEW_TOKEN)
    return perm.get("role_name") in ("admin", "maintain")


def comment(pr, body):
    gql('mutation($s:ID!,$b:String!){addComment(input:{subjectId:$s,body:$b}){clientMutationId}}',
        token=REVIEW_TOKEN, s=pr["id"], b=body)


def review(pr, event, body):
    r = gql('mutation($i:ID!,$c:GitObjectID!,$e:PullRequestReviewEvent!,$b:String!){addPullRequestReview(input:'
            '{pullRequestId:$i,commitOID:$c,event:$e,body:$b}){pullRequestReview{state}}}',
            check=False, token=REVIEW_TOKEN, i=pr["id"], c=pr["headRefOid"], e=event, b=body)
    return r["errors"][0].get("message", "unknown error") if "errors" in r else None


_required = {}


def required_checks(repo):
    """Status checks the repository's rules require on its default branch (empty: none set)."""
    if repo not in _required:
        rules = rest(f"repos/{ORG}/{repo}/rules/branches/main", token=REVIEW_TOKEN) or []
        _required[repo] = {c["context"] for r in rules if r.get("type") == "required_status_checks"
                           for c in r["parameters"]["required_status_checks"]}
    return _required[repo]


def _results(pr):
    roll = ((pr["commits"]["nodes"] or [{}])[0].get("commit") or {}).get("statusCheckRollup") or {}
    for c in (roll.get("contexts") or {}).get("nodes", []):
        name = c.get("name") or c.get("context") or "check"
        result = c.get("conclusion") or c.get("state")
        if c.get("status") not in (None, "COMPLETED") or result in ("PENDING", "EXPECTED", None):
            yield name, "pending"
        elif result in ("SUCCESS", "NEUTRAL", "SKIPPED"):
            yield name, "passed"
        else:
            yield name, "failed"


def checks(pr):
    """Return (overall, passed, failed, pending). Only required checks decide the overall result;
    repositories without required checks use every build-like check (housekeeping jobs ignored)."""
    required = required_checks(pr["repository"]["name"])
    housekeeping = {"dispatch", "sync", "order", "command", "stats"}
    passed, failed, pending = [], [], []
    for name, state in _results(pr):
        counts = name in required if required else name not in housekeeping
        if counts:
            {"passed": passed, "failed": failed, "pending": pending}[state].append(name)
    for name in required - {n for n, _ in _results(pr)}:
        pending.append(name)  # required but not reported yet
    overall = "FAILURE" if failed else "PENDING" if pending else "SUCCESS"
    return overall, passed, failed, pending


def check_list(pr):
    overall, passed, failed, pending = checks(pr)
    decisive = set(passed) | set(failed) | set(pending)
    icon = {"passed": "✅", "failed": "❌", "pending": "⏳"}
    lines = [f"- {icon['passed']} {n}" for n in passed] + [f"- {icon['failed']} {n}" for n in failed] + \
            [f"- {icon['pending']} {n}" for n in pending]
    other = [f"- {icon[s]} {n} (not required)" for n, s in _results(pr) if n not in decisive]
    return overall, ("\n".join(lines + other) or "- no checks configured")


def signature(actor, via):
    who = f"@{actor}" if actor else "a maintainer"
    return f"\n\n<sub>{BOT} · requested by {who} from {via}</sub>"


def board_mover(value):
    """Who put the card in its current column, when GitHub lets us know.

    The API only records who first set a card's Status, not who changed it last. That is only
    the mover when the value was never changed since, and only if it was a person. Otherwise
    return None: the board is private to maintainers, so any move there is a maintainer's."""
    login = (value.get("creator") or {}).get("login", "")
    fresh = value.get("createdAt") and value.get("createdAt") == value.get("updatedAt")
    if not fresh or not login or login.endswith("[bot]") or login.startswith("github-"):
        return None
    return login


def fetch_pr(repo, number):
    """Fetch a PR, waiting until GitHub has worked out whether it merges cleanly into main."""
    import time
    for _ in range(10):
        pr = gql("query($r:String!,$n:Int!){repository(owner:\"%s\",name:$r){pullRequest(number:$n){%s}}}" % (ORG, PR_FIELDS),
                 r=repo, n=number)["data"]["repository"]["pullRequest"]
        if pr["mergeable"] != "UNKNOWN":
            return pr
        time.sleep(3)
    return pr


def summary(pr, listing):
    return (f"**Checks**\n{listing}\n\n"
            f"**Change**: {pr['changedFiles']} files, +{pr['additions']} / -{pr['deletions']}, "
            f"{pr['commits_total']['totalCount']} commit(s) by @{(pr['author'] or {}).get('login', 'unknown')}\n"
            f"**Merges into**: `{pr['baseRefName']}` without conflicts")


def do_approve(pr, actor, via, after=None):
    """Check CI and conflicts against the current main, approve, then squash-merge.
    Returns the board status to use. `after` names the PR merged just before this one."""
    pr = fetch_pr(pr["repository"]["name"], pr["number"])
    if pr["state"] == "MERGED":
        return MERGED
    if pr["state"] != "OPEN":
        return WAITING
    overall, listing = check_list(pr)
    base = pr["baseRefName"]
    if pr["mergeable"] == "CONFLICTING":
        why = f"it conflicts with `{base}`" + (f" since {after} was merged" if after else "")
        msg = f"Not approved: {why}. Merge or rebase on the latest `{base}` and push; it comes back to the queue by itself."
        if review(pr, "REQUEST_CHANGES", msg + signature(actor, via)):
            comment(pr, msg + signature(actor, via))
        return AUTHOR
    if overall == "FAILURE":
        msg = f"Not approved: some checks failed.\n\n{listing}\n\nPush a fix and it comes back to the queue by itself."
        if review(pr, "REQUEST_CHANGES", msg + signature(actor, via)):
            comment(pr, msg + signature(actor, via))
        return AUTHOR
    if overall == "PENDING":
        comment(pr, f"Queued for approval, waiting for the checks:\n\n{listing}" + signature(actor, via))
        return APPROVE
    if pr["reviewDecision"] != "APPROVED":
        err = review(pr, "APPROVE", f"Approved by {f'@{actor}' if actor else 'a maintainer on the review board'}.\n\n{summary(pr, listing)}" + signature(actor, via))
        if err:
            comment(pr, f"Couldn't submit the approval: {err}" + signature(actor, via))
            return WAITING
    r = gql('mutation($i:ID!){mergePullRequest(input:{pullRequestId:$i,mergeMethod:SQUASH}){pullRequest{mergeCommit{oid}}}}',
            check=False, token=REVIEW_TOKEN, i=pr["id"])
    if "errors" in r:
        # A comment command and the board sync can reach the same PR at once. The other run's
        # merge can still be "in progress" here, so give it up to 30 seconds to land.
        for wait in (0, 5, 10, 15):
            time.sleep(wait)
            if fetch_pr(pr["repository"]["name"], pr["number"])["state"] == "MERGED":
                return MERGED  # another run merged it a moment ago
        comment(pr, f"Approved, but merging failed: {r['errors'][0].get('message', 'unknown error')}" + signature(actor, via))
        return AUTHOR
    oid = (((r.get("data") or {}).get("mergePullRequest") or {}).get("pullRequest") or {}).get("mergeCommit") or {}
    close_linked(pr)
    comment(pr, f"Squash-merged into `{base}`" + (f" as {oid['oid'][:7]}" if oid.get("oid") else "") + "." + signature(actor, via))
    return MERGED


def close_linked(pr):
    """Close the issues the PR says it closes. GitHub does not do this itself when an app merges."""
    for issue in pr["closingIssuesReferences"]["nodes"]:
        if issue["state"] != "OPEN":
            continue
        for token in (REVIEW_TOKEN, None):
            r = gql('mutation($i:ID!){closeIssue(input:{issueId:$i,stateReason:COMPLETED}){issue{state}}}',
                    check=False, token=token, i=issue["id"])
            if "errors" not in r:
                gql('mutation($i:ID!,$b:String!){addComment(input:{subjectId:$i,body:$b}){clientMutationId}}',
                    check=False, token=token, i=issue["id"], b=f"Fixed in #{pr['number']}.")
                break


def do_deny(pr, actor, via, reason):
    body = "Changes requested." + (f"\n\n{reason}" if reason else " See the comments above.") + signature(actor, via)
    if review(pr, "REQUEST_CHANGES", body):
        comment(pr, body)
    return AUTHOR


# ---------------------------------------------------------------- board
def board():
    return gql("""query($n:Int!){organization(login:"%s"){projectV2(number:$n){id
      field(name:"Status"){... on ProjectV2SingleSelectField{id options{id name}}}
      items(first:100){nodes{id isArchived
        fieldValueByName(name:"Status"){... on ProjectV2ItemFieldSingleSelectValue{name createdAt updatedAt creator{login}}}
        content{... on PullRequest{%s}}}}}}}""" % (ORG, PR_FIELDS), n=PROJECT)["data"]["organization"]["projectV2"]


LABEL = "In-Review"

HELP = """@{actor} here's what WoggleSL Review can do. Mention `@WoggleSL/review` (or `@wogglesl-review`) at the start of a comment on a pull request, followed by a command:

| Command | What it does | Who |
|---|---|---|
| `help` | Shows this list | anyone |
| `review` (or `status`, `checks`, or just the mention) | Lists every check with ✅ ❌ ⏳, which ones are required, and whether the PR conflicts with `main` | maintainers |
| `approve` | Checks CI and conflicts, approves on your behalf and squash-merges. If checks are still running it waits and merges when the required ones pass; on a conflict or failing check it requests changes instead | maintainers |
| `deny <reason>` | Requests changes with your reason and moves the card to *Waiting on author* | maintainers |
| `run` | Runs the whole review queue now: every card in *Approve* is merged one at a time, each rechecked against the `main` the previous merge left | maintainers |

**On the board** ([PR review queue](https://github.com/orgs/WoggleSL/projects/4)) the same works by dragging cards:
- *Approve* → same as `approve`
- *Deny* → same as `deny`, using your latest comment on the PR as the reason
- *Waiting on author* → the PR comes back to *Waiting for review* by itself when the author pushes

The bot also closes the issues a merged PR says it `Closes`, keeps the `In-Review` label in step with the board, and runs after every build and every few minutes."""


def sync_label(pr, status):
    """Keep the In-Review label in step with the board: on while the PR is open and waiting
    for review or approval, off once it is merged, closed or back with its author."""
    if "labels" not in pr:
        return
    want = pr.get("state") == "OPEN" and status in (WAITING, APPROVE)
    has = any(l["name"] == LABEL for l in pr["labels"]["nodes"])
    if want == has:
        return
    path = f"repos/{ORG}/{pr['repository']['name']}/issues/{pr['number']}/labels"
    args = ["-X", "POST", path, "-f", f"labels[]={LABEL}"] if want else ["-X", "DELETE", f"{path}/{LABEL}"]
    for token in (REVIEW_TOKEN, None):
        env = dict(os.environ, GH_TOKEN=token) if token else None
        if subprocess.run(["gh", "api", *args], capture_output=True, env=env).returncode == 0:
            others = [l for l in pr["labels"]["nodes"] if l["name"] != LABEL]
            pr["labels"]["nodes"] = others + ([{"name": LABEL}] if want else [])
            break


def set_status(p, item_id, name, pr=None):
    gql('mutation($p:ID!,$i:ID!,$f:ID!,$o:String!){updateProjectV2ItemFieldValue(input:{projectId:$p,itemId:$i,fieldId:$f,'
        'value:{singleSelectOptionId:$o}}){clientMutationId}}', p=p["id"], i=item_id, f=p["field"]["id"],
        o=next(o["id"] for o in p["field"]["options"] if o["name"] == name))
    if pr is not None:
        sync_label(pr, name)


def sync():
    p = board()
    items = {i["content"]["id"]: i for i in p["items"]["nodes"] if i["content"]}
    train = []
    for item in items.values():
        pr = item["content"]
        sv = item["fieldValueByName"] or {}
        status, moved_at = sv.get("name"), sv.get("updatedAt", "")
        mover = board_mover(sv)
        name = f"{pr['repository']['name']}#{pr['number']}"
        if pr["state"] == "MERGED":
            if status != MERGED:
                set_status(p, item["id"], MERGED, pr)
            else:
                sync_label(pr, MERGED)
            continue
        if pr["state"] == "CLOSED" or pr["isDraft"]:
            sync_label(pr, None)
            if not item["isArchived"]:
                gql('mutation($p:ID!,$i:ID!){archiveProjectV2Item(input:{projectId:$p,itemId:$i}){item{id}}}', p=p["id"], i=item["id"])
            continue
        asked = [r["commit"]["oid"] for r in pr["latestReviews"]["nodes"] if r["state"] == "CHANGES_REQUESTED" and r["commit"]]
        sync_label(pr, status or WAITING)
        if status is None:
            set_status(p, item["id"], WAITING, pr)
        elif status in (APPROVE, DENY):
            if not REVIEW_TOKEN:
                print(name, status, "left for the review app (no REVIEW_TOKEN here)")
                continue
            if mover and not is_maintainer(pr["repository"]["name"], mover):
                comment(pr, f"WoggleSL review is only for maintainers and above. (@{mover} moved this card.)")
                set_status(p, item["id"], WAITING, pr)
                continue
            if status == DENY:
                reason = next((c["body"] for c in reversed(pr["comments"]["nodes"])
                               if c["createdAt"] >= moved_at[:10] and (
                                   (c["author"] or {}).get("login") == mover if mover else
                                   is_maintainer(pr["repository"]["name"], (c["author"] or {}).get("login", "")))), "")
                new = do_deny(pr, mover, "the review board", reason)
            else:
                train.append((moved_at, item, pr, mover))
                continue
            if new != status:
                set_status(p, item["id"], new, pr)
            print(name, status, "->", new)
        elif status == AUTHOR and asked and pr["headRefOid"] not in asked:
            set_status(p, item["id"], WAITING, pr)
        elif status == WAITING and pr["headRefOid"] in asked:
            set_status(p, item["id"], AUTHOR, pr)
    # Merge train: approved cards in the order they were moved, each checked against the
    # main left by the merge before it. Cards still waiting for checks are left alone.
    last = {}
    for _, item, pr, mover in sorted(train, key=lambda x: x[0]):
        repo = pr["repository"]["name"]
        if checks(pr)[0] == "PENDING" and any(
                (c["author"] or {}).get("login", "").startswith("wogglesl-review") and c["body"].startswith("Queued for approval")
                for c in pr["comments"]["nodes"][-3:]):
            continue
        new = do_approve(pr, mover, "the review board", after=last.get(repo))
        if new != APPROVE:
            set_status(p, item["id"], new, pr)
        if new == MERGED:
            last[repo] = f"#{pr['number']}"
        if new != APPROVE:
            print(f"{repo}#{pr['number']}: {'merged' if new == MERGED else 'sent back to the author' if new == AUTHOR else new} -> done")
    for repo in REPOS:
        prs = gql("""query($r:String!){repository(owner:"%s",name:$r){pullRequests(states:OPEN,first:100){nodes{id number isDraft}}}}"""
                  % ORG, r=repo)["data"]["repository"]["pullRequests"]["nodes"]
        for pr in prs:
            if not pr["isDraft"] and pr["id"] not in items:
                item_id = gql('mutation($p:ID!,$c:ID!){addProjectV2ItemById(input:{projectId:$p,contentId:$c}){item{id}}}',
                              p=p["id"], c=pr["id"])["data"]["addProjectV2ItemById"]["item"]["id"]
                set_status(p, item_id, WAITING)
                print("added", repo, pr["number"])


# ---------------------------------------------------------------- comments
def command():
    body, actor = os.environ["COMMENT_BODY"], os.environ["COMMENT_AUTHOR"]
    repo, number = os.environ["REPO_NAME"], int(os.environ["PR_NUMBER"])
    m = re.search(r"@(?:wogglesl/review|wogglesl-review|wogglesl)\b[\s:,]*(\w+)?(.*)", body, re.I | re.S)
    if not m:
        return
    verb, rest_text = (m.group(1) or "review").lower(), (m.group(2) or "").strip()
    pr = gql("query($r:String!,$n:Int!){repository(owner:\"%s\",name:$r){pullRequest(number:$n){%s}}}" % (ORG, PR_FIELDS),
             r=repo, n=number)["data"]["repository"]["pullRequest"]
    if verb in ("help", "commands"):
        comment(pr, HELP.format(actor=actor) + signature(actor, "a comment"))
        return
    if not is_maintainer(repo, actor):
        comment(pr, f"@{actor} WoggleSL review is only for maintainers and above. Comment `@WoggleSL/review help` to see the commands.")
        return
    via = "a comment"
    if verb in ("run", "sync", "all"):
        import io
        from contextlib import redirect_stdout
        out = io.StringIO()
        with redirect_stdout(out):
            sync()
        done = "\n".join(f"- {l.removesuffix(' -> done')}" for l in out.getvalue().splitlines() if l.endswith("-> done")) or "- nothing to do: no approved PRs were waiting"
        comment(pr, f"Ran the review queue for every approved PR:\n\n{done}" + signature(actor, via))
        return
    if verb == "approve":
        new = do_approve(pr, actor, via)
    elif verb == "deny":
        new = do_deny(pr, actor, via, rest_text)
    elif verb in ("review", "status", "check", "checks"):
        overall, listing = check_list(pr)
        state = {"SUCCESS": "All checks passed.", "FAILURE": "Some checks failed.", "PENDING": "Checks are still running."}[overall]
        merge = {"MERGEABLE": "No conflicts with main.", "CONFLICTING": "Has conflicts with main."}.get(pr["mergeable"], "")
        comment(pr, f"{state} {merge}\n\n{listing}" + signature(actor, via))
        return
    else:
        comment(pr, f"@{actor} I don't know `{verb}`. Comment `@WoggleSL/review help` for the list of commands." + signature(actor, via))
        return
    # Keep the board in step
    p = board()
    item = next((i for i in p["items"]["nodes"] if i["content"] and i["content"]["id"] == pr["id"]), None)
    if item:
        set_status(p, item["id"], new, pr)
    else:
        sync_label(pr, new)


if __name__ == "__main__":
    command() if sys.argv[1:] == ["command"] else sync()
