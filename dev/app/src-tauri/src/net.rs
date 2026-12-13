//! 인터넷 자료 받기 (네이버 증권 · KRX · 금융투자협회 · DART · AI 공개 API) - 파이썬판 urllib 과 같은 꼴.
//!
//! 비교 시험용 '재생' : 환경 변수 SFM_NET_REPLAY = 폴더 이면 인터넷에 나가지 않고, 파이썬판이 녹화해 둔
//! 응답 (<폴더>\<열쇠>.bin, 오류는 .err) 을 그대로 돌려준다. 열쇠 = FNV-1a 64 (방식 \n 주소 \n 본문).
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new()
        .user_agent("Mozilla/5.0")
        .timeout_connect(Duration::from_secs(10))
        .build()
});

/// 리다이렉트를 따라가지 않는 요청 (쿠키 묶음을 쓰는 KRX 요청 - 중간 응답의 쿠키도 받으려고, 2026-12-13 검토 R7)
static AGENT_NR: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::AgentBuilder::new()
        .user_agent("Mozilla/5.0")
        .timeout_connect(Duration::from_secs(10))
        .redirects(0)
        .build()
});

static REPLAY: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| std::env::var("SFM_NET_REPLAY").ok().filter(|s| !s.is_empty()).map(PathBuf::from));

const CACHE_MAX: usize = 1000;

static CACHE: LazyLock<Mutex<HashMap<String, (Instant, Value)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// FNV-1a 64 비트 (녹화 파일 이름)
pub fn fnv64(parts: &[&[u8]]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts {
        for b in *p {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    format!("{h:016x}")
}

/// 쿠키 묶음 (KRX 처럼 화면을 먼저 열어 세션을 받아야 하는 곳)
#[derive(Default)]
pub struct Jar(Mutex<Vec<(String, String)>>);

impl Jar {
    pub fn new() -> Self {
        Self::default()
    }
    fn header(&self) -> String {
        self.0.lock().unwrap().iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ")
    }
    fn take(&self, resp: &ureq::Response) {
        let mut j = self.0.lock().unwrap();
        for c in resp.all("set-cookie") {
            let kv = c.split(';').next().unwrap_or("");
            if let Some((k, v)) = kv.split_once('=') {
                let (k, v) = (k.trim().to_string(), v.trim().to_string());
                if let Some(x) = j.iter_mut().find(|x| x.0 == k) {
                    x.1 = v;
                } else {
                    j.push((k, v));
                }
            }
        }
    }
}

fn err_of(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, r) => format!("HTTPError: HTTP Error {code}: {}", r.status_text()),
        ureq::Error::Transport(t) => format!("URLError: <urlopen error {}>", redact(&t.to_string())),
    }
}

/// 오류 글에 들어간 주소의 인증키 (DART crtfc_key 등) 를 가림 - 화면 · 기록에 키가 나오지 않게 (2026-12-13 검토 R6)
pub fn redact(s: &str) -> String {
    let mut out = s.to_string();
    for k in ["crtfc_key=", "serviceKey=", "apikey=", "api_key=", "key="] {
        let mut from = 0;
        while let Some(i) = out[from..].find(k) {
            let a = from + i + k.len();
            let b = out[a..].find(|c: char| c == '&' || c == ' ' || c == '"' || c == '\'' || c == '>' || c.is_whitespace()).map_or(out.len(), |e| a + e);
            out.replace_range(a..b, "***");
            from = a + 3;
        }
    }
    out
}

/// 리다이렉트 Location → 다음 주소 (절대 · / 로 시작 · 상대)
fn next_url(base: &str, loc: &str) -> String {
    if loc.starts_with("http://") || loc.starts_with("https://") {
        return loc.to_string();
    }
    let origin_end = base.find("://").map(|i| i + 3).and_then(|s| base[s..].find('/').map(|j| s + j)).unwrap_or(base.len());
    if loc.starts_with('/') {
        return format!("{}{loc}", &base[..origin_end]);
    }
    let path = base.split(['?', '#']).next().unwrap_or(base);
    match path.rfind('/') {
        Some(i) if i >= origin_end => format!("{}/{loc}", &path[..i]),
        _ => format!("{}/{loc}", &base[..origin_end]),
    }
}

