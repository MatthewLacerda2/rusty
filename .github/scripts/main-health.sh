#!/usr/bin/env bash
# Files a red run on `main` as an issue on the board (#481). Called by
# .github/workflows/main-health.yml once a watched workflow run completes.
#
# Env: GH_TOKEN, REPO (owner/name), RUN_ID (the completed run),
#      DRY_RUN ('true' prints every write instead of making it).
#
# One open issue per workflow, found by a hidden marker in its body. A red run
# opens it, or comments on it when the set of failing jobs changed since the
# last note. A green run comments once, and never closes it: green here can be
# vacuous (a docs-only merge skips the build steps, and so does a push whose
# tree its PR run already built, #1784), so the fix PR closes the issue, not
# this script.
set -euo pipefail

# Kept equal to main-health.yml's `workflow_run.workflows` (`watch_faults` in
# `tests/health/test_scheduled_watch.py`).
WATCHED='ci lint coverage cargo-test scheduled'
LABEL=bug

run=$(gh api "repos/$REPO/actions/runs/$RUN_ID")
field() { jq -r ".$1" <<<"$run"; }
wf=$(field name); event=$(field event); branch=$(field head_branch)
sha=$(field head_sha); url=$(field html_url); run_concl=$(field conclusion)

# A scheduled run is a `workflow_dispatch` on `main` that scheduled.yml started
# (the one schedule, #2756), and scheduled.yml's own run is a `schedule` (or a
# hand `workflow_dispatch` of it); nothing else dispatches these workflows on `main`,
# and a hand proof run, dispatched on its branch, fails the branch test. A dry
# run evaluates a dispatched run off `main` as well, so a branch that changes
# the scheduler can replay its own runs (nothing is written).
if [[ $branch != main && $event == workflow_dispatch && ${DRY_RUN:-} == true ]]; then
  echo "dry run: evaluating the dispatched run on '$branch' as if it were on main"
  branch=main
fi
if [[ " $WATCHED " != *" $wf "* ]] || [[ $branch != main ]] \
  || [[ $event != push && $event != schedule && $event != workflow_dispatch ]]; then
  echo "run $RUN_ID is '$wf' on '$branch' via '$event' — not a watched main run; nothing to do"
  exit 0
fi

# GitHub's jobs API lags the run's own conclusion: a job of a run that concluded
# `success` can still read `conclusion: null` a few seconds later, and filing
# that as `unfinished` raised three false reds (#1181, #1183; fixed in #1200). So re-read
# while any job is unconcluded; only one still null after the last read counts.
# The interval and attempts are env vars so the test keeps the wait out of its clock.
read_jobs() {
  gh api --paginate "repos/$REPO/actions/runs/$RUN_ID/jobs?filter=latest&per_page=100" \
    --jq '.jobs[] | [.name, (.conclusion // "unfinished")] | @tsv' | sort
}
job_lines=$(read_jobs)
for ((attempt = 1; attempt < ${JOBS_RETRY_ATTEMPTS:-12}; attempt++)); do
  [[ $job_lines == *$'\tunfinished'* ]] || break
  prev=$job_lines
  sleep "${JOBS_RETRY_INTERVAL:-10}"
  # A failed re-read (a 502) keeps the previous one rather than aborting under set -e.
  job_lines=$(read_jobs) || job_lines=$prev
done

# Every non-success job files. The weekly `coverage` signal never fails on a
# finding — it flags a floor drop without exiting non-zero — so its failure is
# always infrastructural. The scheduled `cargo-test` signal (#981, #1338) is the
# exception on purpose: its red is the finding, and this issue is where it lands.
# Its `dead-pub` job (#1205) goes red only when that signal made no report,
# which is the breakage to file.
failed=()
while IFS=$'\t' read -r name concl; do
  [[ -z $name ]] && continue
  case "$concl" in success | skipped | neutral) continue ;; esac
  failed+=("$name ($concl)")
done <<<"$job_lines"

