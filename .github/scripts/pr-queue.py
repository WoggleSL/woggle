"""Run the "PR review queue" org project (WoggleSL project 4) from its board.

Columns:
  Waiting for review  new PRs, and PRs with new commits after changes were requested
  Approve             a maintainer dragged it here: the review app approves, then the PR is
                      squash-merged once its checks pass
  Deny                a maintainer dragged it here: the review app requests changes, using the
                      maintainer's latest comment on the PR as the reason, then moves it on
  Waiting on author   changes requested; goes back to Waiting for review when new commits arrive
  Merged              merged PRs

Closed (unmerged) and draft PRs are archived.

GH_TOKEN needs org project write. REVIEW_TOKEN is a token for the "WoggleSL Review" GitHub App,
used for reviews and merges; without it, Deny only comments and Approve merges with GH_TOKEN.
"""
import json
import os
import subprocess

ORG = "WoggleSL"
PROJECT = int(os.environ.get("QUEUE_PROJECT", "4"))
REPOS = ["woggle", "woggle-scripts", "wogglesl" + ".github.io"]
WAITING, APPROVE, DENY, AUTHOR, MERGED = "Waiting for review", "Approve", "Deny", "Waiting on author", "Merged"
REVIEW_TOKEN = os.environ.get("REVIEW_TOKEN", "")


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


p = gql("""query($n:Int!){organization(login:"%s"){projectV2(number:$n){id
  field(name:"Status"){... on ProjectV2SingleSelectField{id options{id name}}}
  items(first:100){nodes{id isArchived
    fieldValueByName(name:"Status"){... on ProjectV2ItemFieldSingleSelectValue{name updatedAt creator{login}}}
    content{... on PullRequest{id number state isDraft reviewDecision mergeable headRefOid author{login}
      repository{name}
      commits(last:1){nodes{commit{committedDate statusCheckRollup{state}}}}
      latestReviews(last:10){nodes{state commit{oid}}}
      comments(last:20){nodes{author{login} body createdAt}}}}}}}}}""" % ORG, n=PROJECT)["data"]["organization"]["projectV2"]
opts = {o["name"]: o["id"] for o in p["field"]["options"]}
items = {i["content"]["id"]: i for i in p["items"]["nodes"] if i["content"]}


def set_status(item_id, name):
    gql('mutation($p:ID!,$i:ID!,$f:ID!,$o:String!){updateProjectV2ItemFieldValue(input:{projectId:$p,itemId:$i,fieldId:$f,'
        'value:{singleSelectOptionId:$o}}){clientMutationId}}', p=p["id"], i=item_id, f=p["field"]["id"], o=opts[name])


def archive(item_id):
    gql('mutation($p:ID!,$i:ID!){archiveProjectV2Item(input:{projectId:$p,itemId:$i}){item{id}}}', p=p["id"], i=item_id)


def comment(pr_id, body, token=None):
    gql('mutation($s:ID!,$b:String!){addComment(input:{subjectId:$s,body:$b}){clientMutationId}}', token=token, s=pr_id, b=body)


def review(pr, event, body):
    """Submit a review from the app. Returns an error message or None."""
    if not REVIEW_TOKEN:
        return "the WoggleSL Review app is not set up"
    r = gql('mutation($i:ID!,$c:GitObjectID!,$e:PullRequestReviewEvent!,$b:String!){addPullRequestReview(input:'
            '{pullRequestId:$i,commitOID:$c,event:$e,body:$b}){pullRequestReview{state}}}',
            check=False, token=REVIEW_TOKEN, i=pr["id"], c=pr["headRefOid"], e=event, b=body)
    return r["errors"][0].get("message", "unknown error") if "errors" in r else None


