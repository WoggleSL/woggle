"""Sync open pull requests in WoggleSL into the "PR review queue" project (org project 4).

Open, non-draft PRs are added; Status follows the review state; merged, closed and
draft PRs are archived. Needs GH_TOKEN with org project write and repo read.
"""
import json
import os
import subprocess

ORG = "WoggleSL"
PROJECT = int(os.environ.get("QUEUE_PROJECT", "4"))
REPOS = ["woggle", "woggle-scripts", "wogglesl" + ".github.io"]


def gql(query, **v):
    args = ["gh", "api", "graphql", "-f", f"query={query}"]
    for k, x in v.items():
        args += ["-F" if isinstance(x, int) else "-f", f"{k}={x}"]
    out = subprocess.run(args, capture_output=True, text=True, check=True).stdout
    return json.loads(out)["data"]


p = gql("""query($n:Int!){organization(login:"%s"){projectV2(number:$n){id
  field(name:"Status"){... on ProjectV2SingleSelectField{id options{id name}}}
  items(first:100){nodes{id isArchived content{... on PullRequest{id}}}}}}}""" % ORG, n=PROJECT)["organization"]["projectV2"]
opts = {o["name"]: o["id"] for o in p["field"]["options"]}
items = {i["content"]["id"]: i for i in p["items"]["nodes"] if i["content"]}

want = {}
for repo in REPOS:
    prs = gql("""query($r:String!){repository(owner:"%s",name:$r){pullRequests(states:OPEN,first:100){nodes{
      id number isDraft reviewDecision}}}}""" % ORG, r=repo)["repository"]["pullRequests"]["nodes"]
    for pr in prs:
        if pr["isDraft"]:
            continue
        status = {"APPROVED": "Ready to merge", "CHANGES_REQUESTED": "Changes requested"}.get(pr["reviewDecision"], "Waiting for review")
        want[pr["id"]] = (repo, pr["number"], status)

for cid, (repo, num, status) in want.items():
    item = items.get(cid)
    if item is None:
        item_id = gql('mutation($p:ID!,$c:ID!){addProjectV2ItemById(input:{projectId:$p,contentId:$c}){item{id}}}',
                      p=p["id"], c=cid)["addProjectV2ItemById"]["item"]["id"]
        print(f"added {repo}#{num}")
    else:
        item_id = item["id"]
        if item["isArchived"]:
            gql('mutation($p:ID!,$i:ID!){unarchiveProjectV2Item(input:{projectId:$p,itemId:$i}){item{id}}}', p=p["id"], i=item_id)
    gql('mutation($p:ID!,$i:ID!,$f:ID!,$o:String!){updateProjectV2ItemFieldValue(input:{projectId:$p,itemId:$i,fieldId:$f,'
        'value:{singleSelectOptionId:$o}}){clientMutationId}}', p=p["id"], i=item_id, f=p["field"]["id"], o=opts[status])

for cid, item in items.items():
    if cid not in want and not item["isArchived"]:
        gql('mutation($p:ID!,$i:ID!){archiveProjectV2Item(input:{projectId:$p,itemId:$i}){item{id}}}', p=p["id"], i=item["id"])
        print("archived", cid)
print(f"{len(want)} open pull requests in the queue")
