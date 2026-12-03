"""WoggleSL review queue: run pull request reviews from the "PR review queue" board
(org project 4) or from PR comments.

Board columns:
  Waiting for review  new PRs, and PRs with new commits after changes were requested
  Approve             review the checks, approve, then squash-merge once they pass
  Deny                request changes, using the mover's latest PR comment as the reason
  Waiting on author   changes requested; back to Waiting for review when new commits arrive
  Merged              merged PRs (closed and draft PRs are archived)

Comment commands (maintainers and above only):
  @wogglesl-review approve | deny <reason> | review | status     (@WoggleSL works too)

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

ORG = "WoggleSL"
PROJECT = int(os.environ.get("QUEUE_PROJECT", "4"))
REPOS = ["woggle", "woggle-scripts", "wogglesl" + ".github.io"]
WAITING, APPROVE, DENY, AUTHOR, MERGED = "Waiting for review", "Approve", "Deny", "Waiting on author", "Merged"
REVIEW_TOKEN = os.environ.get("REVIEW_TOKEN") or None
BOT = "WoggleSL Review"
PR_FIELDS = """id number state isDraft reviewDecision mergeable mergeStateStatus headRefOid url repository{name}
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


def checks(pr):
    """Return (overall, passed, failed, pending) for the PR's latest commit."""
    roll = ((pr["commits"]["nodes"] or [{}])[0].get("commit") or {}).get("statusCheckRollup") or {}
    passed, failed, pending = [], [], []
    for c in (roll.get("contexts") or {}).get("nodes", []):
        name = c.get("name") or c.get("context") or "check"
        result = c.get("conclusion") or c.get("state")
        if c.get("status") not in (None, "COMPLETED") or result in ("PENDING", "EXPECTED", None):
            pending.append(name)
        elif result in ("SUCCESS", "NEUTRAL", "SKIPPED"):
            passed.append(name)
        else:
            failed.append(name)
    overall = "FAILURE" if failed else "PENDING" if pending else "SUCCESS"
    return overall, passed, failed, pending


def check_list(pr):
    overall, passed, failed, pending = checks(pr)
    lines = [f"- ✅ {n}" for n in passed] + [f"- ❌ {n}" for n in failed] + [f"- ⏳ {n}" for n in pending]
    return overall, ("\n".join(lines) or "- no checks configured")


def signature(actor, via):
    return f"\n\n<sub>{BOT} · requested by @{actor} from {via}</sub>"


