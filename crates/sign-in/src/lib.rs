//! `sign-in`: who a request over the web comes from, checked before anything of a host runs (interface I25, section 5). A
//! token gate in front of a service ([`BearerGate`]), with the keys of the sign-in's issuer behind it ([`Verifier`]).
//!
//! Its code is reflow2's, under the Apache License 2.0 (`LICENSE`, `PROVENANCE.md`), and is a copy: it is changed here
//! as little as can be, so that the copies can be kept in step. It uses no module and knows nothing of the health graph.

// The gate and the keys behind it are given no way to be printed, as in the code this is a copy of. This workspace
// asks for one on every type a module offers, and here that is not asked: a set of keys is better never written out.
#![allow(missing_debug_implementations)]

mod bearer;
mod fetch;

pub use bearer::{
    ACCEPTED_ALGS, BearerConfig, BearerGate, BoxResponse, ContributorMapping, KEYS_TTL, KeySource,
    LEEWAY_SECS, MAX_TOKEN_BYTES, METADATA_PATH, RETRY_WHEN_EMPTY, Refusal, RequiredClaim,
    SESSION_BINDINGS_CAP, UNKNOWN_KID_COOLDOWN, VerifiedCaller, Verifier, bearer_token,
    install_crypto, query_carries_token,
};
pub use fetch::web_client;
