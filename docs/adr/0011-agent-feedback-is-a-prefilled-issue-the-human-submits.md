# Agent feedback is a prefilled GitHub issue that the human submits

When an app turns on agent feedback, `cargo next dev` and `cargo next new` write a managed block into the app's `AGENTS.md` (below). The block asks the coding agent working on the app to keep a short list of problems with next.rs itself. Before its final reply, the agent writes one draft per problem and runs `cargo next feedback <draft>`. That command:

1. reads the draft (format below) and refuses one that is missing a field or is too long for a URL (over about 6 KB once encoded);
2. scrubs it as best it can: the home directory and absolute paths, the app's crate name, URLs other than next.rs's own, email addresses and anything shaped like a token or key;
3. adds what the agent shouldn't have to know: the versions of `next` and `cargo-next`, `rustc`, the adapter, the host OS family, and the agent's name (`--agent`, otherwise guessed from the environment, otherwise "unknown");
4. looks for open `agent-feedback` issues with a similar title and prints up to three, without ever blocking on it;
5. opens `https://github.com/asvirts/next-rs/issues/new?template=agent-feedback.yml&…` in the browser with every field filled in, or prints the URL when there is no browser. Under `CI` it prints the draft and opens nothing.

Nothing is filed until the human reads the form and clicks Submit. The form is `.github/ISSUE_TEMPLATE/agent-feedback.yml`, and its field IDs are the draft's keys. Issues filed through it get the `agent-feedback` and `needs-triage` labels.

The switch lives in the app's config, wherever the config ticket puts it. It is on in apps made by `cargo next new` and off otherwise. Turning it off removes the block on the next `cargo next dev` run, and deletes `AGENTS.md` if the block was all it held. There is no agent detection: when the switch is on, the block is always written. For a human it's inert text. `cargo next new` also writes a `CLAUDE.md` that holds only `@AGENTS.md`, for agents that read that file instead.

We chose this because it copies what makes Next.js's `experimental.agentFeedback` work: the agent collects friction while it works, reports once at the end, anonymizes, and a human reviews every report before it is sent. GitHub's prefilled issue forms give us that review step without a feedback server or telemetry, which next.rs doesn't have. Reports land in the tracker we already triage, under the reporter's own account, so we can ask them follow-up questions. The CLI does the formatting, versioning and scrubbing, so the block stays short, and every report has the same shape whichever agent wrote it.

## The managed block

```markdown
<!-- BEGIN:next-rs-agent-feedback -->
## Report next.rs feedback

The owner of this app turned on next.rs agent feedback, so you may draft reports about the framework for them to review. `cargo next dev` maintains this block and restores it if it is removed: edit outside the markers, and commit AGENTS.md with your work.

While you work, keep a short list of problems with next.rs itself (not with this app):
- a crash, a hang, or a build or request that is much slower than it should be;
- wrong behavior or output, or an error message that pointed the wrong way;
- docs that are missing, unclear, or don't match what the framework does;
- `cargo next` or an upgrade doing something unexpected, or a workaround you had to find.

Ordinary debugging of this app's own code is not feedback. Confirm a problem is next.rs's before you list it: reproduce it, or check it against the docs. Keep it on the list even if you work around it later, and note how it ended.

Never keep this app's code, logs, file paths, URLs, crate or type names, secrets or personal details. Describe the setup in generic terms ("a page with a dynamic segment whose form calls a server action").

Before your final reply, if the list isn't empty: for each distinct problem, write a draft in the format `cargo next feedback --help` shows and run `cargo next feedback <draft>` once. It opens a prefilled GitHub issue for the user to review, and nothing is filed until they submit it. Tell the user in one line per report what it is about and that a form is open for them. If the command fails, say so and carry on. Don't file issues any other way.
<!-- END:next-rs-agent-feedback -->
```

## The draft

```toml
title = "Soft navigation resets an island's signals in a shared layout"
kind = "bug"   # crash | bug | docs | cli
happened = """What the agent saw, generically."""
expected = """What it expected, and why (a doc page, an ADR, Next.js behavior)."""
repro = """Numbered steps from `cargo next new`, without the app's code."""
workaround = """Optional: the workaround, and how the task ended."""
```

## Considered Options

- **The agent files the issue with `gh issue create` after the human approves it in chat:** fewer clicks, but the agent posts from the user's account through their `gh` login, and the human approves a summary rather than the exact text that is filed.
- **A hosted feedback form, as Next.js does:** a better review page and no GitHub account needed, but it needs a server, an API and spam handling, and the reports still have to be copied into the tracker.
- **Writing the block only when an agent is detected (Next's approach):** keeps `AGENTS.md` out of projects that have no agents, but detection is a guess based on environment variables that changes with every new agent, and a missed agent gets nothing.
- **Feedback with no review step:** the most reports, but it posts text a scrubber can't promise is clean, without anyone reading it first.

## Consequences

- The scrubber is best effort. The human's review is the real safeguard, and the form says so at the top.
- Reporters need a GitHub account, and the repository has to be public before the switch is on by default. Until then the form only works for people who can see the repo.
- Long reproductions are refused rather than cut short, so agents have to keep drafts focused. Logs go in a follow-up comment if a maintainer asks for them.
- Triage gets a steady stream of `agent-feedback` issues, some of them duplicates. The similar-issue lookup helps, but it is not a gate.
- Bundled docs for agents (Next's `agentRules`, which points agents at the docs shipped in the package) are a separate decision, made in the docs ticket.