def do_approve(pr, actor, via):
    """Review the checks and approve; merge if they passed. Returns the board status to use."""
    overall, listing = check_list(pr)
    if overall == "FAILURE" or pr["mergeable"] == "CONFLICTING":
        why = "merge conflicts with main" if pr["mergeable"] == "CONFLICTING" else "failing checks"
        err = review(pr, "REQUEST_CHANGES", f"Can't approve yet: {why}.\n\n{listing}" + signature(actor, via))
        if err:
            comment(pr, f"Can't approve yet: {why}.\n\n{listing}" + signature(actor, via))
        return AUTHOR
    if pr["reviewDecision"] != "APPROVED":
        err = review(pr, "APPROVE", f"Approved. Checks:\n\n{listing}" + signature(actor, via))
        if err:
            comment(pr, f"Couldn't submit the approval: {err}" + signature(actor, via))
            return WAITING
    if overall == "PENDING" or pr["mergeable"] != "MERGEABLE":
        comment(pr, "Approved. It will be merged as soon as the remaining checks pass." + signature(actor, via))
        return APPROVE
    if pr.get("mergeStateStatus") == "BEHIND":
        u = gql('mutation($i:ID!){updatePullRequestBranch(input:{pullRequestId:$i,updateMethod:MERGE}){pullRequest{id}}}',
                check=False, token=REVIEW_TOKEN, i=pr["id"])
        if "errors" in u:
            comment(pr, f"Approved, but the branch is behind main and updating it failed: {u['errors'][0].get('message')}" + signature(actor, via))
            return AUTHOR
        comment(pr, "Approved. The branch was behind main, so it was updated; it will be merged once the checks pass again." + signature(actor, via))
        return APPROVE
    r = gql('mutation($i:ID!){mergePullRequest(input:{pullRequestId:$i,mergeMethod:SQUASH}){pullRequest{state}}}',
            check=False, token=REVIEW_TOKEN, i=pr["id"])
    if "errors" in r:
        comment(pr, f"Approved, but merging failed: {r['errors'][0].get('message', 'unknown error')}" + signature(actor, via))
        return APPROVE
    comment(pr, "Approved and squash-merged into main." + signature(actor, via))
    return MERGED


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
        fieldValueByName(name:"Status"){... on ProjectV2ItemFieldSingleSelectValue{name updatedAt creator{login}}}
        content{... on PullRequest{%s}}}}}}}""" % (ORG, PR_FIELDS), n=PROJECT)["data"]["organization"]["projectV2"]


def set_status(p, item_id, name):
    gql('mutation($p:ID!,$i:ID!,$f:ID!,$o:String!){updateProjectV2ItemFieldValue(input:{projectId:$p,itemId:$i,fieldId:$f,'
        'value:{singleSelectOptionId:$o}}){clientMutationId}}', p=p["id"], i=item_id, f=p["field"]["id"],
        o=next(o["id"] for o in p["field"]["options"] if o["name"] == name))


def sync():
    p = board()
    items = {i["content"]["id"]: i for i in p["items"]["nodes"] if i["content"]}
    for item in items.values():
        pr = item["content"]
        sv = item["fieldValueByName"] or {}
        status, mover, moved_at = sv.get("name"), (sv.get("creator") or {}).get("login", "unknown"), sv.get("updatedAt", "")
        name = f"{pr['repository']['name']}#{pr['number']}"
        if pr["state"] == "MERGED":
            if status != MERGED:
                set_status(p, item["id"], MERGED)
            continue
        if pr["state"] == "CLOSED" or pr["isDraft"]:
            if not item["isArchived"]:
                gql('mutation($p:ID!,$i:ID!){archiveProjectV2Item(input:{projectId:$p,itemId:$i}){item{id}}}', p=p["id"], i=item["id"])
            continue
        asked = [r["commit"]["oid"] for r in pr["latestReviews"]["nodes"] if r["state"] == "CHANGES_REQUESTED" and r["commit"]]
        if status is None:
            set_status(p, item["id"], WAITING)
        elif status in (APPROVE, DENY):
            if not REVIEW_TOKEN:
                print(name, status, "left for the review app (no REVIEW_TOKEN here)")
                continue
            if not is_maintainer(pr["repository"]["name"], mover):
                comment(pr, f"WoggleSL review is only for maintainers and above. (@{mover} moved this card.)")
                set_status(p, item["id"], WAITING)
                continue
            if status == DENY:
                reason = next((c["body"] for c in reversed(pr["comments"]["nodes"])
                               if (c["author"] or {}).get("login") == mover and c["createdAt"] >= moved_at[:10]), "")
                new = do_deny(pr, mover, "the review board", reason)
            else:
                # Only act once per card move: skip when already approved and waiting for checks
                if pr["reviewDecision"] == "APPROVED" and checks(pr)[0] == "PENDING":
                    continue
                new = do_approve(pr, mover, "the review board")
            if new != status:
                set_status(p, item["id"], new)
            print(name, status, "->", new)
        elif status == AUTHOR and asked and pr["headRefOid"] not in asked:
            set_status(p, item["id"], WAITING)
        elif status == WAITING and pr["headRefOid"] in asked:
            set_status(p, item["id"], AUTHOR)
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
    m = re.search(r"@(?:wogglesl-review|wogglesl)\b[\s:,]*(\w+)?(.*)", body, re.I | re.S)
    if not m:
        return
    verb, rest_text = (m.group(1) or "review").lower(), (m.group(2) or "").strip()
    pr = gql("query($r:String!,$n:Int!){repository(owner:\"%s\",name:$r){pullRequest(number:$n){%s}}}" % (ORG, PR_FIELDS),
             r=repo, n=number)["data"]["repository"]["pullRequest"]
    if not is_maintainer(repo, actor):
        comment(pr, f"@{actor} WoggleSL review is only for maintainers and above.")
        return
    via = "a comment"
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
        comment(pr, f"@{actor} I know `approve`, `deny <reason>`, `review` and `status`." + signature(actor, via))
        return
    # Keep the board in step
    p = board()
    item = next((i for i in p["items"]["nodes"] if i["content"] and i["content"]["id"] == pr["id"]), None)
    if item:
        set_status(p, item["id"], new)


if __name__ == "__main__":
    command() if sys.argv[1:] == ["command"] else sync()
