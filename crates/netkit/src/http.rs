//! A minimal HTTP/1.1 server skeleton.
//!
//! One request per connection (`Connection: close`), bodies sized by
//! `Content-Length` only, no TLS, no chunked encoding, no keep-alive.
//! That is enough for the services to talk JSON to each other on
//! localhost.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Largest request head (request line plus headers) accepted, in bytes.
pub const MAX_HEAD_BYTES: usize = 16 * 1024;
/// Largest request body accepted, in bytes.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;
/// How long a connection may stay silent before it is dropped.
pub const IO_TIMEOUT: Duration = Duration::from_secs(5);

/// A parsed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// Upper-case method, for example `GET`.
    pub method: String,
    /// Path without the query string, for example `/recipes`.
    pub path: String,
    /// Raw query string without the `?`; empty if there is none.
    pub query: String,
    /// Headers in the order received; names are lower-cased.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// First header with this name (case-insensitive).
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A response to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

impl Response {
    pub fn text(status: u16, body: &str) -> Response {
        Response {
            status,
            content_type: "text/plain; charset=utf-8".to_string(),
            body: body.as_bytes().to_vec(),
        }
    }

    /// A response whose body is already-serialized JSON text.
    pub fn json(status: u16, body: &str) -> Response {
        Response {
            status,
            content_type: "application/json".to_string(),
            body: body.as_bytes().to_vec(),
        }
    }

    /// Serializes the status line, headers and body.
    pub fn to_bytes(&self) -> Vec<u8> {
        let head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            self.status,
            reason_phrase(self.status),
            self.content_type,
            self.body.len()
        );
        let mut out = head.into_bytes();
        out.extend_from_slice(&self.body);
        out
    }
}

/// Standard reason phrase for the status codes the services use.
pub fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        500 => "Internal Server Error",
        _ => "Unknown",
    }
}

/// Why a request could not be read.
#[derive(Debug)]
pub enum HttpError {
    Io(io::Error),
    /// The bytes received are not a request this server understands.
    BadRequest(String),
    /// The head or body exceeds the size limits.
    TooLarge,
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::Io(e) => write!(f, "i/o error: {e}"),
            HttpError::BadRequest(why) => write!(f, "bad request: {why}"),
            HttpError::TooLarge => write!(f, "request too large"),
        }
    }
}

impl std::error::Error for HttpError {}

impl From<io::Error> for HttpError {
    fn from(e: io::Error) -> Self {
        HttpError::Io(e)
    }
}

fn bad(why: &str) -> HttpError {
    HttpError::BadRequest(why.to_string())
}

/// Reads one request from `reader`.
pub fn read_request<R: Read>(reader: &mut R) -> Result<Request, HttpError> {
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 1024];
    let head_end = loop {
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEAD_BYTES {
            return Err(HttpError::TooLarge);
        }
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            return Err(bad("connection closed before the end of the headers"));
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    if head_end > MAX_HEAD_BYTES {
        return Err(HttpError::TooLarge);
    }

    let head = std::str::from_utf8(&buf[..head_end]).map_err(|_| bad("headers are not UTF-8"))?;
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split(' ');
    let (method, target, version) = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(m), Some(t), Some(v), None) => (m, t, v),
        _ => return Err(bad("malformed request line")),
    };
    if method.is_empty() || !method.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(bad("malformed method"));
    }
    if !target.starts_with('/') {
        return Err(bad("request target must start with '/'"));
    }
    if version != "HTTP/1.1" && version != "HTTP/1.0" {
        return Err(bad("unsupported HTTP version"));
    }
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };

    let mut headers: Vec<(String, String)> = Vec::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or_else(|| bad("malformed header"))?;
        if name.is_empty() || name.contains(' ') {
            return Err(bad("malformed header name"));
        }
        headers.push((name.to_ascii_lowercase(), value.trim().to_string()));
    }

    if headers.iter().any(|(k, _)| k == "transfer-encoding") {
        return Err(bad("transfer-encoding is not supported"));
    }
    let mut lengths = headers.iter().filter(|(k, _)| k == "content-length");
    let content_length = match (lengths.next(), lengths.next()) {
        (None, _) => 0usize,
        (Some((_, v)), None) => {
            if v.is_empty() || !v.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad("malformed content-length"));
            }
            v.parse::<usize>().map_err(|_| HttpError::TooLarge)?
        }
        (Some(_), Some(_)) => return Err(bad("more than one content-length")),
    };
    if content_length > MAX_BODY_BYTES {
        return Err(HttpError::TooLarge);
    }

    let mut body = buf[head_end + 4..].to_vec();
    if body.len() > content_length {
        return Err(bad("more body bytes than content-length"));
    }
    while body.len() < content_length {
        let want = (content_length - body.len()).min(chunk.len());
        let n = reader.read(&mut chunk[..want])?;
        if n == 0 {
            return Err(bad("connection closed before the end of the body"));
        }
        body.extend_from_slice(&chunk[..n]);
    }

    Ok(Request {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        headers,
        body,
    })
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// A listening server. The caller decides how many connections to serve.
pub struct Server {
    listener: TcpListener,
}