for cid, item in items.items():
    pr = item["content"]
    sv = item["fieldValueByName"] or {}
    status, mover, moved_at = sv.get("name"), (sv.get("creator") or {}).get("login", "a maintainer"), sv.get("updatedAt", "")
    name = f"{pr['repository']['name']}#{pr['number']}"

    if pr["state"] == "MERGED":
        if status != MERGED:
            set_status(item["id"], MERGED)
            print("merged", name)
        continue
    if pr["state"] == "CLOSED" or pr["isDraft"]:
        if not item["isArchived"]:
            archive(item["id"])
            print("archived", name)
        continue
    if status is None:
        set_status(item["id"], WAITING)
        print("waiting", name)
        continue

    if status == DENY:
        reason = next((c["body"] for c in reversed(pr["comments"]["nodes"])
                       if (c["author"] or {}).get("login") == mover and c["createdAt"] >= moved_at[:10]), "")
        body = f"Changes requested by @{mover} from the review queue." + (f"\n\n{reason}" if reason else
                                                                         " See the comments on this pull request.")
        err = review(pr, "REQUEST_CHANGES", body)
        if err:
            comment(pr["id"], body)
            print("deny (comment only)", name, err)
        else:
            print("denied", name)
        set_status(item["id"], AUTHOR)
        continue

    if status == AUTHOR:
        # Back in the queue once the author pushed after the last requested change
        asked = [r["commit"]["oid"] for r in pr["latestReviews"]["nodes"] if r["state"] == "CHANGES_REQUESTED" and r["commit"]]
        if asked and pr["headRefOid"] not in asked:
            set_status(item["id"], WAITING)
            print("new commits, back to waiting", name)
        continue

    if status == WAITING and pr["reviewDecision"] == "CHANGES_REQUESTED":
        asked = [r["commit"]["oid"] for r in pr["latestReviews"]["nodes"] if r["state"] == "CHANGES_REQUESTED" and r["commit"]]
        if pr["headRefOid"] in asked:
            set_status(item["id"], AUTHOR)
        continue

    if status != APPROVE:
        continue

    # Approve: review first, then merge when checks pass
    if pr["reviewDecision"] != "APPROVED":
        err = review(pr, "APPROVE", f"Approved by @{mover} from the review queue.")
        print("approve failed" if err else "approved", name, err or "")
    checks = ((pr["commits"]["nodes"] or [{}])[0].get("commit") or {}).get("statusCheckRollup") or {}
    state = checks.get("state", "SUCCESS")  # no checks configured counts as passed
    if pr["mergeable"] == "CONFLICTING" or state in ("FAILURE", "ERROR"):
        why = "it has merge conflicts with main" if pr["mergeable"] == "CONFLICTING" else "its checks failed"
        comment(pr["id"], f"Approved, but it can't be merged yet because {why}. Moved to Waiting on author.", token=REVIEW_TOKEN or None)
        set_status(item["id"], AUTHOR)
        print("blocked", name, why)
        continue
    if state != "SUCCESS" or pr["mergeable"] != "MERGEABLE":
        print("approved, waiting for checks", name, state, pr["mergeable"])
        continue
    r = gql('mutation($i:ID!){mergePullRequest(input:{pullRequestId:$i,mergeMethod:SQUASH}){pullRequest{state}}}',
            check=False, token=REVIEW_TOKEN or None, i=pr["id"])
    if "errors" in r:
        msg = r["errors"][0].get("message", "unknown error")
        comment(pr["id"], f"Approved, but merging failed: {msg}", token=REVIEW_TOKEN or None)
        print("merge failed", name, msg)
    else:
        set_status(item["id"], MERGED)
        print("merged by queue", name)

# Open PRs not on the board yet
for repo in REPOS:
    prs = gql("""query($r:String!){repository(owner:"%s",name:$r){pullRequests(states:OPEN,first:100){nodes{
      id number isDraft}}}}""" % ORG, r=repo)["data"]["repository"]["pullRequests"]["nodes"]
    for pr in prs:
        if pr["isDraft"] or pr["id"] in items:
            continue
        item_id = gql('mutation($p:ID!,$c:ID!){addProjectV2ItemById(input:{projectId:$p,contentId:$c}){item{id}}}',
                      p=p["id"], c=pr["id"])["data"]["addProjectV2ItemById"]["item"]["id"]
        set_status(item_id, WAITING)
        print(f"added {repo}#{pr['number']}")
