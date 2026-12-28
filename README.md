<img src="plugin-public/assets/icon.png" width="128" alt="puck icon: a gold letter P on a dark background">

# puck

puck is a Claude Code plugin providing a team lead and a team. It is custom built and very opinionated. To that effect, the programming languages it favors are primarily Rust, with some Python, and JS/TS only where absolutely necessary. You describe what you want to Puck, the lead, who hands the work to specialist agents, and other specialized agents review the work. Your main role is to ensure that what is defined initially is correct. This is shifting left, since your time is the most critical. Simple standard operations do not need your time.

It's early, one person maintains it, and there is no installer yet. [Where it stands](#where-it-stands) says what you can do with it today.

## Why it exists

The goal is production-grade work from coding agents. Many of the decisions and things it does come from having used agents to develop software and finding "gaps" in how an agent works that need review.

- **An agent reviewing its own work misses what it missed the first time.** In puck a separate agent reviews it, on a different Claude model where possible, because copies of one model share blind spots.
- **"Done" often means "the tests passed".** puck asks for the built thing to be run through its real entry point, and for someone to write down what it did.
- **Written rules get ignored.** Where a rule can become a hook, a script or a check that fails, that's the aim. The rest is still prose, and many of the files say where nothing enforces them.

## What working with it looks like

Puck is the agent your main Claude Code session runs as. You set it once with `"agent": "puck:Puck"` in your settings, or per session with `--agent puck:Puck`.

Say you want your app to export a report as CSV.

1. **You start a brief** with `/puck:brief`. Puck asks what job the export does, what must stay as it is, who could attack it and what you'd see when it works. A reviewer looks for gaps, and **you confirm the intent**.
2. **DaVinci, the architect, settles the design.** If it touches logins, personal data or the network, Warden models the threats. **You accept the design and sign any risk you're choosing to live with.**
3. **DaVinci writes the spec.** Other agents review it until a round turns up nothing serious, then **you approve it**. Small changes take a shorter route to this point.
4. **You hand the spec to `/puck:build`.** Wyrd splits it into tasks, and Forge or Rune builds each one in a git worktree, tests first. Cerberus reviews the code for quality and Warden for security, and your project's full test gate runs. The built thing is then run for real, and what it did is written down.
5. **Puck lands the work.** In a local repository it squashes the branch and fast-forwards `main`. In a GitHub repository it pushes the branch, opens a pull request and merges it. The build skill doesn't ask you before each landing, so tell Puck to hold if you want to look first.
6. **You approve the first run on real data.** Afterwards, `/puck:verify-work` traces what you asked for to what shipped.

In between, Puck makes the routine decisions and reports them. Apart from landing, which step 5 covers, it is meant to come back to you when something is hard to undo, weakens a protection or changes what you asked for.

## The team

| Agent | What it's for |
|---|---|
| Puck | Leads: picks who does what, checks the results, talks to you |
| DaVinci | Architecture and specs |
| Wyrd | Turns an approved spec into an ordered plan |
| Forge | Backend code, mostly Rust and Python |
| Rune | Frontend code, mostly Svelte and TypeScript |
| Pixel | Interface design, written as a spec to build from |
| Bolt | Deployment, CI and operations |
| Glitch | Tests the built product from the outside |
| Cerberus | Reviews code and documents for quality |
| Warden | Reviews for security |
| Charon | Checks work against puck's written design principles |
| Sage | Research, with sources |
| Sift | Reads your Gmail as a separate agent that can only read mail, to limit what email contents can make the AI do. It has no tools to write files, run commands or send, and its report is treated as untrusted data |

**Skills** are instructions an agent loads when a task needs them. The main ones are `brief`, `build`, `verify-work` and `research`.

**Rules** are short files that every session loads once they are copied into `~/.claude/rules/`. The one to read first is [`puck-resident`](plugin-public/rules/puck-resident.md): say what you checked and what you guessed, and raise what isn't yours to decide.

**Hooks** are small programs Claude Code runs at fixed moments, such as when a session starts or an agent stops.

## What it does on your machine

