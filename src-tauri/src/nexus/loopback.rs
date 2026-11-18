//! The redirect back from the browser (RFC 8252, loopback redirect): Stroma listens on `127.0.0.1` at a port picked
//! for this sign-in, takes the one request to `/callback`, and answers with a page saying the tab can be closed.
//! Only this PC can reach it, and only while the sign-in waits.

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use crate::error::{Error, Result};

/// The most of a request read (the request line and headers; the browser sends no body).
const MAX_REQUEST: usize = 16 * 1024;

/// A listener for one sign-in's redirect.
pub struct Callback {
    listener: TcpListener,
    port: u16,
}

/// What the browser brought back.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// The code to exchange.
    Code(String),
    /// Nexus said no (the user declined, or the request was wrong).
    Refused(String),
    /// A request that isn't the redirect (the browser asking for a favicon, say).
    Other,
}

impl Callback {
    /// Listens on `127.0.0.1` at a free port.
    ///
    /// # Errors
    ///
    /// When no port can be opened.
    pub async fn bind() -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.map_err(|e| net_error(&e))?;
        let port = listener.local_addr().map_err(|e| net_error(&e))?.port();
        Ok(Self { listener, port })
    }

    /// The redirect address sent with the sign-in.
    pub fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.port)
    }

    /// Waits for the redirect and returns its code. Other requests are answered "not found" and waited past.
    ///
    /// # Errors
    ///
    /// When Nexus sends the user back with an error (declined), or with another sign-in's state.
    pub async fn wait(self, state: &str) -> Result<String> {
        loop {
            let (mut stream, _) = self.listener.accept().await.map_err(|e| net_error(&e))?;
            let Ok(target) = read_target(&mut stream).await else { continue };
            match parse(&target, state) {
                Answer::Code(code) => {
                    respond(&mut stream, "200 OK", PAGE_DONE).await;
                    return Ok(code);
                }
                Answer::Refused(reason) => {
                    respond(&mut stream, "200 OK", PAGE_REFUSED).await;
                    return Err(Error::nexus("signing in", reason));
                }
                Answer::Other => respond(&mut stream, "404 Not Found", "").await,
            }
        }
    }
}

/// The request's target (`/callback?code=...`), from its first line.
async fn read_target(stream: &mut TcpStream) -> std::io::Result<String> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    while !buffer.windows(4).any(|w| w == b"\r\n\r\n") && buffer.len() < MAX_REQUEST {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..n]);
    }
    let text = String::from_utf8_lossy(&buffer);
    let line = text.lines().next().unwrap_or_default();
    let mut parts = line.split(' ');
    match (parts.next(), parts.next()) {
        (Some("GET"), Some(target)) => Ok(target.to_owned()),
        _ => Err(std::io::Error::other("not a GET request")),
    }
}

/// Reads a request target: the redirect's code or error, checked against this sign-in's state.
fn parse(target: &str, state: &str) -> Answer {
    let Some(query) = target.strip_prefix("/callback?") else { return Answer::Other };
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    if get("state").as_deref() != Some(state) {
        return Answer::Refused("the browser came back from another sign-in".to_owned());
    }
    if let Some(error) = get("error") {
        let detail = get("error_description").unwrap_or_default();
        return Answer::Refused(if error == "access_denied" {
            "declined in the browser".to_owned()
        } else {
            format!("Nexus Mods answered {error} {detail}").trim_end().to_owned()
        });
    }
    get("code").map_or_else(|| Answer::Refused("the browser came back without a code".to_owned()), Answer::Code)
}

/// Answers the browser and closes the connection (a browser that has gone away is no matter).
async fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn net_error(e: &std::io::Error) -> Error {
    Error::nexus("signing in", format!("no local port for the browser to come back to: {e}"))
}

const PAGE_DONE: &str = "<!doctype html><meta charset=utf-8><title>Stroma</title>\
<body style=\"font:15px system-ui;background:#1f1f1f;color:#ccc;display:grid;place-items:center;height:90vh\">\
<p>You're signed in to Stroma. You can close this tab.</p>";

const PAGE_REFUSED: &str = "<!doctype html><meta charset=utf-8><title>Stroma</title>\
<body style=\"font:15px system-ui;background:#1f1f1f;color:#ccc;display:grid;place-items:center;height:90vh\">\
<p>Stroma wasn't signed in. You can close this tab.</p>";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_code() {
        assert_eq!(parse("/callback?code=abc%2B1&state=s1", "s1"), Answer::Code("abc+1".to_owned()));
    }

    #[test]
    fn refuses_another_state_and_errors() {
        assert!(matches!(parse("/callback?code=abc&state=other", "s1"), Answer::Refused(_)));
        assert_eq!(
            parse("/callback?error=access_denied&state=s1", "s1"),
            Answer::Refused("declined in the browser".to_owned())
        );
        assert!(matches!(parse("/callback?state=s1", "s1"), Answer::Refused(_)));
    }

    #[test]
    fn other_paths_are_waited_past() {
        assert_eq!(parse("/favicon.ico", "s1"), Answer::Other);
    }

    #[tokio::test]
    async fn takes_the_redirect_from_a_browser() {
        let callback = Callback::bind().await.expect("a port");
        let port = callback.redirect_uri().rsplit(':').next().expect("port").trim_end_matches("/callback").to_owned();
        let browser = tokio::spawn(async move {
            for target in ["/favicon.ico", "/callback?code=c0de&state=s1"] {
                let mut s = TcpStream::connect(format!("127.0.0.1:{port}")).await.expect("connect");
                s.write_all(format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes()).await.expect("send");
                let mut reply = String::new();
                s.read_to_string(&mut reply).await.expect("reply");
            }
        });
        assert_eq!(callback.wait("s1").await.expect("a code"), "c0de");
        browser.await.expect("browser");
    }
}
