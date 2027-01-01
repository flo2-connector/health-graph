//! The door over the web: one address for MCP behind the sign-in gate, the gate's own document beside it, and one
//! address that says the program can serve.
//!
//! The program serves plain HTTP on the address it is given. Whatever ends TLS stands in front of it.

use std::convert::Infallible;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, Response, StatusCode};
use http_body_util::{BodyExt as _, Full};
use hyper::body::Incoming;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use sign_in::{BearerGate, BoxResponse, Verifier};
use tokio::net::TcpListener;
use tokio::task::JoinSet;
use tower_service::Service;

use crate::door::{Door, Way};
use crate::{Doors, LAST_ANSWERS};

/// Where the program says that it can serve. No sign-in is asked for it, and it says nothing of what is held. Once
/// the program was told to stop, nothing listens, and that is its answer.
pub const READY: &str = "/readyz";

fn plain(status: StatusCode, text: &'static str) -> BoxResponse {
    Response::builder()
        .status(status)
        .header(http::header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(http::header::CACHE_CONTROL, "no-store")
        .body(Full::new(Bytes::from_static(text.as_bytes())).boxed())
        .expect("a static text response is always well-formed")
}

/// `inner` at one path, and nothing anywhere else.
#[derive(Clone)]
struct Only<S> {
    path: Arc<str>,
    inner: S,
}

impl<S> Service<Request<Incoming>> for Only<S>
where
    S: Service<Request<Incoming>, Response = BoxResponse, Error = Infallible>,
    S::Future: Send + 'static,
{
    type Response = BoxResponse;
    type Error = Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<BoxResponse, Infallible>> + Send + 'static>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request<Incoming>) -> Self::Future {
        if request.uri().path() == &*self.path {
            Box::pin(self.inner.call(request))
        } else {
            let nothing = plain(
                StatusCode::NOT_FOUND,
                "Nothing is served at this address.\n",
            );
            Box::pin(async move { Ok(nothing) })
        }
    }
}

/// The host a public address names, with its port when it names one, and its path.
fn named(address: &str) -> Result<(Vec<String>, String), String> {
    let uri: http::Uri = address
        .parse()
        .map_err(|_| format!("{address} is not an address"))?;
    let authority = uri
        .authority()
        .ok_or_else(|| format!("{address} names no host"))?;
    let mut hosts = vec![authority.to_string(), authority.host().to_string()];
    hosts.dedup();
    Ok((hosts, uri.path().trim_end_matches('/').to_string()))
}

impl Doors {
    /// Serve MCP on `listener` until the doors are told to stop, at the path of the address `gate` was told the
    /// program is reached at. Every request passes `gate` first; a tool that writes needs `write_scope` as well.
    /// At a stop no new connection is taken, and the open ones have a while to end.
    pub async fn over_the_web(
        &self,
        listener: TcpListener,
        gate: Arc<Verifier>,
        write_scope: &str,
    ) -> Result<(), String> {
        let (mut hosts, path) = named(&gate.config().resource)?;
        // Whatever stands in front may reach the program by the machine's own name too.
        hosts.extend(["localhost", "127.0.0.1", "::1"].map(String::from));
        let door = Door {
            doors: self.clone(),
            way: Way::Web {
                gate: gate.config().name.clone(),
                write_scope: write_scope.into(),
            },
        };
        // No session is kept: each request is whole, and is answered as JSON. The library is not handed the signal to
        // stop: it would drop the calls under way, and they are to answer.
        let settings = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            .with_allowed_hosts(hosts);
        let mcp = StreamableHttpService::new(
            move || Ok(door.clone()),
            Arc::new(LocalSessionManager::default()),
            settings,
        );
        let gated = BearerGate::new(
            Only {
                path: path.into(),
                inner: mcp,
            },
            gate,
        );
        let mut open = JoinSet::new();
        loop {
            let stream = tokio::select! {
                () = self.stopping.cancelled() => break,
                taken = listener.accept() => match taken {
                    Ok((stream, _)) => stream,
                    // One connection that could not be taken is not the end of the door.
                    Err(_) => {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        continue;
                    }
                },
            };
            let (gated, stop) = (gated.clone(), self.stopping.clone());
            open.spawn(async move {
                let serve = hyper::service::service_fn(move |request: Request<Incoming>| {
                    let mut gated = gated.clone();
                    async move {
                        if request.uri().path() != READY {
                            return gated.call(request).await;
                        }
                        Ok(if *request.method() != Method::GET {
                            plain(
                                StatusCode::METHOD_NOT_ALLOWED,
                                "This address is read with GET.\n",
                            )
                        } else {
                            plain(StatusCode::OK, "ready\n")
                        })
                    }
                });
                let io = hyper_util::rt::TokioIo::new(stream);
                let connection =
                    hyper::server::conn::http1::Builder::new().serve_connection(io, serve);
                let mut connection = std::pin::pin!(connection);
                tokio::select! {
                    _ = connection.as_mut() => {}
                    () = stop.cancelled() => {
                        // What is being answered is answered, and then the connection ends.
                        connection.as_mut().graceful_shutdown();
                        let _ = connection.await;
                    }
                }
            });
            // The ones that have ended are let go as it goes.
            while open.try_join_next().is_some() {}
        }
        drop(listener);
        let ended = async { while open.join_next().await.is_some() {} };
        let _ = tokio::time::timeout(LAST_ANSWERS, ended).await;
        Ok(())
    }
}
