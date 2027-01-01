# Where `sign-in` comes from

`src/bearer.rs` is reflow2's token gate, `crates/reflow2-mcp/src/bearer.rs` at
`3133057e6` on reflow2's `main`, under the Apache License 2.0; `LICENSE` is reflow2's own, byte for byte. It came here
by way of two sister programs of the same owner, which are not public: the first took it on 2026-11-10 and changed it,
and the second made a crate of it on 2026-12-24, with its tests and under the same licence. `src/fetch.rs` is the first
sister's, and its `is_loopback_host` is reflow2's.

## What was changed (the licence, section 4(b))

By the first sister program, from reflow2's:

1. The network helpers come from `fetch.rs`, on `reqwest`, not from reflow2's `mcp_http`.
2. A verified caller also carries the scopes its token grants (`VerifiedCaller::scopes`): a tool that reads needs one, and
   a tool that writes another.
3. The scopes named in the discovery document and the challenge (`BearerConfig::connect_scopes`) are apart from those every
   request must hold (`required_scopes`): a chat app asks for exactly the scopes the challenge names and is held to them.
4. The resource has a name of its own in what it says (`BearerConfig::with_name`), and refusals name it, not reflow2.
5. `verify` is cut in two, with no check changed: `signed_claims` checks the signature, the issuer and the dates, so a
   site's browser session is checked by the same code against the same keys, without the audience.

By the second sister program, from the first's:

1. The resource is called by its address's host until `with_name` says otherwise (it was that program's own name).
2. The refusal of another sign-in's session names the resource, and no longer one program's name at every door.
3. `signed_claims` and `query_carries_token` are public, for a host's site.
4. Fetching answers its errors as text, without `anyhow`. The one line it prints begins `sign-in:`.
5. The source is laid out as rustfmt lays it out. `tests/keys.rs` is new.

Not taken: the check that every web client in the crate is built with a crypto provider (a host has its own).

## In health-graph

This copy was made on 2026-12-31 from the second sister program's crate, whole and with its tests, on the word of the
owner of both (health-graph's design, `dec:idea-how-the-health-graph-knows-who-is-signed-in`). It is the
fourth copy of reflow2's gate, and is kept as close to the third as can be until the gate is a shared module.

Changed here:

1. `Cargo.toml` takes its version, edition and Rust version from this workspace, and says what the crate is in this
   repository's words.
2. The first lines of `src/lib.rs` say where this copy is.
3. Two addresses that tests use as examples are neutral ones: `example.org` in `src/fetch.rs`, and `graph.test` in
   `tests/keys.rs`.
4. `tests/guard.rs` holds this copy to this repository: it uses no module of health-graph and names nothing of it.
5. `src/lib.rs` lets the gate and its keys stay without a way to be printed, which this workspace asks of every other
   type a module offers.
6. The sister programs are not named, here or in the source: this repository is public, and they are not.

No check of a token was changed.
