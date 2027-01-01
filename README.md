# health-graph

A knowledge graph of published health research: substances, habits, the body, and what studies found about them. Each
claim is graded on the evidence under it, so that what is good can be told from what is marketing.

It keeps general evidence only. There is no record type for a person or an experience, and it is not medical advice.

## What is here

| Module | Job |
|---|---|
| [`words`](crates/words) | says whether a text speaks of a person |
| [`grading`](crates/grading) | says which grade the evidence under a claim allows |
| [`lookup`](crates/lookup) | says what the public registers hold of a DOI or PubMed id: the paper, and every notice against it |
| [`fetch`](crates/fetch) | asks Crossref and PubMed over the web, and nobody else |
| [`kinds`](crates/kinds) | the record types ([`health.yaml`](crates/kinds/health.yaml)), and the rules of each kind of record |
| [`tools`](crates/tools) | what an agent can call, one file for each tool: `find`, `read_record`, `follow`, `cautions` and `propose_finding` |
| [`callpath`](crates/callpath) | the table of tools, and one call from who asked to its answer |
| [`sign-in`](crates/sign-in) | says who a call over the web comes from, by its token (a copy: see its [`PROVENANCE.md`](crates/sign-in/PROVENANCE.md)) |
| [`host`](crates/host) | the doors an agent comes in by: MCP on a person's own machine, and over the web |

[`modules.txt`](modules.txt) lists them lowest first, with what each uses. `checks/` is no module: it holds the checks
that read every module, and runs the known bad entries on the modules joined. [`program/`](program) is no module
either: it is the program, which opens the store on disk and runs the doors. Records are kept by the shared modules
[`schema` and `graph`](https://github.com/flo2-connector/modules), named at one commit in [`Cargo.toml`](Cargo.toml).

`propose_finding` looks a paper up in the registers and saves its source, study and finding together, unreviewed. A
finding says which sex and ages were studied, who was left out and how the thing was given, or for a laboratory study
which cells or samples. What a substance contains, and what a part of the body is part of, is entered as a finding too,
so it has a source. An outcome names the part of the body it measures.

`find` shows the things held under a name, each with its id, and `read_record` one record by its id with what its
rules tell beside it and the links that leave it and come to it. Both read only. A name that is not found is no proof
that there is no such thing: only names were read, as they were entered.

`follow` reads and writes nothing. Asked about one substance, factor or part of the body, it shows what the records say
follows from it, step by step: what it contains, what acts on what, what is part of what, and which part an outcome
measures. Each step has its findings, their sources, and whether each was seen in cells, animals or people, and each
path names its weakest step. Asked for a group, such as men of about 45, it says which findings studied that group,
which did not and which do not say. A path is a lead and never a finding: it supports no claim, works out no amount,
and adds no effects together. The answer names the rules that made it and the last write it read, and says where it
looked; when it finds nothing, it says that this is no proof that there is nothing.

`cautions` reads and writes nothing either. Asked about two substances or factors, it shows a caution where findings
say that both push one thing the same way, and where a finding says that a part or process of the body acts on the one
and another that the other slows or speeds it. Each thing stands with what it contains and what the body makes of it.
A caution shows the findings on both sides, any finding that says otherwise, and how strong it is by its weaker side.
It is a lead and no proof that the two interact in people. It follows only what a finding says directly, works out no
amount, and sends the reader to whoever prescribed a medicine. When it finds none, it says that none was found here
and what it read, and never that the two are safe together.

How far a finding can be leaned on is said once, by `kinds::Footing`: its source and how that stands, whether a second
person confirmed it, where it was seen. The grade of a claim, `follow` and `cautions` all ask there, and
[`checks/tests/one_home.rs`](checks/tests/one_home.rs) fails on a tool that reads it for itself.

[`checks/tests/trial.rs`](checks/tests/trial.rs) is a trial on real papers: what the graph holds about one mushroom and
the compound in it, what follows from eating it, which of that was studied in a given group of people, and what
the records hold against taking a second thing with it.

Not built yet: confirming and grading by a tool, and a finding about two things given together. Until a second person
can confirm a finding, every finding stays unreviewed and helps no claim.

## Running it

The program keeps its records in a folder, in RocksDB, and serves the tools to an agent over MCP. One program at a
time has a folder.

```sh
cargo build --release -p health-graph
# Once, to make the store:
target/release/health-graph --store ~/health-graph-store --make-new --who c-0001
```

On a person's own machine an agent starts it and speaks to it on its input and output. `--who` is the neutral id a
finding is saved for, `c-` and at least four digits and never a name; without it the tools read and nothing is saved.

Over the web it listens on plain HTTP behind whatever ends TLS, and checks the sign-in of every call itself:

```sh
health-graph --store /data/store --http 127.0.0.1:8080 \
  --http-public-url https://example.org/health/mcp --http-oidc-issuer https://issuer.example.org
```

A token has to come from that issuer, be made for that address, and hold the scope `health:read`; a tool that writes
needs `health:write` as well. A call with no sign-in is told where to get one
(`/.well-known/oauth-protected-resource`). `GET /readyz` says `ready` with no sign-in. Told to stop, it takes no new
call, lets the calls under way answer, and closes the store.

A person is a neutral id here: over the web, `c-` and eighteen digits made from the subject of their sign-in, the same
each time. It is what a finding is saved by. The subject itself, a name or an address is never asked for, kept or
logged. An agent is the name it gives itself, kept only when it is written as a program's name is.

What is asked is kept nowhere. For each call one line goes to the error output: the tool, the neutral id, when, and
whether it was answered. An answer is cut to a set size (`--answer-size`), and says so when it was.

`health-graph --help` says the rest.

## Working on it

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

[AGENTS.md](AGENTS.md) holds the rules, for people and for coding agents.

Licensed under the [Apache License, Version 2.0](LICENSE).
