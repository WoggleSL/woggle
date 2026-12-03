"""Sync open pull requests in WoggleSL into the "PR review queue" project (org project 4),
and merge the ones a maintainer has moved to "Ready to merge".

- New open, non-draft PRs are added as "Waiting for review".
- A review that requests changes moves a PR to "Changes requested"; an approval to "Ready to merge".
  Otherwise the column a maintainer put the card in is kept.
- A PR in "Ready to merge" is squash-merged once its checks have passed. If it cannot be merged
  (failed checks, conflicts), it goes to "Changes requested" with a comment saying why.
- Merged PRs move to "Merged"; closed and draft PRs are archived.

GH_TOKEN needs org project write, and pull request and contents write on the repositories.
"""
import json
import os
import subprocess

ORG = "WoggleSL"
PROJECT = int(os.environ.get("QUEUE_PROJECT", "4"))
REPOS = ["woggle", "woggle-scripts", "wogglesl" + ".github.io"]
WAITING, CHANGES, READY, MERGED = "Waiting for review", "Changes requested", "Ready to merge", "Merged"


def gql(query, check=True, **v):
    args = ["gh", "api", "graphql", "-f", f"query={query}"]
    for k, x in v.items():
        args += ["-F" if isinstance(x, int) else "-f", f"{k}={x}"]
    r = subprocess.run(args, capture_output=True, text=True)
    data = json.loads(r.stdout or "{}")
    if check and (r.returncode or "errors" in data):
        raise RuntimeError(r.stderr or data.get("errors"))
    return data


p = gql("""query($n:Int!){organization(login:"%s"){projectV2(number:$n){id
  field(name:"Status"){... on ProjectV2SingleSelectField{id options{id name}}}
  items(first:100){nodes{id isArchived
    fieldValueByName(name:"Status"){... on ProjectV2ItemFieldSingleSelectValue{name}}
    content{... on PullRequest{id number state isDraft reviewDecision mergeable
      repository{name}
      commits(last:1){nodes{commit{statusCheckRollup{state}}}}}}}}}}}""" % ORG, n=PROJECT)["data"]["organization"]["projectV2"]
opts = {o["name"]: o["id"] for o in p["field"]["options"]}
items = {i["content"]["id"]: i for i in p["items"]["nodes"] if i["content"]}


def set_status(item_id, name):
    gql('mutation($p:ID!,$i:ID!,$f:ID!,$o:String!){updateProjectV2ItemFieldValue(input:{projectId:$p,itemId:$i,fieldId:$f,'
        'value:{singleSelectOptionId:$o}}){clientMutationId}}', p=p["id"], i=item_id, f=p["field"]["id"], o=opts[name])


def archive(item_id):
    gql('mutation($p:ID!,$i:ID!){archiveProjectV2Item(input:{projectId:$p,itemId:$i}){item{id}}}', p=p["id"], i=item_id)


def comment(pr_id, body):
    gql('mutation($s:ID!,$b:String!){addComment(input:{subjectId:$s,body:$b}){clientMutationId}}', s=pr_id, b=body)


# 1. Items already on the board
for cid, item in items.items():
    pr, status = item["content"], (item["fieldValueByName"] or {}).get("name")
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
    if pr["reviewDecision"] == "CHANGES_REQUESTED" and status != CHANGES:
        set_status(item["id"], CHANGES)
        continue
    if pr["reviewDecision"] == "APPROVED" and status == WAITING:
        set_status(item["id"], READY)
        status = READY
    if status is None:
        set_status(item["id"], WAITING)
    if status != READY:
        continue
    # Ready to merge: merge when checks have passed
    checks = ((pr["commits"]["nodes"] or [{}])[0].get("commit") or {}).get("statusCheckRollup") or {}
    state = checks.get("state", "SUCCESS")  # no checks configured counts as passed
    if pr["mergeable"] == "CONFLICTING" or state in ("FAILURE", "ERROR"):
        why = "it has merge conflicts with main" if pr["mergeable"] == "CONFLICTING" else "its checks failed"
        comment(pr["id"], f"Moved back from the review queue: this can't be merged because {why}.")
        set_status(item["id"], CHANGES)
        print("blocked", name, why)
        continue
    if state != "SUCCESS" or pr["mergeable"] != "MERGEABLE":
        print("waiting for checks", name, state, pr["mergeable"])
        continue
    r = gql('mutation($i:ID!){mergePullRequest(input:{pullRequestId:$i,mergeMethod:SQUASH}){pullRequest{state}}}',
            check=False, i=pr["id"])
    if "errors" in r:
        msg = r["errors"][0].get("message", "unknown error")
        comment(pr["id"], f"Moved back from the review queue: merging failed ({msg}).")
        set_status(item["id"], CHANGES)
        print("merge failed", name, msg)
    else:
        set_status(item["id"], MERGED)
        print("merged by queue", name)

# 2. Open PRs not on the board yet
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