# A run with no jobs at all never started (e.g. an invalid workflow file).
if [[ ${#failed[@]} -eq 0 && $run_concl != success && $run_concl != skipped ]] \
  && [[ -z $(gh api "repos/$REPO/actions/runs/$RUN_ID/jobs" --jq '.jobs[].name') ]]; then
  failed+=("the run itself ($run_concl, no jobs started)")
fi

# A red `scheduled` run names the runs it started that went red (#2778): its
# `results` job (`scheduled_results.py`) leaves one `scheduled-run` annotation
# per run not green, `<workflow> (<conclusion>) <link>`. Those runs fire no
# `workflow_run` of their own (the scheduler's `GITHUB_TOKEN` dispatched them),
# so this is the only place they are filed. The signature keeps the workflow
# and conclusion, not the link, so a nightly that stays red notes once.
nightly=()
if [[ $wf == scheduled && ${#failed[@]} -gt 0 ]]; then
  for id in $(gh api "repos/$REPO/actions/runs/$RUN_ID/jobs?filter=latest&per_page=100" \
    --jq '.jobs[] | select(.conclusion == "failure") | .id' || true); do
    while IFS= read -r line; do
      [[ -n $line ]] && nightly+=("$line")
    done < <(gh api "repos/$REPO/check-runs/$id/annotations?per_page=100" \
      --jq '.[] | select(.title == "scheduled-run") | .message' || true)
  done
fi

state=green
[[ ${#failed[@]} -gt 0 ]] && state=red
jobs=''
[[ $state == red ]] && jobs=$(printf '%s;' "${failed[@]}")
for n in "${nightly[@]}"; do jobs+="nightly ${n%% http*};"; done
sig="state=$state|jobs=$jobs"
echo "$wf on $sha via $event: $sig"

marker="<!-- main-health:workflow=$wf -->"
issue=$(gh api --paginate "repos/$REPO/issues?state=open&labels=$LABEL&per_page=100" \
  --jq ".[] | select(.pull_request == null) | select((.body // \"\") | contains(\"$marker\")) | .number" |
  head -n1)

# The last state note on the issue (body first, then comments, in order).
last_sig() {
  {
    gh api "repos/$REPO/issues/$issue" --jq '.body'
    gh api --paginate "repos/$REPO/issues/$issue/comments?per_page=100" --jq '.[].body'
  } | grep -o 'main-health:state=[a-z]*|jobs=[^|]*' | tail -n1 | sed 's/^main-health://' || true
}

write() {
  if [[ ${DRY_RUN:-false} == true ]]; then
    echo "DRY-RUN: gh $*"
    [[ -n ${body:-} ]] && sed 's/^/DRY-RUN>   /' "$body"
    return 0
  fi
  gh "$@"
}

body=$(mktemp)
echo "<!-- main-health:$sig|end -->" >"$body"

details() {
  echo "- Run: $url"
  echo "- Commit: \`$sha\` (\`$event\`)"
  if [[ $state == red ]]; then
    echo '- Failed jobs:'
    # shellcheck disable=SC2016 # literal backticks: Markdown code spans
    printf '  - `%s`\n' "${failed[@]}"
  fi
  if [[ ${#nightly[@]} -gt 0 ]]; then
    echo '- Runs the schedule started that failed:'
    for n in "${nightly[@]}"; do
      [[ $n =~ ^(.*)\ \(([^\)]*)\)(\ (.*))?$ ]] || { echo "  - $n"; continue; }
      link=''
      [[ -n ${BASH_REMATCH[4]} ]] && link=" (run ${BASH_REMATCH[4]})"
      # shellcheck disable=SC2016 # literal backticks: Markdown code spans
      printf '  - the nightly `%s`: %s%s\n' "${BASH_REMATCH[1]}" "${BASH_REMATCH[2]}" "$link"
    done
  fi
}

if [[ $state == red && -z $issue ]]; then
  {
    echo "$marker"
    if [[ ${#nightly[@]} -gt 0 ]]; then
      # shellcheck disable=SC2016 # literal backticks: Markdown code spans
      names=$(for n in "${nightly[@]}"; do printf '`%s`, ' "${n%% (*}"; done)
      echo "The nightly ${names%, } failed on \`main\`, as the \`$wf\` workflow that started it says. Filed automatically by \`main-health.yml\` (#481)."
    else
      echo "The \`$wf\` workflow went red on \`main\`. Filed automatically by \`main-health.yml\` (#481)."
    fi
    echo ''
    details
    echo ''
    echo 'The weekly coverage signal files here only when it fails to *run* — a crash, a'
    echo 'timeout. Its findings (a coverage drop) stay in its own report. Later red runs comment'
    echo 'here when the set of failing jobs changes. A green run leaves a note but does not close'
    echo 'this: green can be vacuous (a docs-only merge skips the build steps, and so does a push'
    echo 'whose tree its PR run already built, #1784), so close it from the PR that fixes it.'
    echo ''
    # The `Kind:` line every bug carries (#1173): this issue is its workflow's root.
    echo 'Kind: root — one issue per red workflow; later red runs comment here'
  } >>"$body"
  write issue create -R "$REPO" --label "$LABEL" \
    --title "Red main: the \`$wf\` workflow is failing" --body-file "$body"
  exit 0
fi

[[ -z $issue ]] && { echo 'green and no open issue; nothing to do'; exit 0; }

prev=$(last_sig)
if [[ $state == green && $prev == state=green* ]] || [[ $sig == "$prev" ]]; then
  echo "issue #$issue already says '$prev'; nothing new to add"
  exit 0
fi

{
  if [[ $state == red && $prev == state=green* ]]; then
    echo "Red again:"
  elif [[ $state == red ]]; then
    echo "Still red, and the failing jobs changed:"
  else
    echo "This run was green. Check that it re-ran what failed before closing — a docs-only merge"
    echo "skips the build steps, and so does a push whose tree its PR run built (#1784)."
  fi
  echo ''
  details
} >>"$body"
write issue comment "$issue" -R "$REPO" --body-file "$body"
