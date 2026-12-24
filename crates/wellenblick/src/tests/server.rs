//! A server of a test's own, and a client that asks it.

use super::Disk;
use crate::runs::Ctx;
use crate::{demo, info, live, web};
use serde_json::Value;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A running server; it ends with the runtime.
pub struct Server {
    addr: SocketAddr,
    _rt: tokio::runtime::Runtime,
}

pub fn serve(stage: web::Stage, info: web::Info) -> Server {
    serve_to(stage, info, true)
}

/// Without `tells` the server cannot say who is at the other end of a connection.
fn serve_to(stage: web::Stage, info: web::Info, tells: bool) -> Server {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let listener = rt
        .block_on(tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    let addr = listener.local_addr().unwrap();
    let app = web::router(stage, info, addr.port());
    if tells {
        let app = app.into_make_service_with_connect_info::<SocketAddr>();
        rt.spawn(async move { axum::serve(listener, app).await });
    } else {
        rt.spawn(async move { axum::serve(listener, app.into_make_service()).await });
    }
    Server { addr, _rt: rt }
}

pub fn of_project(d: &Disk) -> Server {
    of_ctx(d, d.ctx())
}

pub fn of_ctx(d: &Disk, ctx: Ctx) -> Server {
    let (stage, info) = stage(d, ctx);
    serve(stage, info)
}

/// A server that nobody can tell its peers' users.
pub fn of_strangers(d: &Disk, ctx: Ctx) -> Server {
    let (stage, info) = stage(d, ctx);
    serve_to(stage, info, false)
}

fn stage(d: &Disk, ctx: Ctx) -> (web::Stage, web::Info) {
    let ctx = Arc::new(ctx);
    let (_, notes) = crate::setup(&ctx.project, &d.base());
    let args = crate::parse(std::iter::empty()).ok().unwrap();
    let info = info(&args, &ctx.project, &ctx.rules, notes);
    let live = live::start(ctx.clone(), None);
    (web::Stage::Project { ctx, live }, info)
}

pub fn of_demo() -> Server {
    let ctx = demo::ctx();
    let info = info(
        &crate::parse(["--demo".to_string()].into_iter())
            .ok()
            .unwrap(),
        &ctx.project,
        &ctx.rules,
        Vec::new(),
    );
    let wave = Box::new(demo::wave(ctx.computer.clone()));
    let ctx = Arc::new(ctx);
    serve(web::Stage::Demo { ctx, wave }, info)
}

/// Status, head and body.
fn answer(mut s: BufReader<TcpStream>) -> (u16, String, String) {
    let mut all = Vec::new();
    s.read_to_end(&mut all).unwrap();
    let all = String::from_utf8_lossy(&all).into_owned();
    let (head, body) = all.split_once("\r\n\r\n").unwrap();
    (
        head[9..12].parse().unwrap(),
        head.to_lowercase(),
        body.to_string(),
    )
}

impl Server {
    fn open(&self, path: &str, host: &str) -> BufReader<TcpStream> {
        self.send(&format!(
            "GET {path} HTTP/1.1\r\n{host}Connection: close\r\n\r\n"
        ))
    }

    fn send(&self, request: &str) -> BufReader<TcpStream> {
        let mut s = TcpStream::connect(self.addr).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        BufReader::new(s)
    }

    /// Status, head and body.
    pub fn ask(&self, path: &str, host: &str) -> (u16, String, String) {
        answer(self.open(path, host))
    }

    /// Posts a text with these headers behind the host's.
    pub fn post(&self, path: &str, headers: &str, body: &str) -> (u16, String) {
        let (host, n) = (self.host(), body.len());
        let (status, _, body) = answer(self.send(&format!(
            "POST {path} HTTP/1.1\r\n{host}{headers}Content-Length: {n}\r\nConnection: close\r\n\r\n{body}"
        )));
        (status, body)
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    pub fn host(&self) -> String {
        format!("Host: 127.0.0.1:{}\r\n", self.addr.port())
    }

    pub fn get(&self, path: &str) -> (u16, String, String) {
        self.ask(path, &self.host())
    }

    /// The live stream.
    pub fn live(&self) -> Stream {
        let s = self.open("/api/live", &self.host());
        // Short, so that `wait_for` looks at its clock between two lines.
        let short = Some(Duration::from_millis(200));
        s.get_ref().set_read_timeout(short).unwrap();
        Stream(s)
    }

    pub fn json(&self, path: &str) -> Value {
        let (status, _, body) = self.get(path);
        assert_eq!(status, 200, "{path}");
        serde_json::from_str(&body).unwrap()
    }
}

pub struct Stream(BufReader<TcpStream>);

impl Stream {
    /// Reads until every part has come, in any order, and gives the lines; fails when one does not come in time.
    /// Pings alone do not count as news.
    pub fn wait_for(&mut self, parts: &[&str]) -> String {
        let end = Instant::now() + Duration::from_secs(20);
        let (mut open, mut seen) = (parts.to_vec(), String::new());
        let mut line = Vec::new();
        while !open.is_empty() {
            assert!(Instant::now() < end, "{open:?} never came");
            match self.0.read_until(b'\n', &mut line) {
                Ok(0) => panic!("the stream ended before {open:?}"),
                Ok(_) => {
                    let text = String::from_utf8_lossy(&line);
                    open.retain(|part| !text.contains(part));
                    seen += &text;
                    line.clear();
                }
                // What was read of the line so far stays for the next try.
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(e) => panic!("{e}"),
            }
        }
        seen
    }
}
