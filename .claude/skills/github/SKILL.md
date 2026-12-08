---
name: github
description: Size a task, split it into issues, work one branch per issue, and open PRs that the user merges. Use whenever the user asks for or approves new work in a Git/GitHub repository.
---

# GitHub workflow

Follow this workflow for every task. Details are in `references/`; templates in `templates/`; checks in `scripts/`.

## Workflow

1. **Size the task** (see `references/task-sizing.md`): small = 1 issue, medium = 2-3 issues, large = 1 parent issue + sub-issues.
2. **Create issues** with `templates/issue.md`. Use only what the user said: no assumptions, no invented requirements. Include acceptance criteria and a step-by-step checklist. Create it only with `scripts/create-issue.sh --title "<title>" --body-file <file>`, which validates the body (`validate-issue.sh`) before calling `gh`.
3. **Branch** from an updated `main`: one branch per issue, named `type/<issue-number>-short-title` (e.g. `feat/12-add-installer`). Reuse a branch only if the user explicitly says so, and then update the issues.
4. **Commit** following `references/commit-conventions.md`, after the checks pass.
5. **Push** the issue branch (`git push -u origin <branch>`) and **open a PR** to `main` with `templates/pull-request.md`, ending with `Closes #<issue-number>`. Create it only with `scripts/create-pr.sh --title "<title>" --body-file <file>`, which validates the body (`validate-pr.sh`) before calling `gh`.
6. **Stop and wait.** The user reviews and merges. When they confirm, run `git checkout main`, then `git pull origin main` (local `main` may have no upstream), then start the next issue.

## Model (Claude only)

Run steps 2, 4 and 5 (issues, commits, pull requests) in a subagent with `model: haiku`. Do not change the session model.

- The subagent does not see the conversation: pass it the user's request, this skill, the step to do, and what that step needs (title, acceptance criteria, issue number, branch, changed files).
- It follows every rule of this skill. Sizing, code changes and the checks stay in the main agent.
- Review what it returns before going on.

Agents other than Claude, or without subagents, do these steps themselves.

## Approval

An issue is approved when the user asked for the work or confirmed the proposed issues. For an approved issue, commit, push its branch and open the PR **without asking**. Ask first only when the change goes beyond the issue, a fix would change its scope, or the user said to wait.

## Sandbox (hard rule)

Sandbox exclusions only apply when the whole Bash call starts with the excluded command. So run every `git push`, `git pull`, `git fetch`, `gh` command and every script in `scripts/`:

- as its own Bash call, from the repo root;
- with no `cd` prefix, no chaining (`;`, `&&`, `||`), no pipes, no `git -C`;
- scripts by their relative path, never absolute: `.claude/skills/github/scripts/create-pr.sh --title "<title>" --body-file <file>`.

If one still fails with "operation not permitted", see `references/sandbox-setup.md`.

## Hard rules

- NEVER merge (no `gh pr merge`, no merge via API, no pushing to `main`, no force push). Only the user merges.
- NEVER add `Co-Authored-By`, "Generated with ...", or any agent attribution to commits, issues or PRs. The author is the user (`git config user.name` / `user.email`).
- Only the `gh` commands in `references/allowed-gh-commands.md` may be used; check with `scripts/guard-gh.sh`.
- Create issues and PRs only through `create-issue.sh` / `create-pr.sh`, never with raw `gh issue create` / `gh pr create`.
- Do not start work without an issue.