Hooks run in every project where the plugin is enabled. They're all listed in [`hooks.json`](plugin-public/hooks/hooks.json).

**Some can stop an action.** One blocks a reviewer sent out with no model named, or any dispatch that names a Fable model without an explicit marker line. One blocks messages sent by ID to an agent whose worktree is gone. Both are set to block the call if `puck` itself can't run. With `brain` set up (the companion task tracker, [prmanahan/brain](https://github.com/prmanahan/brain)), a third refuses Edit and Write calls that add change history to files Claude loads as instructions. Shell edits are not checked, and it still lets an edit through when it can't evaluate it. A fourth interrupts about every 12 replies so that Claude writes a handoff note.

**One deletes files.** When an agent stops, a hook removes the Cargo `target/` directory from that agent's worktree, after checking that git ignores it and that no process is working in that worktree or holding a Cargo lock there. The cost is a slower next build.

**The rest add text or small files, some in your temp directory.** Session-start hooks add notes to the conversation. Agents keep memory in your project's `.claude/agent-memory/`, and Puck's own is in `~/.claude/agent-memory/`. Briefs and specs go in your project's `docs/`.

**Rules are copied into `~/.claude/rules/`**, where they apply to every project you open. The maintainer's `just activate` recipe does this and replaces any `puck-*.md` files already there; enabling the plugin doesn't.

**The hook code here makes no network calls.** Some hooks run `brain` when it's set up, and its source is in its own repository, not here. One command you run yourself, `puck upstream docs`, downloads Anthropic's public docs. Text the hooks add goes to your model provider with the rest of the conversation. The agents reach further: Sage searches the web, Sift reads Gmail through your connector, and landing in a GitHub repository pushes your code there.

Most of puck is instructions to a model, and a model can fail to follow them. Keep Claude Code's permission prompts and your own review in place.

## Without brain

`brain` holds your tasks and the notes that carry one session into the next. It lives in [its own repository](https://github.com/prmanahan/brain), whose README says how to build it and set it up.

The agents and skills load without it, and so do the rules once copied. The two agent guards and the `target/` cleanup still work.

You lose the handoff notes, the task list and the change-history check. Most other `puck` commands refuse to run, including `puck merge land`, which step 5 starts from. Each new session also opens with a notice that `brain` isn't set up.

## Where it stands

puck is developed on macOS, and there is no Windows support. The method is still changing, and some parts are marked as interim.

**Today** you can read every agent, skill, rule and hook, reuse them under their licenses, and build the `puck` command line from source ([prerequisites](CONTRIBUTING.md#quick-start)):

```sh
cargo build
./target/debug/puck --help
./target/debug/puck floor check   # looks for a CLAUDE.md, hooks git would skip and a smoke test; read-only, exits 1 on a problem, 2 when it can't decide, for example outside a git repository
```

The plugin itself needs `python3` for some of its hooks, and Claude Code 2.1.295 or later for the two agent guards to block when `puck` can't run.

**Not yet:** you can't install the plugin. There is no release download, and the marketplace file here points at a directory that is only built locally. Building the full plugin also needs a `brain` checkout holding a `dist/`, which only `brain`'s maintainer gate writes; see [the brain checkout](CONTRIBUTING.md#the-brain-checkout).

## More

- [CONTRIBUTING.md](CONTRIBUTING.md): building, testing, layout and how changes land
- [SECURITY.md](SECURITY.md): how to report a vulnerability privately
- [ATTRIBUTION.md](ATTRIBUTION.md): the work this builds on

## License

puck is MIT licensed, Copyright (c) 2026 Peter Manahan; see [LICENSE](LICENSE). Some material adapted from others keeps its own license: the `security` skill (CC-BY-SA-4.0 and CC-BY-4.0), the `security-ai-llm` skill (CC-BY-SA-4.0, Apache-2.0, CC-BY-4.0 and MIT), the `design-quality` skill (Apache-2.0), and parts of the `review-core` and `rust-review` skills and the `Cerberus` and `Warden` agents (Apache-2.0). [ATTRIBUTION.md](ATTRIBUTION.md) names every source.
