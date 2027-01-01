# receptacle

Receptacle is a local graph database for agents. Save decisions, open questions
and their connections as JSON, then query them or render them as Markdown.
Any agent with access to the store can read the project history.

Each working directory has its own `.receptacle/` store. Use `receptacle -C <dir>`
to select another directory. Commit the store to share it, or add it to
`.gitignore` to keep it to yourself.

There's no server - it runs on demand.

## Install

```sh
cargo install receptacle
```

For Nix, add the flake to your inputs and select the package for your system.

```nix
inputs = {
  receptacle = {
    url = "github:davidlee/receptacle";
    inputs.nixpkgs.follows = "nixpkgs";
  };
};

# packages = [ inputs.receptacle.packages.${system}.receptacle ];
```

## What you can do with it

Short walk-throughs, each from an empty directory:

- [Write a document](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/write-a-document.md), and keep its open questions, decisions, research and drafts beside it.
- [Keep a decision log](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/keep-a-decision-log.md): what was decided, which question it answered, and what it replaced.
- [Hand work over between sessions](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/hand-work-over.md): notes that grow, and a list of what is still open.
- [Run a design interview](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/run-a-design-interview.md): an agent asks you one question at a time and keeps the tree of answers. Includes a prompt to start one.
- [Keep a review ledger](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/keep-a-review-ledger.md) for an adversarial design or code review: findings, answers, and what the reviewer verified. Includes a prompt for the reviewer.
- [Record research findings](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/record-research-findings.md) from a subagent, each with its file, function, line and the commit it was checked at. Includes a brief for the subagent.
- [Trace a finding across a codebase](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/trace-a-finding.md): findings that rest on several places in the code, and which of those places to check again.
- [Draw a concept map](https://github.com/davidlee/receptacle/blob/main/docs/use-cases/draw-a-concept-map.md): concepts with definitions and named links, printed as a glossary or drawn with Graphviz or D2.

## Conventions

Receptacle is general-purpose. To encourage consistent, reusable patterns, it supports `conventions` - topical guidance served by the CLI. Conventions can be per-project or per-user.

To learn how to make your own: `receptacle learn conventions`.

## Hello World

Each entity is a JSON object. Set `rec_id` yourself or let Receptacle generate
an eight-character ID. Agents will probably be doing most of this.


```console
$ receptacle declare '{"rec_id":"principles","title":"principles","body":"- one\n- two\n- three"}'
{"counts":{"created":1,"unchanged":0,"updated":0},"generated":[],"missing":[],"previous":[]}
```

By default, `render` displays the title and body as Markdown.

```console
$ receptacle render '{"from":"principles"}'
## principles

- one
- two
- three
```

I'm not a big fan of actually typing JSON. This is the same thing, but shorter.

``` console
$ receptacle r principles
```

To search, give `f` some words, or give `find` the same search as JSON. By default the
answer is up to ten hits, best first, each with a snippet. A bare word in `f` is a word
to search for, not an id as it is in `q` and `r`.

```console
$ receptacle f two
{"hits":[{"entity":{"rec_id":"principles","title":"principles"},"snippet":"- one\n- two\n- three"}],"missing":[],"truncated":false,"truncation_reasons":[]}
```

Empty hits beside `"truncated": true` means nothing matched. For the rest, see
[Searching](https://github.com/davidlee/receptacle/blob/main/docs/cli.md#searching)
or run `receptacle learn searching`.

When a write creates or changes an entity, Receptacle records the time, in
`rec_created` and `rec_updated`. Replies leave both out unless you select them. To list
what changed since a date, newest first:

```sh
receptacle q --since 2026-12-29 --order rec_updated:desc --select title,rec_updated
```

## Documentation

Run `receptacle learn` for a quick start and section index. Use
`receptacle learn traversal` for one section or `receptacle learn all` for
the full guide. They don't need a store to exist.

There's also some reference material:
- [CLI reference](https://github.com/davidlee/receptacle/blob/main/docs/cli.md) covers queries, graph traversal, commands and recovery.
- [Store format](https://github.com/davidlee/receptacle/blob/main/docs/store-format.md) describes the files and durability guarantees.

Receptacle is built with [Doctrine](https://github.com/davidlee/doctrine). To work with the repository:
```zsh
curl -sL https://install.doctrinal.systems | sh
git clone https://github.com/davidlee/receptacle.git && cd receptacle && doctrine install -y
```

## License

`receptacle` is free software under the GNU General Public License, version 3
(GPL-3.0-only): you may redistribute it and/or modify it under those terms, and
it comes with no warranty. See
[the licence text](https://github.com/davidlee/receptacle/blob/main/LICENSE) for the
full text.