fn replay(dir: &PathBuf, method: &str, url: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    let k = fnv64(&[method.as_bytes(), b"\n", url.as_bytes(), b"\n", body]);
    if let Ok(d) = std::fs::read(dir.join(format!("{k}.bin"))) {
        return Ok(d);
    }
    if let Ok(t) = std::fs::read_to_string(dir.join(format!("{k}.err"))) {
        let (code, reason) = t.trim().split_once(' ').unwrap_or((t.trim(), ""));
        return Err(format!("HTTPError: HTTP Error {code}: {reason}"));
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("miss.txt")) {
        let _ = writeln!(f, "{method} {url} {}", String::from_utf8_lossy(body));
    }
    Err("URLError: <urlopen error replay miss>".to_string())
}

/// 받기 (본문이 있으면 POST). headers 의 User-Agent 는 기본값 (Mozilla/5.0) 을 바꾼다
pub fn fetch(url: &str, body: Option<&[u8]>, headers: &[(&str, &str)], timeout: u64, jar: Option<&Jar>) -> Result<Vec<u8>, String> {
    let method = if body.is_some() { "POST" } else { "GET" };
    if let Some(dir) = REPLAY.as_ref() {
        return replay(dir, method, url, body.unwrap_or(b""));
    }
    // 쿠키 묶음이 있으면 리다이렉트를 직접 따라가며 응답마다 쿠키를 받는다 (R7). 없으면 ureq 가 따라감
    let mut cur = url.to_string();
    let mut method = method;
    let mut body = body;
    let mut hops = 0;
    let resp = loop {
        let agent = if jar.is_some() { &*AGENT_NR } else { &*AGENT };
        let mut req = agent.request(method, &cur).timeout(Duration::from_secs(timeout));
        for (k, v) in headers {
            req = req.set(k, v);
        }
        if let Some(j) = jar {
            let c = j.header();
            if !c.is_empty() {
                req = req.set("Cookie", &c);
            }
        }
        let resp = match body {
            Some(b) => req.send_bytes(b),
            None => req.call(),
        }
        .map_err(err_of)?;
        let Some(j) = jar else { break resp };
        j.take(&resp);
        let st = resp.status();
        match resp.header("location") {
            Some(loc) if (300..400).contains(&st) && hops < 5 => {
                cur = next_url(&cur, loc);
                if st != 307 && st != 308 {
                    method = "GET";
                    body = None;
                }
                hops += 1;
            }
            _ => break resp,
        }
    };
    let mut buf = Vec::new();
    resp.into_reader()
        .take(256 << 20)
        .read_to_end(&mut buf)
        .map_err(|e| format!("OSError: {e}"))?;
    Ok(buf)
}

/// 글자로 받기 (UTF-8, 깨진 바이트는 대체 글자 - 파이썬 decode("utf-8", "replace") 와 같음)
pub fn get_text(url: &str, timeout: u64) -> Result<String, String> {
    let b = fetch(url, None, &[], timeout, None)?;
    Ok(String::from_utf8_lossy(&b).into_owned())
}

pub fn parse_json(t: &str) -> Result<Value, String> {
    serde_json::from_str(t).map_err(|e| format!("JSONDecodeError: {e}"))
}

pub fn get_json(url: &str, timeout: u64) -> Result<Value, String> {
    parse_json(&get_text(url, timeout)?)
}

/// ttl 초 안에 같은 열쇠로 얻은 것이 있으면 그것을 쓴다 (모듈마다 있던 _CACHE · _cached)
pub fn cached<F: FnOnce() -> Result<Value, String>>(key: &str, ttl: u64, f: F) -> Result<Value, String> {
    if let Some((t, v)) = CACHE.lock().unwrap().get(key) {
        if t.elapsed() < Duration::from_secs(ttl) {
            return Ok(v.clone());
        }
    }
    let v = f()?;
    let mut c = CACHE.lock().unwrap();
    // 오래 켜 두어도 메모리가 늘지 않게: 1,000 개가 넘으면 하루 지난 것을 지우고, 그래도 많으면 오래된 절반을 지움 (2026-12-13 검토 R9)
    if c.len() >= CACHE_MAX {
        c.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(86400));
        if c.len() >= CACHE_MAX {
            let mut ts: Vec<Instant> = c.values().map(|(t, _)| *t).collect();
            ts.sort();
            let cut = ts[ts.len() / 2];
            c.retain(|_, (t, _)| *t > cut);
        }
    }
    c.insert(key.to_string(), (Instant::now(), v.clone()));
    Ok(v)
}

/// ttl 초 안에 받은 것이 있으면 그것을 쓴다 (sfm_market · sfm_news 의 _get)
pub fn get_json_cached(url: &str, ttl: u64, timeout: u64) -> Result<Value, String> {
    cached(url, ttl, || get_json(url, timeout))
}
