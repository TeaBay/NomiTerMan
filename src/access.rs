use hyper::{header, Method, Request};
use std::{fs, io};

pub(crate) struct Access {
    endpoint: String,
    policy: Policy,
}

enum Policy {
    Direct { alias: String, key: String },
    Proxy { origin: String },
}

impl Access {
    pub fn new(port: u16, proxy: Option<&str>) -> io::Result<Self> {
        let local = |host: &str| {
            if port == 80 {
                format!("http://{host}")
            } else {
                format!("http://{host}:{port}")
            }
        };
        let endpoint = local("127.0.0.1");
        let policy = match proxy {
            Some(origin) => Policy::Proxy {
                origin: origin.to_owned(),
            },
            None => Policy::Direct {
                alias: local("localhost"),
                key: fs::read_to_string("/proc/sys/kernel/random/uuid")?
                    .trim()
                    .to_owned(),
            },
        };
        Ok(Self { endpoint, policy })
    }

    pub fn announce(&self) {
        match &self.policy {
            Policy::Direct { key, .. } => println!(
                "請在本機開啟（連結可操作終端機，請勿分享）：{}/#{}",
                self.endpoint, key
            ),
            Policy::Proxy { .. } => println!("僅接受本機反向代理連線：{}", self.endpoint),
        }
    }

    pub fn proxied(&self) -> bool {
        matches!(self.policy, Policy::Proxy { .. })
    }

    pub fn allowed<B>(&self, req: &Request<B>) -> bool {
        let h = req.headers();
        let single = |key: &str, value: &str| {
            let mut all = h.get_all(key).iter();
            all.next().is_some_and(|v| v == value) && all.next().is_none()
        };
        if req.uri().authority().is_some()
            || req.uri().query().is_some()
            || h.contains_key("forwarded")
        {
            return false;
        }
        let local = single("host", &self.endpoint["http://".len()..]);
        let (key, origin) = match &self.policy {
            Policy::Proxy { origin } => {
                let host = &origin["https://".len()..];
                if !(local || single("host", host))
                    || !single("x-forwarded-host", host)
                    || (h.contains_key("x-forwarded-proto")
                        && !single("x-forwarded-proto", "https"))
                {
                    return false;
                }
                ("1", origin)
            }
            Policy::Direct { key, alias } => {
                if h.keys().any(|k| k.as_str().starts_with("x-forwarded-")) {
                    return false;
                }
                let origin = if local {
                    &self.endpoint
                } else if single("host", &alias["http://".len()..]) {
                    alias
                } else {
                    return false;
                };
                (key.as_str(), origin)
            }
        };
        match *req.method() {
            Method::GET => !h.contains_key(header::ORIGIN) || single("origin", origin),
            Method::POST => {
                let mime = match req.uri().path() {
                    "/api" => "application/json",
                    "/upload" => "application/octet-stream",
                    _ => return false,
                };
                single("origin", origin)
                    && single("x-nomi", key)
                    && single("content-type", mime)
                    && (!h.contains_key("sec-fetch-site")
                        || single("sec-fetch-site", "same-origin"))
            }
            _ => false,
        }
    }
}

// A loopback IP alone cannot authenticate a proxy: every local user can set
// forwarding headers. Match the connecting end of this live IPv4 connection,
// not our own listening socket or a TIME_WAIT row (which can report UID 0).
pub(crate) fn root_peer(client: u16, server: u16) -> bool {
    fs::read_to_string("/proc/net/tcp").is_ok_and(|table| owns_connection(&table, client, server))
}

fn owns_connection(table: &str, client: u16, server: u16) -> bool {
    let loopback = u32::from_ne_bytes([127, 0, 0, 1]);
    let source = format!("{loopback:08X}:{client:04X}");
    let dest = format!("{loopback:08X}:{server:04X}");
    table.lines().any(|line| {
        let mut fields = line.split_ascii_whitespace();
        fields.nth(1) == Some(source.as_str())
            && fields.next() == Some(dest.as_str())
            && fields.next() == Some("01")
            && fields.nth(3) == Some("0")
            && fields
                .nth(1)
                .is_some_and(|v| v.parse::<u64>().is_ok_and(|inode| inode != 0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_established_root_client_in_correct_direction_is_trusted() {
        let row = "  2: 0100007F:C001 0100007F:2105 01 0:0 00:0 0 0 0 73823";
        let check = |s: &str| owns_connection(s, 0xc001, 0x2105);
        assert!(check(row));
        assert!(!owns_connection(row, 0x2105, 0xc001));
        assert!(!check(&row.replace("0 0 0 73823", "0 1000 0 73823")));
        assert!(!check(&row.replace(" 01 ", " 06 ")));
        assert!(!check(&row.replace("73823", "0")));
        assert!(!check(&row.replace("C001", "C002")));
    }

    #[test]
    fn uploads_require_the_launch_key_and_correct_origin_and_type() {
        let access = Access::new(8453, None).unwrap();
        let Policy::Direct { key, .. } = &access.policy else {
            unreachable!()
        };
        let request = |path: &str, origin: &str, token: &str, mime: &str| {
            let req = Request::post(path)
                .header("host", "127.0.0.1:8453")
                .header("origin", origin)
                .header("x-nomi", token)
                .header("content-type", mime)
                .body(())
                .unwrap();
            access.allowed(&req)
        };
        let origin = "http://127.0.0.1:8453";
        let mime = "application/octet-stream";
        assert!(request("/upload", origin, key, mime));
        assert!(!request("/upload", origin, "1", mime));
        assert!(!request("/upload", "https://example.org", key, mime));
        assert!(!request("/upload", origin, key, "application/json"));
        assert!(!request("/api", origin, key, mime));
    }

    #[test]
    fn proxy_requires_matching_host_and_browser_origin() {
        let origin = "https://terminal.example.org:8443";
        let host = "terminal.example.org:8443";
        let access = Access::new(8453, Some(origin)).unwrap();
        let mut req = Request::post("/api")
            .header("host", "127.0.0.1:8453")
            .header("x-forwarded-host", host)
            .header("origin", origin)
            .header("x-nomi", "1")
            .header("content-type", "application/json")
            .body(())
            .unwrap();
        assert!(access.allowed(&req));
        for (key, bad) in [
            ("origin", "null"),
            ("origin", "https://terminal.example.org:9443"),
            ("host", "other.example.org"),
            ("x-forwarded-host", "localhost"),
            ("x-nomi", ""),
            ("content-type", "text/plain"),
        ] {
            let mut other = req.clone();
            other.headers_mut().remove(key);
            assert!(!access.allowed(&other));
            other.headers_mut().insert(key, bad.parse().unwrap());
            assert!(!access.allowed(&other));
        }
        req.headers_mut().append("origin", origin.parse().unwrap());
        assert!(!access.allowed(&req));
    }
}
