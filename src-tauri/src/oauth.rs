//! One authorization at a time. Credentials and callback parameters never go to logs.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use url::Url;

pub const REDIRECT: &str = "http://127.0.0.1:17653/oauth/callback";
pub const SCOPES: &str = "offline_access search:message im:message:readonly im:message.p2p_msg:get_as_user im:message.group_msg:get_as_user";

fn unique(v: &Url, key: &str) -> Option<String> {
    let mut values = v.query_pairs().filter(|(k, _)| k == key);
    let x = values.next()?.1.into_owned();
    (!x.is_empty() && values.next().is_none()).then_some(x)
}
fn callback(request: &str, nonce: &str) -> Option<Result<String, String>> {
    let mut words = request.split_whitespace();
    if words.next()? != "GET" {
        return None;
    }
    let path = words.next()?;
    if !path.starts_with("/oauth/callback?") {
        return None;
    }
    let url = Url::parse(&format!("http://127.0.0.1:17653{path}")).ok()?;
    if unique(&url, "state")? != nonce {
        return None;
    }
    if url.query_pairs().any(|(k, _)| k == "error") {
        return Some(Err("授权未获同意，请检查权限或重新授权。".into()));
    }
    Some(Ok(unique(&url, "code")?))
}
fn s256(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

// One browser flow owns both values until its state-checked callback arrives.
pub(crate) struct Authorization {
    pub(crate) url: Url,
    pub(crate) verifier: String,
    state: String,
}

impl Authorization {
    pub(crate) fn new(app: &str, calendar: bool) -> Self {
        let scopes = if calendar {
            format!("{SCOPES} calendar:calendar:read calendar:calendar.event:read")
        } else {
            SCOPES.into()
        };
        let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let challenge = s256(&verifier);
        let state = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let mut url =
            Url::parse("https://accounts.feishu.cn/open-apis/authen/v1/authorize").unwrap();
        url.query_pairs_mut().extend_pairs([
            ("client_id", app),
            ("redirect_uri", REDIRECT),
            ("scope", scopes.as_str()),
            ("response_type", "code"),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("prompt", "consent"),
        ]);

        Self {
            url,
            verifier,
            state,
        }
    }
}
pub fn authorize(app: &str, cancel: &AtomicBool) -> Result<(String, String), String> {
    with_calendar(app, cancel, false)
}
pub fn with_calendar(
    app: &str,
    cancel: &AtomicBool,
    calendar: bool,
) -> Result<(String, String), String> {
    let socket = TcpListener::bind("127.0.0.1:17653")
        .map_err(|_| "本机 17653 端口不可用，请关闭其他授权窗口。")?;
    socket
        .set_nonblocking(true)
        .map_err(|_| "无法启动本机授权回调。")?;
    let auth = Authorization::new(app, calendar);
    open::that(auth.url.as_str()).map_err(|_| "未能打开系统浏览器。")?;
    let start = crate::Started::now();
    loop {
        if cancel.load(Ordering::Acquire) {
            return Err("已取消授权。".into());
        }
        if start.elapsed() >= Duration::from_secs(300) {
            return Err("授权超时，请检查回调地址后重新连接。".into());
        }
        let mut stream = match socket.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
                continue;
            }
            Err(_) => return Err("本机回调已中断。".into()),
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(1)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
        let mut rdr = BufReader::new(&stream);
        let mut line = String::new();
        use std::io::Read;
        if (&mut rdr).take(8192).read_line(&mut line).is_err() || !line.ends_with("\r\n") {
            continue;
        }
        // Consume the remaining headers before closing the browser connection.
        let mut headers = (&mut rdr).take(16384);
        let mut header = String::new();
        while headers.read_line(&mut header).unwrap_or(0) > 0 {
            if header == "\r\n" {
                break;
            }
            header.clear();
        }
        if header != "\r\n" {
            continue;
        }
        if start.elapsed() >= Duration::from_secs(300) || cancel.load(Ordering::Acquire) {
            return Err("授权已取消或超时，请重新连接。".into());
        }
        let result = callback(&line, &auth.state);
        let (status, body) = if result.is_some() {
            (
                "200 OK",
                "浏览器步骤已结束。请返回 Lark Bridge 查看登录结果，勿刷新此页。",
            )
        } else {
            ("400 Bad Request", "无效回调，请回到原授权窗口。")
        };
        let body=format!("<!doctype html><html lang=zh-CN><meta charset=utf-8><title>Lark Bridge · 返回应用</title><p>{body}</p><script>history.replaceState(null,'','/oauth/callback')</script></html>");
        let _=write!(stream,"HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{body}",body.len());
        if let Some(r) = result {
            return r.map(|code| (code, auth.verifier));
        }
    }
}
#[test]
fn callback_is_scoped_and_single_valued() {
    for q in [
        "GET /oauth/callback?state=y&code=1",
        "GET /other?state=x&code=2",
        "GET /oauth/callback?state=x&state=x&code=z",
        "GET /oauth/callback?state=x&code=1&code=2",
        "POST /oauth/callback?state=x&code=z",
    ] {
        assert!(callback(q, "x").is_none());
    }
    assert!(callback("GET /oauth/callback?state=x&error=denied", "x")
        .unwrap()
        .is_err());
    assert_eq!(
        callback("GET /oauth/callback?state=x&code=a%2Bb HTTP/1.1", "x")
            .unwrap()
            .unwrap(),
        "a+b"
    );
}

#[test]
fn pkce_matches_rfc7636_appendix_b() {
    assert_eq!(
        s256("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn browser_requests_keep_pkce_and_state_scoped() {
    let a = Authorization::new("cli_example", false);
    let b = Authorization::new("cli_example", true);
    assert_ne!(a.verifier, b.verifier);
    assert_ne!(a.state, b.state);
    for req in [&a, &b] {
        assert_eq!(
            req.url.origin().ascii_serialization(),
            "https://accounts.feishu.cn"
        );
        assert_eq!(req.url.path(), "/open-apis/authen/v1/authorize");
        assert_eq!(unique(&req.url, "code_challenge_method").unwrap(), "S256");
        assert_eq!(
            unique(&req.url, "code_challenge").unwrap(),
            s256(&req.verifier)
        );
        assert!(!req.url.as_str().contains(&req.verifier));
        assert_eq!(unique(&req.url, "redirect_uri").unwrap(), REDIRECT);
        assert_eq!(unique(&req.url, "state").unwrap(), req.state);
    }
    assert_eq!(unique(&a.url, "scope").unwrap(), SCOPES);
    assert!(unique(&b.url, "scope")
        .unwrap()
        .contains("calendar:calendar.event:read"));
    let request = format!(
        "GET /oauth/callback?state={}&code=example HTTP/1.1",
        a.state
    );
    assert!(callback(&request, &b.state).is_none());
    assert_eq!(callback(&request, &a.state).unwrap().unwrap(), "example");
}
