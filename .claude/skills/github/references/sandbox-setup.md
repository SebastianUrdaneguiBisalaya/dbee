# Claude Code sandbox setup

With the Bash sandbox enabled, `git push`/`pull`/`fetch` fail (SSH cannot read `~/.ssh/known_hosts`) and `gh` fails (cannot read `~/.config/gh/config.yml`).

Merge this into the project's `.claude/settings.local.json`:

```json
{
  "sandbox": {
    "excludedCommands": [
      "gh *",
      "git push *",
      "git pull *",
      "git fetch *",
      ".claude/skills/github/scripts/create-pr.sh *",
      ".claude/skills/github/scripts/create-issue.sh *"
    ]
  },
  "permissions": {
    "allow": [
      "Bash(gh issue create *)",
      "Bash(gh issue view *)",
      "Bash(gh issue list *)",
      "Bash(gh issue edit *)",
      "Bash(gh issue comment *)",
      "Bash(gh pr create *)",
      "Bash(gh pr view *)",
      "Bash(gh pr list *)",
      "Bash(gh pr status *)",
      "Bash(gh pr checks *)",
      "Bash(gh pr diff *)",
      "Bash(gh pr comment *)",
      "Bash(gh pr edit *)",
      "Bash(gh repo view *)",
      "Bash(git push *)",
      "Bash(git pull *)",
      "Bash(git fetch *)",
      "Bash(.claude/skills/github/scripts/create-pr.sh *)",
      "Bash(.claude/skills/github/scripts/create-issue.sh *)"
    ],
    "deny": [
      "Bash(gh pr merge *)",
      "Bash(git push --force *)",
      "Bash(git push -f *)",
      "Bash(git push * --force *)",
      "Bash(git push origin main *)"
    ]
  }
}
```

## What it does

- `excludedCommands` runs these network/credential commands outside the sandbox.
- `allow` runs them without a permission prompt.
- `deny` still blocks merging and force pushes in their common forms.

## Limits

- The deny list matches command text, so it is not exhaustive. Other spellings (for example `git push origin HEAD:main`, `--force-with-lease`, or a trailing `-f`) can get through.
- `allow` lists only the commands in `allowed-gh-commands.md`. `excludedCommands` still has `gh *`, so any other `gh` command also runs unsandboxed; it is just not auto-approved by this list.
- `gh issue create` and `gh pr create` are allowed here, but the skill still requires `create-issue.sh` / `create-pr.sh`.
- The skill's hard rules apply regardless. Branch protection on `main` is the reliable server-side guard.

## Run commands alone

An exclusion applies only when the whole Bash call starts with the pattern. Run each command as its own call from the repo root: no `cd` prefix, chaining, pipes or `git -C`, and scripts by relative path.

The script paths above assume the skill was installed with `--agents claude`.