impl Server {
    /// Binds to an address. Use port 0 to let the OS pick a free port.
    pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<Server> {
        Ok(Server {
            listener: TcpListener::bind(addr)?,
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    /// Accepts one connection, reads one request, calls `handler` and
    /// sends its response. A request that cannot be read gets a 400 or
    /// 413 without reaching the handler.
    pub fn serve_one<F>(&self, handler: F) -> io::Result<()>
    where
        F: Fn(&Request) -> Response,
    {
        let (stream, _) = self.listener.accept()?;
        handle_connection(stream, &handler)
    }

    /// Serves connections one at a time, forever. An error on a single
    /// connection is ignored so one bad client cannot stop the server.
    pub fn serve_forever<F>(&self, handler: F) -> io::Result<()>
    where
        F: Fn(&Request) -> Response,
    {
        loop {
            let (stream, _) = self.listener.accept()?;
            let _ = handle_connection(stream, &handler);
        }
    }
}

fn handle_connection<F>(mut stream: TcpStream, handler: &F) -> io::Result<()>
where
    F: Fn(&Request) -> Response,
{
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let response = match read_request(&mut stream) {
        Ok(request) => handler(&request),
        Err(HttpError::BadRequest(why)) => Response::text(400, &why),
        Err(HttpError::TooLarge) => Response::text(413, "request too large"),
        Err(HttpError::Io(e)) => return Err(e),
    };
    stream.write_all(&response.to_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn parse(raw: &str) -> Result<Request, HttpError> {
        read_request(&mut raw.as_bytes())
    }

    #[test]
    fn parses_a_get_request() {
        let req = parse("GET /recipes?main=chicken&people=4 HTTP/1.1\r\nHost: localhost\r\nX-Test:  a b \r\n\r\n").unwrap();
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/recipes");
        assert_eq!(req.query, "main=chicken&people=4");
        assert_eq!(req.header("host"), Some("localhost"));
        assert_eq!(req.header("X-TEST"), Some("a b"));
        assert_eq!(req.header("missing"), None);
        assert!(req.body.is_empty());
    }

    #[test]
    fn parses_a_post_body_by_content_length() {
        let req = parse("POST /scale HTTP/1.1\r\nContent-Length: 13\r\n\r\n{\"people\":6}\n").unwrap();
        assert_eq!(req.method, "POST");
        assert_eq!(req.body, b"{\"people\":6}\n");
    }

    /// A reader that hands out one byte at a time, like a slow network.
    struct OneByte<'a>(&'a [u8]);
    impl Read for OneByte<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() || buf.is_empty() {
                return Ok(0);
            }
            buf[0] = self.0[0];
            self.0 = &self.0[1..];
            Ok(1)
        }
    }

    #[test]
    fn parses_a_request_that_arrives_in_small_pieces() {
        let raw = b"POST /x HTTP/1.1\r\nContent-Length: 5\r\n\r\nhello";
        let req = read_request(&mut OneByte(raw)).unwrap();
        assert_eq!(req.path, "/x");
        assert_eq!(req.body, b"hello");
    }

    #[test]
    fn rejects_malformed_requests() {
        for raw in [
            "\r\n\r\n",
            "GET\r\n\r\n",
            "GET /a b HTTP/1.1\r\n\r\n",
            "get /a HTTP/1.1\r\n\r\n",
            "GET a HTTP/1.1\r\n\r\n",
            "GET /a HTTP/2\r\n\r\n",
            "GET /a HTTP/1.1\r\nNoColon\r\n\r\n",
            "POST /a HTTP/1.1\r\nContent-Length: x\r\n\r\n",
            "POST /a HTTP/1.1\r\nContent-Length: -1\r\n\r\n",
            "POST /a HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nab",
            "POST /a HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
            "POST /a HTTP/1.1\r\nContent-Length: 10\r\n\r\nshort",
            "POST /a HTTP/1.1\r\nContent-Length: 2\r\n\r\ntoo long",
            "GET /a HTTP/1.1\r\nHost: x",
        ] {
            match parse(raw) {
                Err(HttpError::BadRequest(_)) => {}
                other => panic!("expected BadRequest for {raw:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn rejects_oversized_requests() {
        let big_head = format!("GET /a HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(MAX_HEAD_BYTES));
        assert!(matches!(parse(&big_head), Err(HttpError::TooLarge)));

        let big_body = format!(
            "POST /a HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY_BYTES + 1
        );
        assert!(matches!(parse(&big_body), Err(HttpError::TooLarge)));
    }

    #[test]
    fn serializes_a_response() {
        let bytes = Response::json(200, "{\"ok\":true}").to_bytes();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 11\r\nConnection: close\r\n\r\n{\"ok\":true}"
        );
        let bytes = Response::text(404, "não").to_bytes();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.starts_with("HTTP/1.1 404 Not Found\r\n"));
        // Content-Length counts bytes, not characters.
        assert!(text.contains("Content-Length: 4\r\n"));
    }

    fn roundtrip(raw_request: &'static [u8]) -> String {
        let server = Server::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let worker = thread::spawn(move || {
            server
                .serve_one(|req| {
                    if req.method == "POST" && req.path == "/echo" {
                        Response::json(200, &String::from_utf8_lossy(&req.body))
                    } else {
                        Response::text(404, "not found")
                    }
                })
                .unwrap();
        });
        let mut client = TcpStream::connect(addr).unwrap();
        client.set_read_timeout(Some(IO_TIMEOUT)).unwrap();
        client.write_all(raw_request).unwrap();
        let mut reply = String::new();
        client.read_to_string(&mut reply).unwrap();
        worker.join().unwrap();
        reply
    }

    #[test]
    fn serves_a_request_over_a_real_socket() {
        let reply = roundtrip(b"POST /echo HTTP/1.1\r\nContent-Length: 7\r\n\r\n{\"a\":1}");
        assert!(reply.starts_with("HTTP/1.1 200 OK\r\n"), "{reply}");
        assert!(reply.ends_with("\r\n\r\n{\"a\":1}"), "{reply}");
    }

    #[test]
    fn handler_can_answer_not_found() {
        let reply = roundtrip(b"GET /nope HTTP/1.1\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 404 Not Found\r\n"), "{reply}");
    }

    #[test]
    fn bad_request_gets_400_without_reaching_the_handler() {
        let reply = roundtrip(b"BROKEN\r\n\r\n");
        assert!(reply.starts_with("HTTP/1.1 400 Bad Request\r\n"), "{reply}");
    }
}
